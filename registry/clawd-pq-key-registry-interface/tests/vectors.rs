//! Byte-exact vectors shared with other implementations (the Lean client).
//! Regenerate with `CLAWD_REGEN_VECTORS=1 cargo test -p clawd-pq-key-registry-interface --test vectors`.

use {
    clawd_pq_key_registry_interface::{
        authority_commitment,
        commitment::{inclusion_proof, merkle_root},
        find_record_address,
        instruction::RegistryInstruction,
        leaf_hash,
        state::{required_deposit, RegistryRecord},
        verify_inclusion, InclusionProof, PqPublicKey, SchemeId, PROGRAM_ID, RECORD_SEED,
    },
    serde_json::{json, Value},
    solana_address::Address,
    solana_rent::Rent,
};

const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../vectors/pq-key-registry-v1.json"
);

fn pattern(len: usize, start: u8) -> Vec<u8> {
    (0..len)
        .map(|i| start.wrapping_add((i * 7) as u8))
        .collect()
}

fn key(scheme: SchemeId, start: u8) -> PqPublicKey {
    PqPublicKey {
        scheme,
        key: pattern(scheme.public_key_len().unwrap(), start),
    }
}

fn case(name: &str, authority: [u8; 32], keys: Vec<PqPublicKey>) -> Value {
    let auth_addr = Address::new_from_array(authority);
    let root = merkle_root(&keys).unwrap();
    let commitment = authority_commitment(&authority, &keys).unwrap();
    let schemes: Vec<SchemeId> = keys.iter().map(|k| k.scheme).collect();
    let (pda, bump) = find_record_address(&auth_addr);
    let proofs: Vec<String> = (0..keys.len())
        .map(|i| {
            let p = inclusion_proof(&keys, i).unwrap();
            assert!(verify_inclusion(&authority, &commitment, &keys[i], &p));
            hex::encode(p.to_bytes())
        })
        .collect();
    let deposit = required_deposit(&Rent::default());
    let record = RegistryRecord {
        authority,
        commitment,
        schemes: schemes.clone(),
        deposit_lamports: deposit,
        registered_slot: 1_000,
        updated_slot: 2_000,
    };
    json!({
        "name": name,
        "authority_hex": hex::encode(authority),
        "authority_base58": auth_addr.to_string(),
        "keys": keys.iter().map(|k| json!({
            "scheme_id": k.scheme.0,
            "scheme_name": k.scheme.name(),
            "public_key_hex": hex::encode(&k.key),
        })).collect::<Vec<_>>(),
        "leaf_hashes_hex": keys.iter().map(|k| hex::encode(leaf_hash(k))).collect::<Vec<_>>(),
        "merkle_root_hex": hex::encode(root),
        "commitment_hex": hex::encode(commitment),
        "inclusion_proofs_hex": proofs,
        "record_pda_base58": pda.to_string(),
        "record_pda_bump": bump,
        "register_data_hex": hex::encode(RegistryInstruction::Register { commitment, schemes: schemes.clone() }.pack().unwrap()),
        "replace_data_hex": hex::encode(RegistryInstruction::Replace { commitment, schemes }.pack().unwrap()),
        "remove_data_hex": hex::encode(RegistryInstruction::Remove.pack().unwrap()),
        "record": {
            "deposit_lamports": deposit,
            "deposit_note": "Rent::default() rent-exempt minimum for 120 bytes; a live program must read the cluster's Rent sysvar",
            "registered_slot": 1_000,
            "updated_slot": 2_000,
            "bytes_hex": hex::encode(record.pack().unwrap()),
        },
    })
}

