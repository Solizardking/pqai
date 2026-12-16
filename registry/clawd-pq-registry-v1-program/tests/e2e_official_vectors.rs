//! End to end with the official cross-implementation vectors
//! (`vectors/solana-pq-key-registry-v1/official-cross-impl.json`, produced by
//! the official solana-program/pq-key-registry crates for wallet seed
//! `07×32`).
//!
//! The compat client derives the wallet, the registered root (full PQ keygen
//! and self-check of the default key set), the update locks and the
//! instructions; the instruction bytes and metas must equal the vectors. The
//! instructions then run, as transactions, against the compiled program in
//! Mollusk under the vectors' program ID, and the registry account bytes must
//! equal the vectors' account bytes.

mod common;

use {
    clawd_pq_registry_v1_compat::{
        backend::RustCryptoBackend,
        derive::WalletSeed,
        instruction,
        keyset::KeySet,
        state::{find_registry_address, Registry, ACCOUNT_LEN, ACCOUNT_VERSION},
        tree,
    },
    common::{system_account, SOL, SYSTEM_PROGRAM_ID},
    mollusk_svm::{program::keyed_account_for_system_program, result::types::TransactionProgramResult},
    serde_json::Value,
    solana_account::Account,
    solana_instruction::Instruction,
    solana_pubkey::Pubkey,
    std::str::FromStr,
};

const VECTORS: &str =
    include_str!("../../../vectors/solana-pq-key-registry-v1/official-cross-impl.json");

fn hx(v: &Value) -> Vec<u8> {
    hex::decode(v.as_str().unwrap()).unwrap()
}
fn h32(v: &Value) -> [u8; 32] {
    hx(v).try_into().unwrap()
}
fn h16(v: &Value) -> [u8; 16] {
    hx(v).try_into().unwrap()
}
fn pk(v: &Value) -> Pubkey {
    Pubkey::from_str(v.as_str().unwrap()).unwrap()
}

fn assert_metas(ix: &Instruction, metas: &Value) {
    let metas = metas.as_array().unwrap();
    assert_eq!(ix.accounts.len(), metas.len());
    for (a, m) in ix.accounts.iter().zip(metas) {
        assert_eq!(a.pubkey, pk(&m["pubkey"]));
        assert_eq!(a.is_signer, m["is_signer"].as_bool().unwrap());
        assert_eq!(a.is_writable, m["is_writable"].as_bool().unwrap());
    }
}

