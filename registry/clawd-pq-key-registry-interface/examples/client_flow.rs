//! Offline client flow for the PQ key registry: everything a wallet or
//! dapp does *before* and *after* submitting a transaction, with no
//! network access and no signing.
//!
//! ```sh
//! cargo run -p clawd-pq-key-registry-interface --example client_flow
//! ```
//!
//! Steps shown:
//!
//! 1. Build a PQ key set and the authority-bound Merkle commitment.
//! 2. Derive the record PDA and build the `Register` / `Replace` /
//!    `Remove` instructions (submit them with any Solana client: the
//!    authority signs with its ordinary Ed25519 key).
//! 3. Decode a registry record the way a reader would after fetching the
//!    record account from an RPC endpoint.
//! 4. Build and verify an inclusion proof for one key, the off-chain
//!    check a verifier performs against the on-chain commitment.
//!
//! The key bytes below are deterministic patterns, not real PQ keys; a
//! real wallet derives them with `clawd-pq-signatures` from its Ed25519
//! seed. A TypeScript client does the same four steps with the byte
//! layouts in `docs/PQ-KEY-REGISTRY-INTEGRATION.md`; the shared vectors
//! in `vectors/pq-key-registry-v1.json` pin the formats across languages.

use clawd_pq_key_registry_interface::{
    authority_commitment,
    commitment::{inclusion_proof, sort_keys},
    find_record_address, instruction,
    state::RegistryRecord,
    verify_inclusion, PqPublicKey, SchemeId, PROGRAM_ID,
};
use solana_address::Address;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Key set + commitment. Scheme ids must be strictly ascending;
    //    `sort_keys` puts an arbitrary wallet-side set in wire order.
    let authority = Address::new_from_array([0x11; 32]);
    let mut keys = vec![
        PqPublicKey {
            scheme: SchemeId::SLH_DSA_SHA2_128S,
            key: (0..32).map(|i| 0xa0 + i as u8).collect(),
        },
        PqPublicKey {
            scheme: SchemeId::FN_DSA_512,
            key: (0..897).map(|i| (i % 251) as u8).collect(),
        },
    ];
    sort_keys(&mut keys);
    let schemes: Vec<SchemeId> = keys.iter().map(|k| k.scheme).collect();
    let commitment = authority_commitment(&authority.to_bytes(), &keys)?;
    println!("program:    {PROGRAM_ID}");
    println!("authority:  {authority}");
    println!("commitment: {}", hex(&commitment));

    // 2. PDA + instructions.
    let (record, bump) = find_record_address(&authority);
    println!("record PDA: {record} (bump {bump})");
    let register = instruction::register(&authority, commitment, schemes.clone())?;
    println!(
        "register:   {} accounts, data {}",
        register.accounts.len(),
        hex(&register.data)
    );
    let replace = instruction::replace(&authority, commitment, schemes)?;
    println!(
        "replace:    {} accounts, data {}",
        replace.accounts.len(),
        hex(&replace.data)
    );
    let remove = instruction::remove(&authority);
    println!(
        "remove:     {} accounts, data {}",
        remove.accounts.len(),
        hex(&remove.data)
    );

    // 3. Decode a record (here: one packed locally with the deposit the
    //    default Rent sysvar implies; on a live cluster the bytes come
    //    from `getAccountInfo` on the record PDA).
    let stored = RegistryRecord {
        authority: authority.to_bytes(),
        commitment,
        schemes: vec![SchemeId::FN_DSA_512, SchemeId::SLH_DSA_SHA2_128S],
        deposit_lamports: 1_726_080,
        registered_slot: 1000,
        updated_slot: 2000,
    };
    let decoded = RegistryRecord::unpack(&stored.pack()?)?;
    assert_eq!(decoded, stored);
    println!(
        "record:     authority {} commitment {} schemes {:?} deposit {} slots {}/{}",
        Address::new_from_array(decoded.authority),
        hex(&decoded.commitment),
        decoded.schemes.iter().map(|s| s.name()).collect::<Vec<_>>(),
        decoded.deposit_lamports,
        decoded.registered_slot,
        decoded.updated_slot,
    );

    // 4. Inclusion proof for the second key, verified against the
    //    commitment exactly as an off-chain verifier would.
    let proof = inclusion_proof(&keys, 1)?;
    assert!(verify_inclusion(
        &authority.to_bytes(),
        &commitment,
        &keys[1],
        &proof
    ));
    println!(
        "proof:      key 1 ({}) included, proof bytes {}",
        keys[1].scheme.name(),
        hex(&proof.to_bytes())
    );
    Ok(())
}
