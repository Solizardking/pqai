//! Probe: does the keygen primitive this crate uses reproduce the Solana PQ
//! Key Registry v1 known answers (`vectors/solana-pq-key-registry-v1/`)?
//!
//! This feeds each official keygen seed straight into the same primitive
//! call `PqKeypair::derive` makes, bypassing Clawd's own HKDF-SHA512 seed
//! derivation (which v1 replaces anyway). It is a diagnostic, not a claim of
//! v1 compatibility: a v1 client must use `clawd-pq-registry-v1-compat`.
//!
//! Expected, and asserted:
//! - ML-DSA-44 (`ml_dsa::SigningKey::from_seed`): matches NIST ACVP.
//! - SLH-DSA-SHA2/SHAKE-128s (`slh_keygen_internal`): matches NIST ACVP.
//! - Falcon-512 (`fn-dsa` 0.4 `KeyPairGenerator512` driven by
//!   `SHAKE256(seed)`, the reference PRNG): does NOT reproduce the round-3
//!   KAT key pairs, so Clawd's Falcon keys can never be v1 FN-DSA-R3 keys.

#![cfg(all(feature = "ml-dsa", feature = "slh-dsa", feature = "falcon"))]

use {serde_json::Value, sha2::Digest};

const NIST: &str = include_str!("../../vectors/solana-pq-key-registry-v1/nist_acvp_keygen.json");
const FALCON: &str = include_str!("../../vectors/solana-pq-key-registry-v1/fn_dsa_r3.json");

fn unhex(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap()).unwrap()
}

#[test]
fn ml_dsa_44_and_slh_dsa_128s_primitives_match_nist_acvp() {
    let nist: Value = serde_json::from_str(NIST).unwrap();
    let mut checked = 0;
    for v in nist["vectors"].as_array().unwrap() {
        let seed = unhex(&v["seed"]);
        let pk = unhex(&v["pk"]);
        let ours = match v["scheme_id"].as_str().unwrap() {
            "0x0101" => {
                let xi: [u8; 32] = seed.clone().try_into().unwrap();
                let sk = ml_dsa::SigningKey::<ml_dsa::MlDsa44>::from_seed(&ml_dsa::Seed::from(xi));
                sk.expanded_key().verifying_key().encode().to_vec()
            }
            "0x0301" => {
                let sk = slh_dsa::SigningKey::<slh_dsa::Sha2_128s>::slh_keygen_internal(
                    &seed[0..16],
                    &seed[16..32],
                    &seed[32..48],
                );
                AsRef::<slh_dsa::VerifyingKey<_>>::as_ref(&sk).to_vec()
            }
            "0x0302" => {
                let sk = slh_dsa::SigningKey::<slh_dsa::Shake128s>::slh_keygen_internal(
                    &seed[0..16],
                    &seed[16..32],
                    &seed[32..48],
                );
                AsRef::<slh_dsa::VerifyingKey<_>>::as_ref(&sk).to_vec()
            }
            _ => continue, // parameter sets Clawd does not implement
        };
        assert_eq!(ours, pk, "{} tcId {}", v["parameter_set"], v["tc_id"]);
        checked += 1;
    }
    println!("clawd primitives matched {checked} NIST ACVP keyGen vectors");
    assert_eq!(checked, 6);
}

struct Shake(fn_dsa::SHAKE256);
impl fn_dsa::CryptoRng for Shake {}
impl fn_dsa::RngCore for Shake {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0; 4];
        self.0.extract(&mut b);
        u32::from_le_bytes(b)
    }
    fn next_u64(&mut self) -> u64 {
        let mut b = [0; 8];
        self.0.extract(&mut b);
        u64::from_le_bytes(b)
    }
    fn fill_bytes(&mut self, d: &mut [u8]) {
        self.0.extract(d)
    }
    fn try_fill_bytes(&mut self, d: &mut [u8]) -> Result<(), fn_dsa::RngError> {
        self.0.extract(d);
        Ok(())
    }
}

#[test]
fn fn_dsa_0_4_keygen_does_not_reproduce_round_3_falcon() {
    use fn_dsa::{sign_key_size, vrfy_key_size, KeyPairGenerator, KeyPairGenerator512};
    let f: Value = serde_json::from_str(FALCON).unwrap();
    let set = &f["sets"][0];
    assert_eq!(set["scheme_id"], "0x0201");
    let mut matched = 0;
    let keys = set["keys"].as_array().unwrap();
    for k in keys {
        let mut sh = fn_dsa::SHAKE256::new();
        sh.inject(&unhex(&k["keygen_seed"]));
        sh.flip();
        let mut sk = vec![0u8; sign_key_size(9)];
        let mut vk = vec![0u8; vrfy_key_size(9)];
        KeyPairGenerator512::default().keygen(9, &mut Shake(sh), &mut sk, &mut vk);
        if hex::encode(sha2::Sha256::digest(&vk)) == k["pk_sha256"].as_str().unwrap() {
            matched += 1;
        }
    }
    println!(
        "fn-dsa 0.4 keygen matched {matched}/{} round-3 Falcon-512 KAT public keys",
        keys.len()
    );
    assert_eq!(
        matched, 0,
        "fn-dsa 0.4 unexpectedly reproduces round-3 keygen"
    );
}
