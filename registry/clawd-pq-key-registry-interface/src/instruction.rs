//! Instruction encoding.
//!
//! ```text
//! Register / Replace data = tag:u8 || commitment:32 || key_count:u8 || key_count * scheme_id:u16
//! Remove data             = tag:u8
//! ```
//!
//! | tag | instruction | accounts |
//! |---|---|---|
//! | 0 | Register | 0 authority (signer, writable, pays deposit) · 1 record PDA (writable) · 2 system program |
//! | 1 | Replace  | 0 authority (signer) · 1 record PDA (writable) |
//! | 2 | Remove   | 0 authority (signer, writable, receives the deposit) · 1 record PDA (writable) |
//!
//! Authorization is the Ed25519 transaction signature of the authority, as
//! in Anza's description. The record stores the scheme ids so verifiers can
//! see which families a commitment covers without seeing the keys.

use {
    crate::{
        commitment::validate_scheme_list, find_record_address, RegistryError, SchemeId, PROGRAM_ID,
    },
    solana_address::Address,
    solana_instruction::{AccountMeta, Instruction},
};

/// Decoded registry instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryInstruction {
    /// Create the record and pay its deposit.
    Register {
        commitment: [u8; 32],
        schemes: Vec<SchemeId>,
    },
    /// Overwrite the commitment and scheme list.
    Replace {
        commitment: [u8; 32],
        schemes: Vec<SchemeId>,
    },
    /// Close the record and refund the deposit to the authority.
    Remove,
}

impl RegistryInstruction {
    pub const TAG_REGISTER: u8 = 0;
    pub const TAG_REPLACE: u8 = 1;
    pub const TAG_REMOVE: u8 = 2;

    /// Serializes instruction data. Validates the scheme list.
    pub fn pack(&self) -> Result<Vec<u8>, RegistryError> {
        let (tag, commitment, schemes) = match self {
            Self::Register {
                commitment,
                schemes,
            } => (Self::TAG_REGISTER, commitment, schemes),
            Self::Replace {
                commitment,
                schemes,
            } => (Self::TAG_REPLACE, commitment, schemes),
            Self::Remove => return Ok(vec![Self::TAG_REMOVE]),
        };
        validate_scheme_list(schemes)?;
        let mut v = Vec::with_capacity(34 + 2 * schemes.len());
        v.push(tag);
        v.extend_from_slice(commitment);
        v.push(schemes.len() as u8);
        for s in schemes {
            v.extend_from_slice(&s.to_le_bytes());
        }
        Ok(v)
    }

    /// Parses instruction data. Rejects trailing bytes and invalid scheme
    /// lists.
    pub fn unpack(data: &[u8]) -> Result<Self, RegistryError> {
        let bad = RegistryError::InvalidInstructionData;
        let (&tag, rest) = data.split_first().ok_or(bad.clone())?;
        match tag {
            Self::TAG_REMOVE => {
                if rest.is_empty() {
                    Ok(Self::Remove)
                } else {
                    Err(bad)
                }
            }
            Self::TAG_REGISTER | Self::TAG_REPLACE => {
                if rest.len() < 33 {
                    return Err(bad);
                }
                let mut commitment = [0u8; 32];
                commitment.copy_from_slice(&rest[..32]);
                let n = rest[32] as usize;
                let ids = &rest[33..];
                if ids.len() != 2 * n {
                    return Err(bad);
                }
                let schemes: Vec<SchemeId> = ids
                    .chunks_exact(2)
                    .map(|c| SchemeId(u16::from_le_bytes([c[0], c[1]])))
                    .collect();
                validate_scheme_list(&schemes)?;
                Ok(if tag == Self::TAG_REGISTER {
                    Self::Register {
                        commitment,
                        schemes,
                    }
                } else {
                    Self::Replace {
                        commitment,
                        schemes,
                    }
                })
            }
            _ => Err(bad),
        }
    }
}

/// Builds a `Register` instruction for `authority`.
pub fn register(
    authority: &Address,
    commitment: [u8; 32],
    schemes: Vec<SchemeId>,
) -> Result<Instruction, RegistryError> {
    let (record, _) = find_record_address(authority);
    let data = RegistryInstruction::Register {
        commitment,
        schemes,
    }
    .pack()?;
    Ok(Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new(*authority, true),
            AccountMeta::new(record, false),
            AccountMeta::new_readonly(solana_sdk_ids::system_program::ID, false),
        ],
    ))
}

/// Builds a `Replace` instruction for `authority`.
pub fn replace(
    authority: &Address,
    commitment: [u8; 32],
    schemes: Vec<SchemeId>,
) -> Result<Instruction, RegistryError> {
    let (record, _) = find_record_address(authority);
    let data = RegistryInstruction::Replace {
        commitment,
        schemes,
    }
    .pack()?;
    Ok(Instruction::new_with_bytes(
        PROGRAM_ID,
        &data,
        vec![
            AccountMeta::new_readonly(*authority, true),
            AccountMeta::new(record, false),
        ],
    ))
}

/// Builds a `Remove` instruction for `authority`.
pub fn remove(authority: &Address) -> Instruction {
    let (record, _) = find_record_address(authority);
    Instruction::new_with_bytes(
        PROGRAM_ID,
        &[RegistryInstruction::TAG_REMOVE],
        vec![
            AccountMeta::new(*authority, true),
            AccountMeta::new(record, false),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_unpack_round_trip() {
        let ix = RegistryInstruction::Register {
            commitment: [9; 32],
            schemes: vec![SchemeId::FN_DSA_512, SchemeId::SLH_DSA_SHA2_128S],
        };
        let data = ix.pack().unwrap();
        assert_eq!(data.len(), 1 + 32 + 1 + 4);
        assert_eq!(&data[33..], &[2, 0x01, 0x00, 0x10, 0x00]);
        assert_eq!(RegistryInstruction::unpack(&data).unwrap(), ix);
        assert_eq!(
            RegistryInstruction::unpack(&[2]).unwrap(),
            RegistryInstruction::Remove
        );
        assert!(RegistryInstruction::unpack(&[2, 0]).is_err());
        assert!(RegistryInstruction::unpack(&[3]).is_err());
        let mut trailing = data.clone();
        trailing.push(0);
        assert!(RegistryInstruction::unpack(&trailing).is_err());
    }

    #[test]
    fn builders_use_pda() {
        let authority = Address::new_from_array([0x11; 32]);
        let ix = register(&authority, [0; 32], vec![SchemeId::SLH_DSA_SHA2_128S]).unwrap();
        assert_eq!(ix.program_id, PROGRAM_ID);
        assert_eq!(ix.accounts[1].pubkey, find_record_address(&authority).0);
        assert!(ix.accounts[0].is_signer && ix.accounts[0].is_writable);
        let rm = remove(&authority);
        assert_eq!(rm.data, vec![2]);
    }
}
