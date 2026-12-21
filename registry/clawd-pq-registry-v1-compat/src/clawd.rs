//! Migration from the Clawd registry format (`clawd-pqkr-v1`) to v1.
//!
//! The Clawd registry and v1 agree on the idea (an ed25519 wallet commits a
//! 32-byte SHA-256 Merkle root over PQ public keys, with no on-chain PQ
//! verification) but on none of the bytes:
//!
//! | | Clawd (`clawd-pqkr-v1`) | Solana v1 |
//! |---|---|---|
//! | scheme IDs | `0x0001` Falcon-512, `0x0010`/`0x0011` SLH-DSA-128s, `0x0020` ML-DSA-44 | `0x0201`, `0x0301`/`0x0302`, `0x0101` |
//! | keygen seed | HKDF-SHA512, salt/info `"clawd-pq-keygen-v1"`, 64-byte OKM, u32 index | HKDF-SHA256, `tag(master)` / `tag(keygen) ‖ id ‖ idx:u16`, scheme-sized |
//! | Falcon | `fn-dsa` 0.4 seeded with `SHAKE256(okm[..32])` | round-3 reference keygen, 48-byte seed (`tide-fn-dsa` `keygen_from_seed_pqclean`) |
//! | leaf | `H("clawd-pqkr-v1:leaf" ‖ id ‖ pk_len:u32 ‖ pk)` | `H(tag(leaf) ‖ id ‖ idx ‖ H(pk))` |
//! | tree | variable height, odd node carried up | fixed height 5, empty leaves `[0; 32]` |
//! | root | `H("clawd-pqkr-v1:root" ‖ authority ‖ count:u8 ‖ root)` | `H(tag(root) ‖ wallet ‖ key_set ‖ tree_root)` |
//! | PDA | `["pq-key-registry", authority]` | `["registry", wallet]` |
//! | account | 120 B, `CLWDPQKR` discriminator, scheme list, slots | 114 B, version, bump, wallet, root, lock nonce, lock |
//! | Replace/Remove auth | ed25519 only | ed25519 + update lock (unlock reveal) |
//!
//! So a Clawd commitment cannot be converted into a v1 root: the keys
//! themselves differ. Migration means re-deriving every key under v1 from
//! the same wallet seed, which [`v1_key_set_for`] and
//! [`crate::tree::checked_commitment`] do. The mapping below only says which
//! v1 parameter set plays the role of each Clawd scheme.

use crate::{keyset::KeySet, scheme::SchemeId, Error};

/// Clawd scheme IDs, as in `clawd-pq-key-registry-interface::scheme`.
pub mod clawd_ids {
    pub const FN_DSA_512: u16 = 0x0001;
    pub const FN_DSA_1024: u16 = 0x0002;
    pub const SLH_DSA_SHA2_128S: u16 = 0x0010;
    pub const SLH_DSA_SHAKE_128S: u16 = 0x0011;
    pub const ML_DSA_44: u16 = 0x0020;
}

/// The v1 parameter set that takes the place of a Clawd scheme. The keys are
/// not the same keys (see the module docs); only the parameter set is.
///
/// Clawd's Falcon-512 maps to FN-DSA-R3-512, the round-3 Falcon that v1
/// fixes. Clawd's reserved XMSS / LMS / Ax IDs have no v1 ID.
pub fn v1_scheme_for(clawd_id: u16) -> Result<SchemeId, Error> {
    use clawd_ids::*;
    Ok(match clawd_id {
        FN_DSA_512 => SchemeId::FnDsaR3_512,
        FN_DSA_1024 => SchemeId::FnDsaR3_1024,
        SLH_DSA_SHA2_128S => SchemeId::SlhDsaSha2_128s,
        SLH_DSA_SHAKE_128S => SchemeId::SlhDsaShake128s,
        ML_DSA_44 => SchemeId::MlDsa44,
        other => return Err(Error::NoV1Equivalent(other)),
    })
}

/// The v1 key set committing one key of the v1 equivalent of every scheme in
/// a Clawd record's scheme list (Clawd allows at most one key per scheme).
///
/// Since upstream 09fdd36 (#37) every v1 key set must contain ML-DSA-44, so a
/// Clawd record without `0x0020` fails here with `InvalidKeySet`; use
/// [`v1_key_set_with_ml_dsa_44`] to migrate it with one ML-DSA-44 key added.
pub fn v1_key_set_for(clawd_schemes: &[u16]) -> Result<KeySet, Error> {
    let entries = clawd_schemes
        .iter()
        .map(|id| v1_scheme_for(*id).map(|s| (s, 1u8)))
        .collect::<Result<Vec<_>, _>>()?;
    KeySet::new(entries)
}

/// [`v1_key_set_for`], adding one ML-DSA-44 key when the Clawd record has
/// none, as v1 now requires (upstream 09fdd36, #37).
pub fn v1_key_set_with_ml_dsa_44(clawd_schemes: &[u16]) -> Result<KeySet, Error> {
    if clawd_schemes.contains(&clawd_ids::ML_DSA_44) {
        return v1_key_set_for(clawd_schemes);
    }
    let mut ids = clawd_schemes.to_vec();
    ids.push(clawd_ids::ML_DSA_44);
    v1_key_set_for(&ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clawd_all_schemes_maps_to_the_v1_default_plus_shake() {
        use clawd_ids::*;
        let ks = v1_key_set_for(&[FN_DSA_512, SLH_DSA_SHA2_128S, ML_DSA_44]).unwrap();
        assert_eq!(ks, KeySet::default());
        // No ML-DSA-44: not a v1 key set since upstream 09fdd36 (#37).
        assert!(v1_key_set_for(&[SLH_DSA_SHAKE_128S, SLH_DSA_SHA2_128S]).is_err());
        let ks = v1_key_set_with_ml_dsa_44(&[SLH_DSA_SHAKE_128S, SLH_DSA_SHA2_128S]).unwrap();
        assert_eq!(ks.to_string(), "0x0101=1,0x0301=1,0x0302=1");
        assert_eq!(
            v1_key_set_with_ml_dsa_44(&[FN_DSA_512, SLH_DSA_SHA2_128S, ML_DSA_44]).unwrap(),
            KeySet::default()
        );
        assert_eq!(v1_scheme_for(0x0030), Err(Error::NoV1Equivalent(0x0030)));
        assert!(v1_key_set_for(&[]).is_err());
    }
}
