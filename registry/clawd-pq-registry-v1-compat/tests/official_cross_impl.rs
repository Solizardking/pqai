//! This crate against vectors produced by the official
//! solana-program/pq-key-registry crates (`tools/gen_official_vectors.rs`):
//! seed derivation, every public key, leaves, proofs, tree root, registered
//! root, key file, update lock (seed and passphrase), registry PDA, account
//! bytes and instruction bytes must match byte for byte.

use {
    clawd_pq_registry_v1_compat::{
        backend::RustCryptoBackend,
        derive::{LockSecret, WalletSeed},
        instruction::{self, RegistryInstruction},
        keyfile::KeyFile,
        keyset::KeySet,
        lock::lock_of,
        merkle::{self, node_hash, verify_key},
        scheme::SchemeId,
        state::{self, find_registry_address, Registry},
        tree,
    },
    serde_json::Value,
    sha2::{Digest, Sha256},
    solana_pubkey::Pubkey,
};

const VECTORS: &str =
    include_str!("../../../vectors/solana-pq-key-registry-v1/official-cross-impl.json");

fn v() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}
fn hx(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap()).unwrap()
}
fn h32(v: &Value) -> [u8; 32] {
    hx(v).try_into().unwrap()
}
fn h16(v: &Value) -> [u8; 16] {
    hx(v).try_into().unwrap()
}

#[test]
fn wallet_and_seed_derivation() {
    let v = v();
    let w = WalletSeed::new(h32(&v["wallet_seed"]));
    assert_eq!(w.address().to_vec(), hx(&v["wallet_hex"]));
    assert_eq!(
        Pubkey::new_from_array(w.address()).to_string(),
        v["wallet"].as_str().unwrap()
    );
    for c in v["commitments"].as_array().unwrap() {
        for k in c["keys"].as_array().unwrap() {
            let s: SchemeId = k["scheme_id"].as_str().unwrap().parse().unwrap();
            let idx = k["key_index"].as_u64().unwrap() as u16;
            assert_eq!(
                w.keygen_seed(s, idx).to_vec(),
                hx(&k["keygen_seed"]),
                "{s:?}/{idx}"
            );
        }
    }
}

#[test]
fn commitments_match_the_official_crates() {
    let v = v();
    let w = WalletSeed::new(h32(&v["wallet_seed"]));
    for c in v["commitments"].as_array().unwrap() {
        let ks: KeySet = c["key_set"].as_str().unwrap().parse().unwrap();
        assert_eq!(ks.encoded().as_bytes().to_vec(), hx(&c["key_set_encoded"]));
        let com = tree::checked_commitment(&RustCryptoBackend, &w, &ks).unwrap();
        assert_eq!(
            com.tree.tree_root(),
            h32(&c["tree_root"]),
            "{}",
            c["key_set"]
        );
        assert_eq!(com.root(), h32(&c["root"]), "{}", c["key_set"]);
        let keys = c["keys"].as_array().unwrap();
        assert_eq!(keys.len(), com.keys.len());
        for (k, ours) in keys.iter().zip(&com.keys) {
            assert_eq!(ours.public_key, hx(&k["pk"]));
            assert_eq!(
                Sha256::digest(&ours.public_key).to_vec(),
                hx(&k["pk_sha256"])
            );
            assert_eq!(ours.leaf_index as u64, k["leaf_index"].as_u64().unwrap());
            assert_eq!(com.tree.leaf(ours.leaf_index), h32(&k["leaf"]));
            let proof = com.tree.proof(ours.leaf_index);
            let want: Vec<[u8; 32]> = k["proof"].as_array().unwrap().iter().map(h32).collect();
            assert_eq!(proof.to_vec(), want);
            assert!(verify_key(
                &com.root(),
                &w.address(),
                &ks.encoded(),
                ours.scheme,
                ours.key_index,
                &merkle::public_key_hash(&ours.public_key),
                &proof
            ));
        }
        // Key file: same JSON value as the official crate wrote, and it
        // verifies without secrets.
        let kf = KeyFile::from_commitment(&com);
        let ours: Value = serde_json::from_str(&kf.to_json()).unwrap();
        assert_eq!(ours, c["key_file"]);
        KeyFile::from_json(&c["key_file"].to_string()).unwrap();
    }
    assert_eq!(node_hash(&[0; 32], &[0; 32]), h32(&v["empty_node"]));
}

