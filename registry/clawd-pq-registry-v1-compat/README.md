# clawd-pq-registry-v1-compat (EXPERIMENTAL, UNAUDITED)

Client-side compatibility layer for the **Solana PQ Key Registry v1**
protocol (`solana-program/pq-key-registry`, `docs/PROTOCOL.md`, frozen v1).
It is added beside the Clawd registry (`clawd-pqkr-v1`) and changes none of
it: the Clawd program on Clawd Chain
(`ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`) keeps its own format.

| PROTOCOL.md section | Module |
|---|---|
| Conventions, domain tags | `lib.rs` (`tags`, `tag_len`) |
| Signature schemes (IDs, sizes, seed lengths) | `scheme` |
| Known answers | `kat` + `tests/official_*_kat.rs` |
| Key derivation (HKDF-SHA256) | `derive::WalletSeed` |
| Key tree, key sets, proofs, root | `merkle`, `key_set`, `keyset`, `tree` |
| Imported keys | `tree::checked_commitment_with` |
| Self-check | `tree::checked_commitment` |
| Key file | `keyfile` |
| Update lock, passphrase lock | `lock`, `derive::LockSecret` |
| Registry account (114 B), PDA `[b"registry", wallet]` | `state` |
| Instructions `Create`/`Update`/`Close` | `instruction` |
| Clawd → v1 migration mapping | `clawd` |

The logic is vendored from the official Apache-2.0 crates
(`solana-pq-key-registry-interface`, `solana-pq-key-registry-keygen`) with
the PQ backends pinned exactly as upstream pins them (`ml-dsa =0.1.2`,
`slh-dsa =0.2.0-rc.5`, `tide-fn-dsa =0.5.0`). It is its own Cargo workspace
(excluded from the SDK workspace) because those pins do not co-resolve with
the older `slh-dsa 0.2.0` / `fn-dsa 0.4` the Clawd crates use.

## Tests

```text
cargo test --release        # in this directory
```

- `tests/official_nist_kat.rs`: NIST ACVP keyGen vectors for ML-DSA-44/65/87
  and the six SLH-DSA sets (18 vectors), and every round-3 Falcon KAT key
  pair for FN-DSA-R3-512/1024 (200 pairs) plus one signature per set.
- `tests/official_fn_dsa_r3_kat.rs`: re-derives the round-3 KAT seeds from
  the NIST AES-256-CTR DRBG.
- `tests/official_cross_impl.rs`: byte-for-byte agreement with vectors the
  official crates produced (`../../vectors/solana-pq-key-registry-v1/official-cross-impl.json`,
  generator in `tools/gen_official_vectors.rs`): keygen seeds, public keys,
  leaves, proofs, tree root, root, key file JSON, seed and passphrase locks,
  registry PDA, account bytes, instruction bytes and account metas.

## Example

```text
cargo run --release --example offline_register -- [seed_hex] [program_id]
```

Prints the root, registry PDA, the deposit transfer + `Create` instruction
data and the key file. Nothing is signed or sent. The official program ID is
still an all-zero placeholder upstream (which is also the System Program
ID), so pass the real one once it is published.
