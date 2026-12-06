//! # clawd-pq-key-registry-program (EXPERIMENTAL, UNAUDITED)
//!
//! On-chain implementation of [`clawd_pq_key_registry_interface`]: one
//! 120-byte record per Ed25519 authority at PDA
//! `["pq-key-registry", authority]`, holding a SHA-256 commitment to the
//! authority's post-quantum public keys and the list of scheme ids.
//!
//! * `Register` creates the record; the authority signs and pays the
//!   rent-exempt deposit.
//! * `Replace` overwrites commitment and schemes; authority must sign.
//! * `Remove` closes the record and refunds all of its lamports to the
//!   authority; authority must sign.
//!
//! **This program only stores and commits keys. It does not verify any
//! post-quantum signature on chain**, and it does not check that the
//! commitment really is a Merkle root over valid keys (it cannot see the
//! keys). Authorization is the classical Ed25519 transaction signature.
//! Verifiers check PQ signatures off chain against keys proven to be in
//! the committed set with `verify_inclusion`.

pub mod processor;

#[cfg(not(feature = "no-entrypoint"))]
mod entrypoint {
    use {
        solana_account_info::AccountInfo, solana_address::Address,
        solana_program_error::ProgramResult,
    };

    solana_program_entrypoint::entrypoint!(process_instruction);

    fn process_instruction(
        program_id: &Address,
        accounts: &[AccountInfo],
        data: &[u8],
    ) -> ProgramResult {
        crate::processor::process(program_id, accounts, data)
    }
}

pub use clawd_pq_key_registry_interface as interface;