#[test]
fn update_lock_matches() {
    let v = v();
    let w = WalletSeed::new(h32(&v["wallet_seed"]));
    let l = &v["lock"];
    let (n1, n2) = (h16(&l["nonce"]), h16(&l["nonce2"]));
    assert_eq!(*w.unlock(&n1), h32(&l["unlock"]));
    assert_eq!(w.lock(&n1), h32(&l["lock"]));
    assert_eq!(lock_of(&h32(&l["unlock"])), h32(&l["lock"]));
    assert_eq!(w.lock(&n2), h32(&l["lock2"]));
    assert_eq!(*w.unlock(&n2), h32(&l["unlock2"]));
    // Frozen Argon2id parameters (64 MiB, t = 3, p = 1).
    let p = &v["passphrase_lock"];
    let s = LockSecret::from_passphrase(p["passphrase"].as_str().unwrap(), &w.address()).unwrap();
    assert_eq!(s.lock(&h16(&p["nonce"])), h32(&p["lock"]));
    assert_eq!(*s.unlock(&h16(&p["nonce"])), h32(&p["unlock"]));
}

#[test]
fn pda_account_and_instructions_match() {
    let v = v();
    let w = WalletSeed::new(h32(&v["wallet_seed"]));
    let wallet = Pubkey::new_from_array(w.address());
    for p in v["registry_pdas"].as_array().unwrap() {
        let program = Pubkey::new_from_array(h32(&p["program_id_hex"]));
        let (addr, bump) = find_registry_address(&program, &wallet);
        assert_eq!(addr.to_bytes(), h32(&p["registry_hex"]));
        assert_eq!(bump as u64, p["bump"].as_u64().unwrap());
    }
    let root = h32(&v["commitments"][0]["root"]);
    let l = &v["lock"];
    let (n1, n2) = (h16(&l["nonce"]), h16(&l["nonce2"]));
    let ix = &v["instructions"];
    let create = RegistryInstruction::Create {
        root,
        lock_nonce: n1,
        lock: w.lock(&n1),
    };
    assert_eq!(create.pack(), hx(&ix["create"]));
    assert_eq!(create.pack().len(), instruction::len::CREATE);
    assert_eq!(
        RegistryInstruction::unpack(&hx(&ix["create"])),
        Some(create)
    );
    let update = RegistryInstruction::Update {
        new_root: root,
        unlock: *w.unlock(&n1),
        next_lock_nonce: n2,
        next_lock: w.lock(&n2),
    };
    assert_eq!(update.pack(), hx(&ix["update"]));
    let close = RegistryInstruction::Close {
        unlock: *w.unlock(&n2),
    };
    assert_eq!(close.pack(), hx(&ix["close"]));

    let cwd = &ix["create_with_deposit"];
    let program: Pubkey = cwd["program_id"].as_str().unwrap().parse().unwrap();
    let payer: Pubkey = cwd["payer"].as_str().unwrap().parse().unwrap();
    let deposit = cwd["deposit"].as_u64().unwrap();
    assert_eq!(deposit, state::RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT);
    let [t, c] =
        instruction::create_with_deposit(&program, &payer, &wallet, deposit, root, n1, w.lock(&n1));
    let metas = |ix: &solana_instruction::Instruction| -> Value {
        ix.accounts
            .iter()
            .map(|m| {
                serde_json::json!({"pubkey": m.pubkey.to_string(), "is_signer": m.is_signer, "is_writable": m.is_writable})
            })
            .collect()
    };
    assert_eq!(
        t.program_id.to_string(),
        cwd["transfer_program"].as_str().unwrap()
    );
    assert_eq!(t.data, hx(&cwd["transfer_data"]));
    assert_eq!(metas(&t), cwd["transfer_accounts"]);
    assert_eq!(
        c.program_id.to_string(),
        cwd["create_program"].as_str().unwrap()
    );
    assert_eq!(c.data, hx(&cwd["create_data"]));
    assert_eq!(metas(&c), cwd["create_accounts"]);

    let (_, bump) = find_registry_address(&program, &wallet);
    let acct = Registry {
        account_version: state::ACCOUNT_VERSION,
        bump,
        wallet: w.address(),
        root,
        lock_nonce: n1,
        lock: w.lock(&n1),
    };
    let mut buf = [0u8; state::ACCOUNT_LEN];
    acct.pack(&mut buf).unwrap();
    assert_eq!(buf.to_vec(), hx(&v["registry_account"]["hex"]));
    assert_eq!(Registry::unpack_initialized(&buf), Some(acct));
}

#[test]
fn migrating_the_clawd_default_scheme_list() {
    use clawd_pq_registry_v1_compat::clawd::{clawd_ids::*, v1_key_set_for};
    let v = v();
    let w = WalletSeed::new(h32(&v["wallet_seed"]));
    // Clawd's three implemented families map onto the v1 default key set,
    // whose root the official crates computed for this wallet.
    let ks = v1_key_set_for(&[ML_DSA_44, FN_DSA_512, SLH_DSA_SHA2_128S]).unwrap();
    let com = tree::checked_commitment(&RustCryptoBackend, &w, &ks).unwrap();
    assert_eq!(com.root(), h32(&v["commitments"][0]["root"]));
}
