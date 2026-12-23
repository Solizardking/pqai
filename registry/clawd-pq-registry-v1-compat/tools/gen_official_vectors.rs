use serde_json::json;
use sha2::{Digest, Sha256};
// Ported to solana-program/pq-key-registry a1fb25a (2026-12-18): the keygen
// crate is now clients/keys (`solana-pq-key-registry-keys`), hashes are
// `solana_hash::Hash`, addresses `solana_address::Address`, and instructions
// and the account are wincode structs. Output is byte-identical to the
// eed3366 generator for the same inputs.
use solana_pq_key_registry_interface::{self as iface, instruction, merkle, scheme::SchemeId, state};
use solana_pq_key_registry_keys::{backend::{RustCryptoBackend, SignatureBackend}, derive::{WalletSeed, LockSecret}, keyfile::KeyFile, keyset::KeySet, tree};
use solana_address::Address as Pubkey;
use solana_hash::Hash;

fn h(b: &[u8]) -> String { hex::encode(b) }

fn commit(w: &WalletSeed, ks: &str) -> serde_json::Value {
    let ks: KeySet = ks.parse().unwrap();
    let c = tree::checked_commitment(&RustCryptoBackend, w, &ks).unwrap();
    let keys: Vec<_> = c.keys.iter().map(|k| json!({
        "scheme_id": format!("0x{:04x}", k.scheme.to_u16()),
        "key_index": k.key_index,
        "leaf_index": k.leaf_index,
        "keygen_seed": h(&w.keygen_seed(k.scheme, k.key_index)),
        "pk_sha256": h(&Sha256::digest(&k.public_key)),
        "pk": h(&k.public_key),
        "leaf": h(c.tree.leaf(k.leaf_index).as_ref()),
        "proof": c.tree.proof(k.leaf_index).iter().map(|p| h(p.as_ref())).collect::<Vec<_>>(),
    })).collect();
    json!({
        "key_set": ks.to_string(),
        "key_set_encoded": h(ks.encoded().as_bytes()),
        "tree_root": h(c.tree.tree_root().as_ref()),
        "root": h(c.root().as_ref()),
        "keys": keys,
        "key_file": serde_json::from_str::<serde_json::Value>(&KeyFile::from_commitment(&c).to_json()).unwrap(),
    })
}

fn main() {
    let w = WalletSeed::new([7; 32]);
    let wallet = Pubkey::new_from_array(w.address());
    let nonce: [u8;16] = core::array::from_fn(|i| i as u8);
    let nonce2: [u8;16] = [0xaa; 16];
    let programs = [Pubkey::new_from_array(iface::PROGRAM_ID), Pubkey::new_from_array([3;32])];
    let pdas: Vec<_> = programs.iter().map(|p| { let (a,b) = iface::find_registry_address(p, &wallet); json!({"program_id": p.to_string(), "program_id_hex": h(p.as_ref()), "registry": a.to_string(), "registry_hex": h(a.as_ref()), "bump": b}) }).collect();
    let default = commit(&w, "0x0101=1,0x0201=1,0x0301=1");
    let bigger = commit(&w, "0x0101=2,0x0201=1,0x0301=1,0x0302=1");
    let root_b: [u8;32] = hex::decode(default["root"].as_str().unwrap()).unwrap().try_into().unwrap();
    let root = Hash::new_from_array(root_b);
    let lock = w.lock(&nonce);
    let unlock = *w.unlock(&nonce);
    let lock2 = w.lock(&nonce2);
    let p1 = programs[1];
    let ix_create = instruction::create(&p1, &wallet, root, nonce, lock).data;
    let ix_update = instruction::update(&p1, &wallet, root, Hash::new_from_array(unlock), nonce2, lock2).data;
    let ix_close = instruction::close(&p1, &wallet, &wallet, Hash::new_from_array(*w.unlock(&nonce2))).data;
    let (_reg, bump) = iface::find_registry_address(&programs[1], &wallet);
    let acct = state::Registry{account_version: state::ACCOUNT_VERSION, bump, wallet: w.address(), root, lock_nonce: nonce, lock};
    let buf = wincode::serialize(&acct).unwrap();
    let ixs = instruction::create_with_deposit(&programs[1], &Pubkey::new_from_array([9;32]), &wallet, 1_684_320, root, nonce, lock);
    let metas = |ix: &solana_instruction::Instruction| ix.accounts.iter().map(|m| json!({"pubkey": m.pubkey.to_string(), "is_signer": m.is_signer, "is_writable": m.is_writable})).collect::<Vec<_>>();
    let pp = LockSecret::from_passphrase("correct horse battery staple", &w.address()).unwrap();
    let out = json!({
        "source": "Generated with the official solana-program/pq-key-registry crates (keygen + interface, at commit a1fb25a305e828acde95acdd8f8425756772489f) via RustCryptoBackend. Cross-implementation vectors for v1 clients.",
        "wallet_seed": h(&[7u8;32]),
        "wallet": wallet.to_string(),
        "wallet_hex": h(wallet.as_ref()),
        "registry_pdas": pdas,
        "commitments": [default, bigger],
        "empty_node": h(merkle::node_hash(&merkle::EMPTY_LEAF,&merkle::EMPTY_LEAF).as_ref()),
        "lock": {"nonce": h(&nonce), "unlock": h(&unlock), "lock": h(lock.as_ref()), "nonce2": h(&nonce2), "lock2": h(lock2.as_ref()), "unlock2": h(&*w.unlock(&nonce2))},
        "passphrase_lock": {"passphrase": "correct horse battery staple", "nonce": h(&nonce), "lock": h(pp.lock(&nonce).as_ref()), "unlock": h(&*pp.unlock(&nonce))},
        "instructions": {"create": h(&ix_create), "update": h(&ix_update), "close": h(&ix_close),
            "create_with_deposit": {"program_id": programs[1].to_string(), "payer": Pubkey::new_from_array([9;32]).to_string(), "deposit": 1_684_320u64,
              "transfer_program": ixs[0].program_id.to_string(), "transfer_data": h(&ixs[0].data), "transfer_accounts": metas(&ixs[0]),
              "create_program": ixs[1].program_id.to_string(), "create_data": h(&ixs[1].data), "create_accounts": metas(&ixs[1])}},
        "registry_account": {"program_id": programs[1].to_string(), "hex": h(&buf)},
    });
    let _ = SchemeId::ALL; let _ = &RustCryptoBackend as &dyn std::any::Any; let _ = <RustCryptoBackend as SignatureBackend>::verify;
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
