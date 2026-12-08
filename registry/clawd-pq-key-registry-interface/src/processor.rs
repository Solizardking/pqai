//! Pure reference model of the registry program. It does not touch
//! accounts or lamports; it computes the next record state and the lamport
//! movement a real program must perform. A future native program (or BPF
//! program) should be tested against this model.
//!
//! The model mirrors the on-chain program in
//! `clawd-pq-key-registry-program` (see its `SPEC.md`), including the two
//! funding behaviours that are easy to get wrong:
//!
//! * `Register` accepts a pre-funded record PDA: the authority only pays
//!   the shortfall between the required deposit and the lamports already
//!   in the record account (SPEC P6).
//! * `Remove` is a full-balance close: it refunds the record account's
//!   entire balance, which may exceed the stored deposit if anyone sent
//!   the record extra lamports (SPEC P8). The Lean model in `formal/`
//!   states the same property.
//!
//! The on-chain program silently ignores any extra accounts beyond the
//! ones it destructures; this model takes no account list, so there is
//! nothing to model there.

use {
    crate::{
        find_record_address, instruction::RegistryInstruction, state::RegistryRecord, RegistryError,
    },
    solana_address::Address,
};

/// Inputs the runtime would provide.
#[derive(Clone, Debug)]
pub struct Context<'a> {
    /// Account 0.
    pub authority: Address,
    /// Whether account 0 signed the transaction (Ed25519).
    pub authority_signed: bool,
    /// Account 1.
    pub record_address: Address,
    /// Current record data, `None` if the account is empty/unowned.
    pub record: Option<&'a RegistryRecord>,
    /// Deposit the program requires (from the Rent sysvar).
    pub required_deposit: u64,
    /// Lamports already in the record account. Zero when the account does
    /// not exist yet; for an existing record this is its full balance,
    /// which may exceed the stored deposit (anyone may send it lamports).
    /// A non-zero value with `record: None` models a pre-funded PDA.
    pub record_lamports: u64,
    /// Lamports the authority can pay.
    pub authority_lamports: u64,
    /// Current slot.
    pub slot: u64,
}

/// Outcome of applying an instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Create the record. `deposit` is the lamports the authority moves
    /// into the record account: the required deposit minus any lamports
    /// the record account was pre-funded with. The record account ends
    /// holding exactly the required deposit, which is also the value
    /// stored in `record.deposit_lamports`.
    Created {
        record: RegistryRecord,
        deposit: u64,
    },
    /// Overwrite the record data; no lamports move.
    Updated { record: RegistryRecord },
    /// Close the record, refunding `refund` lamports to the authority.
    Closed { refund: u64 },
}

