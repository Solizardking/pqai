// Vendored from solana-program/pq-key-registry keygen/tests/nist_kat.rs (Apache-2.0).
//! Known-answer tests: the backend must reproduce NIST's ACVP keyGen vectors
//! for ML-DSA and SLH-DSA, and the key pairs and a signature of the round-3
//! Falcon KAT files for FN-DSA-R3. Registered roots commit to keygen
//! output, so a dependency upgrade that changes it must fail here. The
//! vectors live in `vectors/solana-pq-key-registry-v1/` (copied from the official `keygen/kat/`) and are checked by [`kat::check`], which
//! clients can also call at run time.

use {
    clawd_pq_registry_v1_compat::scheme::SchemeId,
    clawd_pq_registry_v1_compat::{backend::RustCryptoBackend, kat},
};

#[test]
fn every_scheme_matches_its_known_answers() {
    kat::check_all(&RustCryptoBackend).unwrap();
}

#[test]
fn check_can_be_limited_to_a_key_set() {
    kat::check(
        &RustCryptoBackend,
        &[SchemeId::MlDsa44, SchemeId::FnDsaR3_512],
    )
    .unwrap();
}