#[test]
fn official_vectors_create_update_close() {
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    let cwd = &v["instructions"]["create_with_deposit"];

    // Client side: wallet, root, locks.
    assert_eq!(h32(&v["wallet_seed"]), [7u8; 32]);
    let seed = WalletSeed::new([7u8; 32]);
    let wallet = Pubkey::new_from_array(seed.address());
    assert_eq!(wallet, pk(&v["wallet"]));

    let c0 = &v["commitments"][0];
    let ks: KeySet = c0["key_set"].as_str().unwrap().parse().unwrap();
    let root = tree::checked_commitment(&RustCryptoBackend, &seed, &ks)
        .unwrap()
        .root();
    assert_eq!(root, h32(&c0["root"]));
    assert_eq!(
        hex::encode(root),
        "59a7565ce55f3dd4b3d4e1b9ca0e51970f7664a4ea2bdb4ad5edaca3cd66f81b"
    );

    let lk = &v["lock"];
    let (nonce, nonce2) = (h16(&lk["nonce"]), h16(&lk["nonce2"]));
    let (lock, lock2) = (seed.lock(&nonce), seed.lock(&nonce2));
    let (unlock, unlock2) = (*seed.unlock(&nonce), *seed.unlock(&nonce2));
    assert_eq!((lock, lock2), (h32(&lk["lock"]), h32(&lk["lock2"])));
    assert_eq!((unlock, unlock2), (h32(&lk["unlock"]), h32(&lk["unlock2"])));

    // Program ID and PDA from the vectors.
    let program_id = pk(&v["registry_account"]["program_id"]);
    assert_eq!(program_id, pk(&cwd["program_id"]));
    let pda = v["registry_pdas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| pk(&p["program_id"]) == program_id)
        .unwrap();
    let (registry, bump) = find_registry_address(&program_id, &wallet);
    assert_eq!(registry, pk(&pda["registry"]));
    assert_eq!(bump as u64, pda["bump"].as_u64().unwrap());

    // Instructions built by the compat client equal the vectors.
    let payer = pk(&cwd["payer"]);
    let deposit = cwd["deposit"].as_u64().unwrap();
    let create = instruction::create_with_deposit(
        &program_id, &payer, &wallet, deposit, root, nonce, lock,
    );
    assert_eq!(create[0].program_id, pk(&cwd["transfer_program"]));
    assert_eq!(create[0].data, hx(&cwd["transfer_data"]));
    assert_metas(&create[0], &cwd["transfer_accounts"]);
    assert_eq!(create[1].program_id, pk(&cwd["create_program"]));
    assert_eq!(create[1].data, hx(&cwd["create_data"]));
    assert_eq!(create[1].data, hx(&v["instructions"]["create"]));
    assert_metas(&create[1], &cwd["create_accounts"]);
    let update = instruction::update(&program_id, &wallet, root, unlock, nonce2, lock2);
    assert_eq!(update.data, hx(&v["instructions"]["update"]));
    let close = instruction::close(&program_id, &wallet, &payer, unlock2);
    assert_eq!(close.data, hx(&v["instructions"]["close"]));

    // Execute against the compiled program.
    let mollusk = common::mollusk(&program_id);
    assert_eq!(mollusk.sysvars().rent.minimum_balance(ACCOUNT_LEN), deposit);

    let r = mollusk.process_transaction_instructions(
        &create,
        &[
            (payer, system_account(SOL)),
            (wallet, system_account(SOL)),
            (registry, Account::default()),
            keyed_account_for_system_program(),
        ],
        None,
    );
    assert_eq!(r.program_result, TransactionProgramResult::Success);
    let acct = r.get_account(&registry).unwrap().clone();
    assert_eq!(acct.owner, program_id);
    assert_eq!(acct.lamports, deposit);
    // Byte-exact against the official account vector.
    assert_eq!(acct.data, hx(&v["registry_account"]["hex"]));
    assert_eq!(
        Registry::unpack_initialized(&acct.data).unwrap(),
        Registry {
            account_version: ACCOUNT_VERSION,
            bump,
            wallet: wallet.to_bytes(),
            root,
            lock_nonce: nonce,
            lock,
        }
    );
    let payer_after_create = r.get_account(&payer).unwrap().clone();
    assert_eq!(payer_after_create.lamports, SOL - deposit);

    let r = mollusk.process_transaction_instructions(
        &[update],
        &[(wallet, system_account(SOL)), (registry, acct.clone())],
        None,
    );
    assert_eq!(r.program_result, TransactionProgramResult::Success);
    let acct2 = r.get_account(&registry).unwrap().clone();
    // The vector account with the next nonce and lock in place.
    let mut expected = hx(&v["registry_account"]["hex"]);
    expected[66..82].copy_from_slice(&nonce2);
    expected[82..114].copy_from_slice(&lock2);
    assert_eq!(acct2.data, expected);
    assert_eq!(acct2.lamports, deposit);

    let r = mollusk.process_transaction_instructions(
        &[close],
        &[
            (wallet, system_account(SOL)),
            (registry, acct2),
            (payer, payer_after_create),
        ],
        None,
    );
    assert_eq!(r.program_result, TransactionProgramResult::Success);
    assert_eq!(r.get_account(&payer).unwrap().lamports, SOL);
    let closed = r.get_account(&registry).unwrap();
    assert_eq!(
        (closed.lamports, closed.data.len(), closed.owner),
        (0, 0, SYSTEM_PROGRAM_ID)
    );
}
