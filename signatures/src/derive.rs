//! Deterministic PQ key material from an existing Ed25519 seed.
//!
//! ```text
//! okm = HKDF-SHA512(salt = "clawd-pq-keygen-v1",
//!                   ikm  = ed25519_seed (32 bytes),
//!                   info = "clawd-pq-keygen-v1" || scheme_id:u16 LE || index:u32 LE,
//!                   L    = 64)
//! ```
//!
//! Each scheme consumes a prefix of `okm`:
//!
//! * SLH-DSA-*-128s: `sk_seed = okm[0..16]`, `sk_prf = okm[16..32]`,
//!   `pk_seed = okm[32..48]`, fed to FIPS 205 `slh_keygen_internal`.
//! * ML-DSA-44: `xi = okm[0..32]`, fed to FIPS 204 `ML-DSA.KeyGen_internal`.
//! * Falcon-512: `okm[0..32]` seeds a SHAKE256 stream used as the RNG for
//!   `fn-dsa` key generation. FN-DSA keygen from a seed is **not**
//!   standardized, so the same seed may give a different key under a future
//!   `fn-dsa` version; the vectors detect that.
//!
//! The Ed25519 seed is the 32-byte secret half of a Solana keypair file
//! (the first 32 of its 64 bytes). Treat `okm` as secret.

use {
    crate::SchemeId,
    hkdf::Hkdf,
    sha2::Sha512,
    zeroize::{Zeroize, ZeroizeOnDrop},
};

/// Salt and info prefix.
pub const DOMAIN: &[u8] = b"clawd-pq-keygen-v1";

/// 64 bytes of derived secret material.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DerivedSeed(pub [u8; 64]);

impl core::fmt::Debug for DerivedSeed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("DerivedSeed(<redacted>)")
    }
}

/// Derives the per-scheme seed.
pub fn derive_seed(ed25519_seed: &[u8; 32], scheme: SchemeId, index: u32) -> DerivedSeed {
    let hk = Hkdf::<Sha512>::new(Some(DOMAIN), ed25519_seed);
    let mut info = Vec::with_capacity(DOMAIN.len() + 6);
    info.extend_from_slice(DOMAIN);
    info.extend_from_slice(&scheme.to_le_bytes());
    info.extend_from_slice(&index.to_le_bytes());
    let mut okm = [0u8; 64];
    hk.expand(&info, &mut okm)
        .expect("64 bytes is a valid HKDF-SHA512 output length");
    DerivedSeed(okm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_per_scheme_and_index() {
        let s = [0x22u8; 32];
        let a = derive_seed(&s, SchemeId::SLH_DSA_SHA2_128S, 0);
        let b = derive_seed(&s, SchemeId::SLH_DSA_SHA2_128S, 1);
        let c = derive_seed(&s, SchemeId::FN_DSA_512, 0);
        assert_ne!(a.0, b.0);
        assert_ne!(a.0, c.0);
        assert_eq!(a.0, derive_seed(&s, SchemeId::SLH_DSA_SHA2_128S, 0).0);
        assert_eq!(format!("{a:?}"), "DerivedSeed(<redacted>)");
    }
}
