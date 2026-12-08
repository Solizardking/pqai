//! # clawd-pq-key-registry-interface (EXPERIMENTAL, UNAUDITED)
//!
//! Wire formats for a post-quantum (PQ) key registry on Clawd Chain, modelled
//! on the registry Anza described on 2026-12-03: an Ed25519 account owner
//! commits to a 32-byte Merkle root over PQ public keys for several schemes,
//! authorized by the current Ed25519 signature, with a refundable deposit,
//! replaceable or removable at any time.
//!
//! The program implementing this interface is
//! `clawd-pq-key-registry-program`, deployed on Clawd Chain at
//! [`PROGRAM_ID`] as an ordinary upgradeable BPF program (no validator fork).
//! It stores commitments only and does not verify PQ signatures on chain.
//! The Rust SDK, the program and the Lean client share the formats through
//! the byte-exact vectors in `vectors/pq-key-registry-v1.json`.
//!
//! All integers are little-endian. All hashes are SHA-256.
//!
//! * [`scheme`]: scheme identifiers (u16).
//! * [`commitment`]: leaf/node hashing, the Merkle root, the authority-bound
//!   commitment, and inclusion proofs.
//! * [`instruction`]: instruction data and account lists.
//! * [`state`]: the fixed 120-byte registry record account.
//! * [`processor`]: a pure reference model of the state transitions that
//!   the on-chain program is tested against.

#![forbid(unsafe_code)]

pub mod commitment;
pub mod error;
pub mod instruction;
pub mod processor;
pub mod scheme;
pub mod state;

pub use {
    commitment::{
        authority_commitment, leaf_hash, merkle_root, node_hash, verify_inclusion, InclusionProof,
        PqPublicKey, ProofStep,
    },
    error::RegistryError,
    scheme::SchemeId,
};

use solana_address::Address;

/// Program id of the registry deployed on Clawd Chain (upgradeable BPF
/// loader v3). The record PDA in the vectors is derived from this id.
pub const PROGRAM_ID: Address =
    Address::from_str_const("ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD");

/// Program id used before deployment (vanity placeholder, never deployed).
pub const PLACEHOLDER_PROGRAM_ID: Address =
    Address::from_str_const("C1awdPQKeyRegistry1111111111111111111111111");

/// Seed prefix for the record PDA: `[RECORD_SEED, authority]`.
pub const RECORD_SEED: &[u8] = b"pq-key-registry";

/// Maximum number of PQ keys one record may commit to.
pub const MAX_KEYS: usize = 8;

/// Derives the record address for an Ed25519 authority.
pub fn find_record_address(authority: &Address) -> (Address, u8) {
    Address::find_program_address(&[RECORD_SEED, authority.as_ref()], &PROGRAM_ID)
}
