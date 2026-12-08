// Modified for PQai: detect lake from the model directory with its pinned toolchain.
//! Runs the vectors through the Lean 4 model in `formal/` (`lake exe
//! conformance`) and checks every value the Lean model computes against the
//! Rust implementation, computed here independently of the JSON file.
//!
//! Skipped (with a message) when `lake` is not installed, unless
//! `CLAWD_REQUIRE_LEAN=1` is set, in which case a missing `lake` fails.

use {
    clawd_pq_key_registry_interface::{
        authority_commitment, commitment::merkle_root, instruction::RegistryInstruction, leaf_hash,
        state::RegistryRecord, PqPublicKey, SchemeId,
    },
    serde_json::Value,
    std::{path::PathBuf, process::Command},
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn lake() -> Option<PathBuf> {
    let candidates = [
        Some(PathBuf::from("lake")),
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".elan/bin/lake")),
    ];
    candidates.into_iter().flatten().find(|p| {
        Command::new(p)
            .arg("--version")
            // Resolve elan using this model's pinned toolchain, not a global default.
            .current_dir(root().join("formal"))
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

fn hexs(b: &[u8]) -> String {
    hex::encode(b)
}

fn err_name<E: std::fmt::Debug>(e: E) -> String {
    let d = format!("{e:?}");
    d.split(['(', ' ', '{']).next().unwrap().to_string()
}

fn unpack_str(d: &[u8]) -> String {
    match RegistryInstruction::unpack(d) {
        Ok(RegistryInstruction::Register {
            commitment,
            schemes,
        }) => format!(
            "register:{}:{:?}",
            hexs(&commitment),
            schemes.iter().map(|s| s.0).collect::<Vec<_>>()
        ),
        Ok(RegistryInstruction::Replace {
            commitment,
            schemes,
        }) => format!(
            "replace:{}:{:?}",
            hexs(&commitment),
            schemes.iter().map(|s| s.0).collect::<Vec<_>>()
        ),
        Ok(RegistryInstruction::Remove) => "remove".into(),
        Err(e) => format!("error:{}", err_name(e)),
    }
}

#[test]
fn lean_model_agrees_with_rust() {
    let Some(lake) = lake() else {
        if std::env::var_os("CLAWD_REQUIRE_LEAN").is_some() {
            panic!("CLAWD_REQUIRE_LEAN is set but `lake` was not found");
        }
        eprintln!("skipping: `lake` not found (install elan; toolchain in formal/lean-toolchain)");
        return;
    };
    let formal = root().join("formal");
    let vectors = root().join("vectors/pq-key-registry-v1.json");
    let build = Command::new(&lake)
        .args(["build", "conformance"])
        .current_dir(&formal)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "lake build failed:\n{}{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&lake)
        .args(["exe", "conformance"])
        .arg(&vectors)
        .current_dir(&formal)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "Lean model disagrees with the vectors:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let lean: Value = serde_json::from_slice(&run.stdout).unwrap();
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&vectors).unwrap()).unwrap();

    assert_eq!(lean["record_len"], RegistryRecord::LEN);
    assert_eq!(lean["failures"], serde_json::json!([]));

    let cases = file["cases"].as_array().unwrap();
    let lean_cases = lean["cases"].as_array().unwrap();
    assert_eq!(cases.len(), lean_cases.len());
    for (c, l) in cases.iter().zip(lean_cases) {
        let name = c["name"].as_str().unwrap();
        assert_eq!(l["name"], name);
        let authority: [u8; 32] = hex::decode(c["authority_hex"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let keys: Vec<PqPublicKey> = c["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| PqPublicKey {
                scheme: SchemeId(k["scheme_id"].as_u64().unwrap() as u16),
                key: hex::decode(k["public_key_hex"].as_str().unwrap()).unwrap(),
            })
            .collect();
        let schemes: Vec<SchemeId> = keys.iter().map(|k| k.scheme).collect();
        let leaves: Vec<String> = keys.iter().map(|k| hexs(&leaf_hash(k))).collect();
        let commitment = authority_commitment(&authority, &keys).unwrap();
        let rec = RegistryRecord {
            authority,
            commitment,
            schemes: schemes.clone(),
            deposit_lamports: c["record"]["deposit_lamports"].as_u64().unwrap(),
            registered_slot: c["record"]["registered_slot"].as_u64().unwrap(),
            updated_slot: c["record"]["updated_slot"].as_u64().unwrap(),
        };
        let reg = RegistryInstruction::Register {
            commitment,
            schemes: schemes.clone(),
        }
        .pack()
        .unwrap();
        let rep = RegistryInstruction::Replace {
            commitment,
            schemes,
        }
        .pack()
        .unwrap();

        assert_eq!(l["leaf_hashes_hex"], serde_json::json!(leaves), "{name}");
        assert_eq!(
            l["merkle_root_hex"],
            hexs(&merkle_root(&keys).unwrap()),
            "{name}"
        );
        assert_eq!(l["commitment_hex"], hexs(&commitment), "{name}");
        assert_eq!(l["record_encode_hex"], hexs(&rec.pack().unwrap()), "{name}");
        assert_eq!(l["record_decodes"], true, "{name}");
        assert_eq!(l["register_data_hex"], hexs(&reg), "{name}");
        assert_eq!(l["replace_data_hex"], hexs(&rep), "{name}");
        assert_eq!(l["remove_data_hex"], "02", "{name}");
        assert_eq!(l["register_unpack"], unpack_str(&reg), "{name}");
        assert_eq!(l["replace_unpack"], unpack_str(&rep), "{name}");
    }

    // Invalid instruction data: both reject, with the same error.
    let inv = lean["invalid"].as_array().unwrap();
    assert_eq!(
        inv.len(),
        file["invalid_instruction_data_hex"]
            .as_array()
            .unwrap()
            .len()
    );
    for v in inv {
        let d = hex::decode(v["hex"].as_str().unwrap()).unwrap();
        assert_eq!(v["unpack"], unpack_str(&d), "invalid data {}", v["hex"]);
    }
}
