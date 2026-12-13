//! The official v1 known-answer fixtures, copied byte-for-byte from
//! solana-program/pq-key-registry `keygen/kat/`.

pub const NIST_ACVP_KEYGEN: &str =
    include_str!("../../../vectors/solana-pq-key-registry-v1/nist_acvp_keygen.json");
pub const FN_DSA_R3: &str = include_str!("../../../vectors/solana-pq-key-registry-v1/fn_dsa_r3.json");
