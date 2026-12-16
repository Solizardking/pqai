//! Conformance with the vectors the Python reference interpreter generates.
use bitsol_vm::{commitment, evaluate, validate, Context};
use serde_json::Value;

fn scheme(name: &str) -> u16 {
    match name {
        "fn-dsa-512" => 0x0001,
        "fn-dsa-1024" => 0x0002,
        "slh-dsa-sha2-128s" => 0x0010,
        "slh-dsa-shake-128s" => 0x0011,
        "ml-dsa-44" => 0x0020,
        "ed25519" => 0x8001,
        "secp256k1-ecdsa" => 0x8002,
        "secp256k1-schnorr" => 0x8003,
        "p256-ecdsa" => 0x8004,
        "redpallas" => 0x8005,
        "redjubjub" => 0x8006,
        other => panic!("unknown scheme {other}"),
    }
}

fn chain(name: &str) -> u8 {
    match name {
        "bitcoin" => 1,
        "solana" => 2,
        "zcash" => 3,
        "ethereum" => 4,
        "tempo" => 5,
        "midnight" => 6,
        other => panic!("unknown chain {other}"),
    }
}

fn vectors() -> Value {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../vectors/bitsol-vm-v1.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn policies_commitments_and_cases() {
    let v = vectors();
    for p in v["policies"].as_array().unwrap() {
        let name = p["name"].as_str().unwrap();
        let blob = hex::decode(p["policy_hex"].as_str().unwrap()).unwrap();
        validate(&blob).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(hex::encode(commitment(&blob).unwrap()), p["commitment"].as_str().unwrap(), "{name}");
        for c in p["cases"].as_array().unwrap() {
            let verified: Vec<u16> =
                c["verified"].as_array().unwrap().iter().map(|s| scheme(s.as_str().unwrap())).collect();
            let ctx = Context { chain: chain(c["chain"].as_str().unwrap()), height: c["height"].as_u64().unwrap() };
            assert_eq!(evaluate(&blob, &verified, ctx).unwrap(), c["authorized"].as_bool().unwrap(), "{name}: {c}");
        }
    }
}

#[test]
fn invalid_encodings_are_rejected() {
    for bad in vectors()["invalid"].as_array().unwrap() {
        let blob = hex::decode(bad["policy_hex"].as_str().unwrap()).unwrap();
        assert!(validate(&blob).is_err(), "{}", bad["why"]);
        assert!(commitment(&blob).is_err(), "{}", bad["why"]);
        assert!(evaluate(&blob, &[], Context { chain: 2, height: 0 }).is_err(), "{}", bad["why"]);
    }
}

#[test]
fn depth_and_node_limits() {
    // 17 nested ALL(1, ..) around a SIG exceeds depth 16.
    let mut deep = b"BSVM\x01".to_vec();
    for _ in 0..16 {
        deep.extend_from_slice(&[0x02, 1]);
    }
    deep.extend_from_slice(&[0x01, 0, 0]);
    assert!(validate(&deep).is_err());
    // 16 nested is the max and is fine.
    let mut ok = b"BSVM\x01".to_vec();
    for _ in 0..15 {
        ok.extend_from_slice(&[0x02, 1]);
    }
    ok.extend_from_slice(&[0x01, 0, 0]);
    validate(&ok).unwrap();
}

#[test]
fn truncation_at_every_length_is_an_error_not_a_panic() {
    let v = vectors();
    for p in v["policies"].as_array().unwrap() {
        let blob = hex::decode(p["policy_hex"].as_str().unwrap()).unwrap();
        for n in 0..blob.len() {
            assert!(validate(&blob[..n]).is_err());
            assert!(evaluate(&blob[..n], &[0x8001], Context { chain: 1, height: 7 }).is_err());
        }
    }
}
