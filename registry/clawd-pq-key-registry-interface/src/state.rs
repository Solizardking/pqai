//! Registry record account: fixed [`RegistryRecord::LEN`] = 120 bytes.
//!
//! ```text
//! off len field
//!   0   8 discriminator  b"CLWDPQKR"
//!   8   1 version        1
//!   9   1 key_count      1..=8
//!  10   6 reserved       zero
//!  16  32 authority      Ed25519 pubkey
//!  48  32 commitment     see commitment.rs
//!  80  16 schemes        8 x u16, ascending, zero padded after key_count
//!  96   8 deposit        lamports held as the refundable deposit
//! 104   8 registered_slot
//! 112   8 updated_slot
//! ```

use {
    crate::{commitment::validate_scheme_list, RegistryError, SchemeId, MAX_KEYS},
    solana_rent::Rent,
};

/// Decoded registry record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryRecord {
    pub authority: [u8; 32],
    pub commitment: [u8; 32],
    pub schemes: Vec<SchemeId>,
    pub deposit_lamports: u64,
    pub registered_slot: u64,
    pub updated_slot: u64,
}

impl RegistryRecord {
    pub const DISCRIMINATOR: [u8; 8] = *b"CLWDPQKR";
    pub const VERSION: u8 = 1;
    pub const LEN: usize = 120;

    /// Serializes to exactly [`Self::LEN`] bytes.
    pub fn pack(&self) -> Result<[u8; Self::LEN], RegistryError> {
        validate_scheme_list(&self.schemes)?;
        let mut b = [0u8; Self::LEN];
        b[0..8].copy_from_slice(&Self::DISCRIMINATOR);
        b[8] = Self::VERSION;
        b[9] = self.schemes.len() as u8;
        b[16..48].copy_from_slice(&self.authority);
        b[48..80].copy_from_slice(&self.commitment);
        for (i, s) in self.schemes.iter().enumerate() {
            b[80 + 2 * i..82 + 2 * i].copy_from_slice(&s.to_le_bytes());
        }
        b[96..104].copy_from_slice(&self.deposit_lamports.to_le_bytes());
        b[104..112].copy_from_slice(&self.registered_slot.to_le_bytes());
        b[112..120].copy_from_slice(&self.updated_slot.to_le_bytes());
        Ok(b)
    }

    /// Parses a record. Rejects wrong length, discriminator, version,
    /// non-zero reserved or padding bytes, and invalid scheme lists.
    pub fn unpack(b: &[u8]) -> Result<Self, RegistryError> {
        let bad = RegistryError::InvalidAccountData;
        if b.len() != Self::LEN || b[0..8] != Self::DISCRIMINATOR || b[8] != Self::VERSION {
            return Err(bad);
        }
        let n = b[9] as usize;
        if n == 0 || n > MAX_KEYS || b[10..16].iter().any(|&x| x != 0) {
            return Err(bad);
        }
        let u64_at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let schemes: Vec<SchemeId> = (0..n)
            .map(|i| SchemeId(u16::from_le_bytes([b[80 + 2 * i], b[81 + 2 * i]])))
            .collect();
        if b[80 + 2 * n..96].iter().any(|&x| x != 0) {
            return Err(bad);
        }
        validate_scheme_list(&schemes).map_err(|_| bad)?;
        Ok(Self {
            authority: b[16..48].try_into().unwrap(),
            commitment: b[48..80].try_into().unwrap(),
            schemes,
            deposit_lamports: u64_at(96),
            registered_slot: u64_at(104),
            updated_slot: u64_at(112),
        })
    }
}

/// Deposit required for a record under `rent` (the rent-exempt minimum for
/// [`RegistryRecord::LEN`] bytes). The runtime value comes from the Rent
/// sysvar of the cluster; do not hard-code it.
pub fn required_deposit(rent: &Rent) -> u64 {
    rent.minimum_balance(RegistryRecord::LEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_strictness() {
        let r = RegistryRecord {
            authority: [1; 32],
            commitment: [2; 32],
            schemes: vec![SchemeId::FN_DSA_512, SchemeId::SLH_DSA_SHA2_128S],
            deposit_lamports: 1_726_080,
            registered_slot: 10,
            updated_slot: 11,
        };
        let b = r.pack().unwrap();
        assert_eq!(RegistryRecord::unpack(&b).unwrap(), r);
        let mut bad = b;
        bad[12] = 1;
        assert!(RegistryRecord::unpack(&bad).is_err());
        let mut bad = b;
        bad[90] = 1;
        assert!(RegistryRecord::unpack(&bad).is_err());
        assert!(RegistryRecord::unpack(&b[..119]).is_err());
    }
}