fn build() -> Value {
    let a1 = [0x11u8; 32];
    let a2: [u8; 32] = core::array::from_fn(|i| i as u8);
    json!({
        "format": "clawd-pq-key-registry-v1",
        "status": "EXPERIMENTAL, unaudited. Program deployed on Clawd Chain at program_id_base58 (stores commitments only; does not verify PQ signatures).",
        "encoding": "hex = lowercase hex; all integers little-endian; hash = SHA-256",
        "program_id_base58": PROGRAM_ID.to_string(),
        "program_id_hex": hex::encode(PROGRAM_ID.to_bytes()),
        "record_seed_utf8": std::str::from_utf8(RECORD_SEED).unwrap(),
        "record_len": RegistryRecord::LEN,
        "tags_utf8": {
            "leaf": "clawd-pqkr-v1:leaf",
            "node": "clawd-pqkr-v1:node",
            "root": "clawd-pqkr-v1:root"
        },
        "key_bytes_rule": "public_key[i] = (start + 7*i) mod 256; these are byte patterns, not real keys",
        "cases": [
            case("one-slh-dsa-key", a1, vec![key(SchemeId::SLH_DSA_SHA2_128S, 0xA1)]),
            case("falcon-plus-slh-dsa", a1, vec![key(SchemeId::FN_DSA_512, 0x01), key(SchemeId::SLH_DSA_SHA2_128S, 0xA1)]),
            case("three-keys-odd-carry", a2, vec![
                key(SchemeId::FN_DSA_512, 0x01),
                key(SchemeId::SLH_DSA_SHA2_128S, 0xA1),
                key(SchemeId::ML_DSA_44, 0x55),
            ]),
            case("four-keys", a2, vec![
                key(SchemeId::FN_DSA_512, 0x01),
                key(SchemeId::SLH_DSA_SHA2_128S, 0xA1),
                key(SchemeId::SLH_DSA_SHAKE_128S, 0xB2),
                key(SchemeId::ML_DSA_44, 0x55),
            ]),
        ],
        "invalid_instruction_data_hex": [
            {"hex": "", "why": "empty"},
            {"hex": "03", "why": "unknown tag"},
            {"hex": "0200", "why": "remove with trailing byte"},
            {"hex": format!("00{}00", "00".repeat(32)), "why": "zero keys"},
            {"hex": format!("00{}0210000100", "00".repeat(32)), "why": "schemes not ascending"},
            {"hex": format!("00{}0201000100", "00".repeat(32)), "why": "duplicate scheme"},
            {"hex": format!("00{}014000", "00".repeat(32)), "why": "reserved scheme (ax)"},
            {"hex": format!("00{}011000ff", "00".repeat(32)), "why": "trailing byte"},
        ],
    })
}

#[test]
fn vectors_match_committed_file() {
    let built = serde_json::to_string_pretty(&build()).unwrap() + "\n";
    if std::env::var_os("CLAWD_REGEN_VECTORS").is_some() {
        std::fs::write(PATH, &built).unwrap();
    }
    let committed = std::fs::read_to_string(PATH)
        .expect("vectors file missing; run with CLAWD_REGEN_VECTORS=1");
    assert_eq!(committed, built, "vectors drifted from the implementation");
}

#[test]
fn committed_file_decodes_and_verifies() {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(PATH).unwrap()).unwrap();
    for c in v["cases"].as_array().unwrap() {
        let authority: [u8; 32] = hex::decode(c["authority_hex"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let commitment: [u8; 32] = hex::decode(c["commitment_hex"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        for (k, p) in c["keys"]
            .as_array()
            .unwrap()
            .iter()
            .zip(c["inclusion_proofs_hex"].as_array().unwrap())
        {
            let key = PqPublicKey {
                scheme: SchemeId(k["scheme_id"].as_u64().unwrap() as u16),
                key: hex::decode(k["public_key_hex"].as_str().unwrap()).unwrap(),
            };
            let proof =
                InclusionProof::from_bytes(&hex::decode(p.as_str().unwrap()).unwrap()).unwrap();
            assert!(verify_inclusion(&authority, &commitment, &key, &proof));
        }
        let rec = RegistryRecord::unpack(
            &hex::decode(c["record"]["bytes_hex"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(rec.commitment, commitment);
        let ix = RegistryInstruction::unpack(
            &hex::decode(c["register_data_hex"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        assert!(matches!(ix, RegistryInstruction::Register { .. }));
    }
    for bad in v["invalid_instruction_data_hex"].as_array().unwrap() {
        let data = hex::decode(bad["hex"].as_str().unwrap()).unwrap();
        assert!(
            RegistryInstruction::unpack(&data).is_err(),
            "{}",
            bad["why"]
        );
    }
}
