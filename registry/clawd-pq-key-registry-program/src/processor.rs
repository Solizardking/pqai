//! Instruction processing.

use {
    clawd_pq_key_registry_interface::{
        instruction::RegistryInstruction, state::RegistryRecord, RegistryError, RECORD_SEED,
    },
    solana_account_info::AccountInfo,
    solana_address::Address,
    solana_clock::Clock,
    solana_cpi::invoke_signed,
    solana_msg::msg,
    solana_program_error::{ProgramError, ProgramResult},
    solana_rent::{sysvar::GetSysvar, Rent},
    solana_sdk_ids::system_program,
    solana_system_interface::instruction as system_instruction,
};

/// Custom error code returned for each [`RegistryError`]
/// (`ProgramError::Custom(code)`).
pub fn error_code(e: &RegistryError) -> u32 {
    match e {
        RegistryError::NoKeys => 0,
        RegistryError::TooManyKeys => 1,
        RegistryError::DuplicateScheme(_) => 2,
        RegistryError::SchemesNotSorted => 3,
        RegistryError::UnknownScheme(_) => 4,
        RegistryError::BadKeyLength { .. } => 5,
        RegistryError::InvalidInstructionData => 6,
        RegistryError::InvalidAccountData => 7,
        RegistryError::AlreadyRegistered => 8,
        RegistryError::NotRegistered => 9,
        RegistryError::MissingAuthoritySignature => 10,
        RegistryError::AuthorityMismatch => 11,
        RegistryError::WrongRecordAddress => 12,
        RegistryError::InsufficientDeposit => 13,
    }
}

fn fail(e: RegistryError) -> ProgramError {
    msg!("pq-key-registry: {}", e);
    ProgramError::Custom(error_code(&e))
}

/// Entry point logic, callable from tests.
pub fn process(program_id: &Address, accounts: &[AccountInfo], data: &[u8]) -> ProgramResult {
    let ix = RegistryInstruction::unpack(data).map_err(fail)?;
    let [authority, record, rest @ ..] = accounts else {
        return Err(ProgramError::NotEnoughAccountKeys);
    };
    if !authority.is_signer {
        return Err(fail(RegistryError::MissingAuthoritySignature));
    }
    let (expected, bump) =
        Address::find_program_address(&[RECORD_SEED, authority.key.as_ref()], program_id);
    if *record.key != expected {
        return Err(fail(RegistryError::WrongRecordAddress));
    }
    if !record.is_writable {
        return Err(ProgramError::InvalidAccountData);
    }

    match ix {
        RegistryInstruction::Register {
            commitment,
            schemes,
        } => {
            let [system, ..] = rest else {
                return Err(ProgramError::NotEnoughAccountKeys);
            };
            if *system.key != system_program::ID {
                return Err(ProgramError::IncorrectProgramId);
            }
            if record.owner != &system_program::ID || !record.data_is_empty() {
                return Err(fail(RegistryError::AlreadyRegistered));
            }
            if !authority.is_writable {
                return Err(ProgramError::InvalidAccountData);
            }
            let rent = Rent::get()?;
            let deposit = rent.minimum_balance(RegistryRecord::LEN);
            let slot = Clock::get()?.slot;
            let rec = RegistryRecord {
                authority: authority.key.to_bytes(),
                commitment,
                schemes,
                deposit_lamports: deposit,
                registered_slot: slot,
                updated_slot: slot,
            };
            let bytes = rec.pack().map_err(fail)?;

            let seeds: &[&[u8]] = &[RECORD_SEED, authority.key.as_ref(), &[bump]];
            let have = record.lamports();
            let infos = [authority.clone(), record.clone(), system.clone()];
            if have == 0 {
                if authority.lamports() < deposit {
                    return Err(fail(RegistryError::InsufficientDeposit));
                }
                invoke_signed(
                    &system_instruction::create_account(
                        authority.key,
                        record.key,
                        deposit,
                        RegistryRecord::LEN as u64,
                        program_id,
                    ),
                    &infos,
                    &[seeds],
                )?;
            } else {
                // Someone pre-funded the PDA: top up, allocate, assign.
                let top_up = deposit.saturating_sub(have);
                if top_up > 0 {
                    if authority.lamports() < top_up {
                        return Err(fail(RegistryError::InsufficientDeposit));
                    }
                    invoke_signed(
                        &system_instruction::transfer(authority.key, record.key, top_up),
                        &infos,
                        &[],
                    )?;
                }
                invoke_signed(
                    &system_instruction::allocate(record.key, RegistryRecord::LEN as u64),
                    &infos,
                    &[seeds],
                )?;
                invoke_signed(
                    &system_instruction::assign(record.key, program_id),
                    &infos,
                    &[seeds],
                )?;
            }
            record.try_borrow_mut_data()?.copy_from_slice(&bytes);
            msg!("pq-key-registry: registered");
            Ok(())
        }
        RegistryInstruction::Replace {
            commitment,
            schemes,
        } => {
            let old = load(program_id, authority, record)?;
            let rec = RegistryRecord {
                commitment,
                schemes,
                updated_slot: Clock::get()?.slot,
                ..old
            };
            let bytes = rec.pack().map_err(fail)?;
            record.try_borrow_mut_data()?.copy_from_slice(&bytes);
            msg!("pq-key-registry: replaced");
            Ok(())
        }
        RegistryInstruction::Remove => {
            load(program_id, authority, record)?;
            if !authority.is_writable {
                return Err(ProgramError::InvalidAccountData);
            }
            let refund = record.lamports();
            **authority.try_borrow_mut_lamports()? = authority
                .lamports()
                .checked_add(refund)
                .ok_or(ProgramError::ArithmeticOverflow)?;
            **record.try_borrow_mut_lamports()? = 0;
            record.try_borrow_mut_data()?.fill(0);
            record.resize(0)?;
            record.assign(&system_program::ID);
            msg!("pq-key-registry: removed, refunded {} lamports", refund);
            Ok(())
        }
    }
}

fn load(
    program_id: &Address,
    authority: &AccountInfo,
    record: &AccountInfo,
) -> Result<RegistryRecord, ProgramError> {
    if record.owner != program_id {
        return Err(fail(RegistryError::NotRegistered));
    }
    let rec = RegistryRecord::unpack(&record.try_borrow_data()?).map_err(fail)?;
    if rec.authority != authority.key.to_bytes() {
        return Err(fail(RegistryError::AuthorityMismatch));
    }
    Ok(rec)
}
