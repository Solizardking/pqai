//! # clawd-pq-signatures (EXPERIMENTAL, UNAUDITED)
//!
//! Scheme-agile post-quantum signatures for Clawd Chain tooling.
//!
//! **Do not use these keys to protect funds.** Nothing on Clawd Chain
//! verifies these signatures today: there is no PQ signature verification in
//! the runtime and no feature gate. A PQ key registry program *is* deployed
//! on Clawd Chain (`clawd-pq-key-registry-program`), but it stores
//! commitments only and does not verify PQ signatures. This crate
//! exists so wallets, test harnesses and the Lean client can agree on key
//! derivation, encodings and byte-exact vectors ahead of that work. The
//! underlying crates are maintained RustCrypto / Thomas Pornin
//! implementations, but neither they nor this wrapper have been audited
//! for this use.
//!
//! Schemes (see [`SchemeId`]):
//!
//! | feature | scheme | pk | sig | notes |
//! |---|---|---|---|---|
//! | `slh-dsa` (default) | SLH-DSA-SHA2-128s, SLH-DSA-SHAKE-128s | 32 | 7,856 | hash-based, stateless; does **not** fit a 4,096-byte Transaction v1 |
//! | `falcon` | Falcon-512 (`fn-dsa` 0.4) | 897 | 666 | lattice; FN-DSA draft, encodings may change |
//! | `ml-dsa` | ML-DSA-44 | 1,312 | 2,420 | lattice; FIPS 204 |
//!
//! Keys are derived from an existing Ed25519 32-byte seed (see [`derive`]),
//! so one backup restores every scheme's keys.

#![forbid(unsafe_code)]

pub mod derive;
mod keypair;

pub use {
    clawd_pq_key_registry_interface::{PqPublicKey, SchemeId},
    keypair::{enabled_schemes, verify, PqKeypair},
};

/// Errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PqError {
    #[error("scheme {0:#06x} is not enabled in this build or not implemented")]
    UnsupportedScheme(u16),
    #[error("malformed public key")]
    BadPublicKey,
    #[error("malformed signature")]
    BadSignature,
    #[error("signature verification failed")]
    VerificationFailed,
    #[error("signing failed")]
    SigningFailed,
    #[error("operating system randomness unavailable")]
    Randomness,
}

/// A signer for one PQ scheme. Implemented by [`PqKeypair`]; other
/// backends (hardware wallets, remote signers) can implement it too.
pub trait PqSigner {
    /// Scheme of this signer.
    fn scheme(&self) -> SchemeId;
    /// Encoded public key.
    fn public_key(&self) -> Vec<u8>;
    /// Signs `message` (pure mode, empty context).
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, PqError>;
    /// The public key in registry form.
    fn registry_key(&self) -> PqPublicKey {
        PqPublicKey {
            scheme: self.scheme(),
            key: self.public_key(),
        }
    }
}
