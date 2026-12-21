//! Offline v1 registration flow, PROTOCOL.md "Requirements for other
//! clients": run the KATs, self-check every key, build the root, derive a
//! fresh update lock, and print the key file plus the two `Create`
//! instructions. Nothing is signed or sent.
//!
//! ```text
//! cargo run --release --example offline_register -- [wallet_seed_hex] [program_id_base58]
//! ```
//!
//! Defaults: the test seed `07` x 32 and the official placeholder program ID
//! (all zeros), since the official program has no deployment ID yet.

use {
    clawd_pq_registry_v1_compat::{
        backend::RustCryptoBackend,
        derive::{new_lock_nonce, WalletSeed},
        instruction, kat,
        keyfile::KeyFile,
        keyset::KeySet,
        state, tree, OFFICIAL_PROGRAM_ID_PLACEHOLDER,
    },
    solana_pubkey::Pubkey,
};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: [u8; 32] = args
        .next()
        .map(|h| {
            hex::decode(h)
                .expect("hex seed")
                .try_into()
                .expect("32 bytes")
        })
        .unwrap_or([7; 32]);
    let program: Pubkey = args
        .next()
        .map(|s| s.parse().expect("base58 program id"))
        .unwrap_or(Pubkey::new_from_array(OFFICIAL_PROGRAM_ID_PLACEHOLDER));

    let key_set = KeySet::default();
    let schemes: Vec<_> = key_set.entries().map(|(s, _)| s).collect();
    kat::check(&RustCryptoBackend, &schemes).expect("known-answer tests");
    let wallet = WalletSeed::new(seed);
    let c = tree::checked_commitment(&RustCryptoBackend, &wallet, &key_set).expect("self-check");
    let nonce = new_lock_nonce();
    let lock = wallet.lock(&nonce);
    let w = Pubkey::new_from_array(wallet.address());
    let (registry, bump) = state::find_registry_address(&program, &w);
    let [transfer, create] = instruction::create_with_deposit(
        &program,
        &w,
        &w,
        // Offline, so the Rent sysvar cannot be read here: the 2026-12-11
        // mainnet/devnet value PROTOCOL.md quotes. Online clients must use
        // getMinimumBalanceForRentExemption(114) minus what the PDA holds.
        state::DEPOSIT_MAINNET_2026_12_11,
        c.root(),
        nonce,
        lock,
    );
    println!("wallet      {w}");
    println!("key set     {key_set}");
    println!("root        {}", hex::encode(c.root()));
    println!("program     {program}");
    println!("registry    {registry} (bump {bump})");
    println!(
        "ix[0]       system transfer {} lamports, data {}",
        state::DEPOSIT_MAINNET_2026_12_11,
        hex::encode(&transfer.data)
    );
    println!("ix[1]       Create data {}", hex::encode(&create.data));
    println!("key file:\n{}", KeyFile::from_commitment(&c).to_json());
}
