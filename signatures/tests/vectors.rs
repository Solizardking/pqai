//! Byte-exact PQ signature vectors. Regenerate (needs every scheme) with
//! `CLAWD_REGEN_VECTORS=1 cargo test -p clawd-pq-signatures --features all-schemes --test vectors`.

use {
    clawd_pq_signatures::{derive::derive_seed, verify, PqKeypair, PqSigner, SchemeId},
    serde_json::{json, Value},
    sha2::{Digest, Sha256},
};

const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../vectors/pq-signatures-v1.json"
);
const SEED: [u8; 32] = [0x22; 32];
const MESSAGE: &[u8] = b"clawd-chain pq vector v1";
const ALL: [SchemeId; 4] = [
    SchemeId::FN_DSA_512,
    SchemeId::SLH_DSA_SHA2_128S,
    SchemeId::SLH_DSA_SHAKE_128S,
    SchemeId::ML_DSA_44,
];

fn entry(scheme: SchemeId) -> Value {
    let kp = PqKeypair::derive(&SEED, scheme, 0).unwrap();
    let sig = kp.sign_deterministic(MESSAGE).unwrap();
    json!({
        "scheme_id": scheme.0,
        "scheme_name": scheme.name(),
        "index": 0,
        "derived_seed_hex": hex::encode(derive_seed(&SEED, scheme, 0).0),
        "public_key_hex": hex::encode(kp.public_key()),
        "public_key_len": kp.public_key().len(),
        "signature_len": sig.len(),
        "signature_sha256_hex": hex::encode(Sha256::digest(&sig)),
        "signature_hex": hex::encode(&sig),
    })
}

#[test]
fn vectors_match_committed_file() {
    if std::env::var_os("CLAWD_REGEN_VECTORS").is_some() {
        let doc = json!({
            "format": "clawd-pq-signatures-v1",
            "status": "EXPERIMENTAL, UNAUDITED. Test seed is a fixed byte pattern that controls nothing.",
            "ed25519_seed_hex": hex::encode(SEED),
            "message_utf8": std::str::from_utf8(MESSAGE).unwrap(),
            "message_hex": hex::encode(MESSAGE),
            "derivation": "HKDF-SHA512(salt='clawd-pq-keygen-v1', ikm=seed, info='clawd-pq-keygen-v1'||scheme_id:u16le||index:u32le, L=64)",
            "signing": "pure mode, empty context; SLH-DSA and ML-DSA deterministic variants; Falcon RNG = SHAKE256(len-prefixed 'clawd-pq-falcon512-sign-v1', sk, msg, '')",
            "entries": ALL.iter().map(|s| entry(*s)).collect::<Vec<_>>(),
        });
        std::fs::write(PATH, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(PATH).unwrap()).unwrap();
    assert_eq!(v["ed25519_seed_hex"], hex::encode(SEED));
    let mut checked = 0;
    for e in v["entries"].as_array().unwrap() {
        let scheme = SchemeId(e["scheme_id"].as_u64().unwrap() as u16);
        let pk = hex::decode(e["public_key_hex"].as_str().unwrap()).unwrap();
        let sig = hex::decode(e["signature_hex"].as_str().unwrap()).unwrap();
        assert_eq!(
            e["derived_seed_hex"],
            hex::encode(derive_seed(&SEED, scheme, 0).0)
        );
        if !clawd_pq_signatures::enabled_schemes().contains(&scheme) {
            continue;
        }
        let built = entry(scheme);
        assert_eq!(built, *e, "{} drifted", scheme.name());
        verify(scheme, &pk, MESSAGE, &sig).unwrap();
        let mut bad = sig.clone();
        bad[sig.len() / 2] ^= 1;
        assert!(verify(scheme, &pk, MESSAGE, &bad).is_err());
        assert!(verify(scheme, &pk, b"other message", &sig).is_err());
        assert_eq!(Some(pk.len()), scheme.public_key_len());
        assert_eq!(Some(sig.len()), scheme.signature_len());
        checked += 1;
    }
    assert_eq!(checked, clawd_pq_signatures::enabled_schemes().len());
}

#[test]
fn hedged_signatures_verify_and_registry_key_matches() {
    for scheme in clawd_pq_signatures::enabled_schemes() {
        let kp = PqKeypair::derive(&SEED, scheme, 3).unwrap();
        let sig = kp.sign(MESSAGE).unwrap();
        verify(scheme, &kp.public_key(), MESSAGE, &sig).unwrap();
        let rk = kp.registry_key();
        rk.validate().unwrap();
        assert_eq!(rk.scheme, scheme);
    }
}

#[test]
fn unsupported_and_malformed_inputs() {
    assert!(PqKeypair::derive(&SEED, SchemeId::AX_RESERVED, 0).is_err());
    assert!(verify(SchemeId::XMSS_RESERVED, &[0; 32], MESSAGE, &[0; 64]).is_err());
    for scheme in clawd_pq_signatures::enabled_schemes() {
        assert!(verify(scheme, &[0u8; 3], MESSAGE, &[0u8; 3]).is_err());
    }
}
