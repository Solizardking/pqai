//! Shared setup for the program tests. The tests run the compiled program
//! (`clawd_pq_registry_v1_program.so`) under Mollusk; build it first with
//! `cargo build-sbf` (see the crate README).

#![allow(dead_code)]

use {
    mollusk_svm::{result::ProgramResult, Mollusk},
    solana_account::Account,
    solana_program_error::ProgramError,
    solana_pubkey::Pubkey,
    std::sync::Once,
};

pub use clawd_pq_registry_v1_program::interface::RegistryError;

pub const PROGRAM_SO: &str = "clawd_pq_registry_v1_program";
pub const CPI_CALLER_SO: &str = "clawd_pq_registry_v1_cpi_caller";
pub const SOL: u64 = 1_000_000_000;
pub const SYSTEM_PROGRAM_ID: Pubkey = Pubkey::new_from_array([0; 32]);

/// Points Mollusk at the built program: `SBF_OUT_DIR` if set, else
/// `<crate>/target/deploy`, where `cargo build-sbf` writes by default.
pub fn sbf_out_dir() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if std::env::var_os("SBF_OUT_DIR").is_none() {
            std::env::set_var(
                "SBF_OUT_DIR",
                concat!(env!("CARGO_MANIFEST_DIR"), "/target/deploy"),
            );
        }
    });
}

pub fn mollusk(program_id: &Pubkey) -> Mollusk {
    sbf_out_dir();
    Mollusk::new(program_id, PROGRAM_SO)
}

pub fn system_account(lamports: u64) -> Account {
    Account::empty(lamports, &SYSTEM_PROGRAM_ID)
}

pub fn custom(e: RegistryError) -> ProgramResult {
    ProgramResult::Failure(ProgramError::Custom(e as u32))
}