/// Applies `ix` under `ctx`.
pub fn apply(ix: &RegistryInstruction, ctx: &Context<'_>) -> Result<Effect, RegistryError> {
    if !ctx.authority_signed {
        return Err(RegistryError::MissingAuthoritySignature);
    }
    if find_record_address(&ctx.authority).0 != ctx.record_address {
        return Err(RegistryError::WrongRecordAddress);
    }
    let check_owner = |r: &RegistryRecord| {
        if r.authority == ctx.authority.to_bytes() {
            Ok(())
        } else {
            Err(RegistryError::AuthorityMismatch)
        }
    };
    match ix {
        RegistryInstruction::Register {
            commitment,
            schemes,
        } => {
            if ctx.record.is_some() {
                return Err(RegistryError::AlreadyRegistered);
            }
            // A pre-funded PDA only needs the shortfall topped up (SPEC P6).
            let top_up = ctx.required_deposit.saturating_sub(ctx.record_lamports);
            if ctx.authority_lamports < top_up {
                return Err(RegistryError::InsufficientDeposit);
            }
            let record = RegistryRecord {
                authority: ctx.authority.to_bytes(),
                commitment: *commitment,
                schemes: schemes.clone(),
                deposit_lamports: ctx.required_deposit,
                registered_slot: ctx.slot,
                updated_slot: ctx.slot,
            };
            record.pack()?;
            Ok(Effect::Created {
                record,
                deposit: top_up,
            })
        }
        RegistryInstruction::Replace {
            commitment,
            schemes,
        } => {
            let old = ctx.record.ok_or(RegistryError::NotRegistered)?;
            check_owner(old)?;
            let record = RegistryRecord {
                commitment: *commitment,
                schemes: schemes.clone(),
                updated_slot: ctx.slot,
                ..old.clone()
            };
            record.pack()?;
            Ok(Effect::Updated { record })
        }
        RegistryInstruction::Remove => {
            let old = ctx.record.ok_or(RegistryError::NotRegistered)?;
            check_owner(old)?;
            // Full-balance close (SPEC P8): the refund is the record
            // account's entire balance, not just the stored deposit.
            Ok(Effect::Closed {
                refund: ctx.record_lamports,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use {super::*, crate::SchemeId};

    #[test]
    fn lifecycle() {
        let authority = Address::new_from_array([0x11; 32]);
        let (pda, _) = find_record_address(&authority);
        let mut ctx = Context {
            authority,
            authority_signed: true,
            record_address: pda,
            record: None,
            required_deposit: 1_726_080,
            record_lamports: 0,
            authority_lamports: 10_000_000,
            slot: 100,
        };
        let reg = RegistryInstruction::Register {
            commitment: [3; 32],
            schemes: vec![SchemeId::SLH_DSA_SHA2_128S],
        };
        let Effect::Created { record, deposit } = apply(&reg, &ctx).unwrap() else {
            panic!()
        };
        assert_eq!(deposit, 1_726_080);

        ctx.record = Some(&record);
        ctx.record_lamports = deposit;
        assert_eq!(apply(&reg, &ctx), Err(RegistryError::AlreadyRegistered));

        ctx.slot = 200;
        let rep = RegistryInstruction::Replace {
            commitment: [4; 32],
            schemes: vec![SchemeId::FN_DSA_512, SchemeId::SLH_DSA_SHA2_128S],
        };
        let Effect::Updated { record: r2 } = apply(&rep, &ctx).unwrap() else {
            panic!()
        };
        assert_eq!((r2.registered_slot, r2.updated_slot), (100, 200));

        ctx.record = Some(&r2);
        assert_eq!(
            apply(&RegistryInstruction::Remove, &ctx).unwrap(),
            Effect::Closed { refund: 1_726_080 }
        );

        let unsigned = Context {
            authority_signed: false,
            ..ctx.clone()
        };
        assert_eq!(
            apply(&RegistryInstruction::Remove, &unsigned),
            Err(RegistryError::MissingAuthoritySignature)
        );
        let wrong_pda = Context {
            record_address: Address::new_from_array([0; 32]),
            ..ctx.clone()
        };
        assert_eq!(
            apply(&RegistryInstruction::Remove, &wrong_pda),
            Err(RegistryError::WrongRecordAddress)
        );
    }

    #[test]
    fn prefunded_register_and_full_balance_remove() {
        // Mirrors the on-chain program (SPEC P6 + P8): a pre-funded PDA
        // only needs the shortfall, and Remove refunds the whole balance.
        let authority = Address::new_from_array([0x22; 32]);
        let (pda, _) = find_record_address(&authority);
        let mut ctx = Context {
            authority,
            authority_signed: true,
            record_address: pda,
            record: None,
            required_deposit: 1_726_080,
            record_lamports: 1_000_000,
            authority_lamports: 726_079,
            slot: 100,
        };
        let reg = RegistryInstruction::Register {
            commitment: [3; 32],
            schemes: vec![SchemeId::SLH_DSA_SHA2_128S],
        };
        assert_eq!(
            apply(&reg, &ctx),
            Err(RegistryError::InsufficientDeposit)
        );
        ctx.authority_lamports = 726_080;
        let Effect::Created { record, deposit } = apply(&reg, &ctx).unwrap() else {
            panic!()
        };
        assert_eq!(deposit, 726_080);
        assert_eq!(record.deposit_lamports, 1_726_080);

        // Someone sent the record an extra 69 lamports after registration.
        ctx.record = Some(&record);
        ctx.record_lamports = 1_726_080 + 69;
        assert_eq!(
            apply(&RegistryInstruction::Remove, &ctx).unwrap(),
            Effect::Closed {
                refund: 1_726_080 + 69
            }
        );
    }
}
