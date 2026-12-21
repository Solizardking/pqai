# Solana PQ Key Registry v1 compatibility

Status (pqai: `registry/`): client crate on branch `pq-registry-v1-compat`; on-chain program crate
(`clawd-pq-registry-v1-program`) added on the local branch `pq-registry-v1-program`
(2026-12-15). The program is tested under Mollusk only: it is **not deployed** to any
cluster, and the deployed Clawd-format program is unchanged.
The spec it targets is `docs/PROTOCOL.md` of `solana-program/pq-key-registry` (frozen v1),
read from a shallow clone on 2026-12-12.

The Clawd registry (`clawd-pqkr-v1`, program `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`,
Clawd Chain only) and Solana v1 agree on the model: an ed25519 wallet commits a 32-byte SHA-256
Merkle root over PQ public keys, and no PQ signature is verified on chain. They share no bytes.
This branch therefore **adds** a v1 client next to the Clawd code and changes nothing in it.
"Clawd" below means `clawd-pq-key-registry-interface`, `clawd-pq-key-registry-program` and
`clawd-pq-signatures` as they are on `main`. pqai ships byte-identical copies of those crates,
so its column is the same.

## Compatibility matrix

| # | Requirement (PROTOCOL.md) | Official v1 | Clawd / pqai on `main` | Gap | With this branch |
|---|---|---|---|---|---|
| 1 | Integers | little-endian | little-endian | none | n/a |
| 2 | `H` | SHA-256 | SHA-256 | none | n/a |
| 3 | Domain tags | `tag(s)=len:u8‖s`, `solana-pq-key-registry/v1/{master,keygen,unlock,lock,leaf,node,root,passphrase}` | raw `clawd-pqkr-v1:{leaf,node,root}`, `clawd-pq-keygen-v1`, no length prefix | **yes** | `tags`, `tag_len` |
| 4 | Scheme IDs | 11 IDs: `0x0101-0x0103` ML-DSA, `0x0201-0x0202` FN-DSA-R3, `0x0301-0x0306` SLH-DSA | `0x0001` Falcon-512, `0x0010/0x0011` SLH-DSA-128s, `0x0020` ML-DSA-44; 4 implemented | **yes** | `scheme::SchemeId` (all 11), `clawd::v1_scheme_for` mapping |
| 5 | Seed derivation | HKDF-**SHA256**, salt `tag(master)`, info `tag(keygen)‖id:u16‖idx:u16`, L = scheme seed length (32/48/72/96) | HKDF-**SHA512**, salt `"clawd-pq-keygen-v1"`, info `…‖id:u16‖idx:u32`, L = 64, prefix used | **yes** | `derive::WalletSeed::keygen_seed` |
| 6 | Derivation input | 32-byte ed25519 seed, never the scalar; all hardened | 32-byte ed25519 seed | none | same |
| 7 | ML-DSA keygen | `KeyGen_internal(ξ)`, 32-byte seed | same primitive (`ml-dsa 0.1.2 from_seed`); passes ACVP when given the v1 seed | primitive OK, seed differs (#5) | `backend` |
| 8 | SLH-DSA keygen | `slh_keygen_internal(SK.seed,SK.prf,PK.seed)`, 3n split, all 6 "s" sets | same primitive, 128s only (`slh-dsa 0.2.0`); passes ACVP when given the v1 seed | 4 sets missing; seed differs | `backend` (all 6 sets, `slh-dsa =0.2.0-rc.5`) |
| 9 | FN-DSA-R3 keygen | round-3 Falcon reference: 48-byte seed into `shake256_init/inject/flip`, `logn` 9/10; pk = `0x00+logn ‖ h` at 14 bits | `fn-dsa 0.4` (FIPS 206 draft path) with a tagged, length-prefixed SHAKE256 stream from 32 bytes | **yes**: 0/100 round-3 KAT keys reproduced | `backend` via `tide-fn-dsa =0.5.0 keygen_from_seed_pqclean`; 200/200 KAT pairs |
| 10 | Known answers | NIST ACVP keyGen (2 per ML-DSA/SLH-DSA set, 18) + all 200 round-3 Falcon pairs + 1 signature per set; run before computing a root | own self-generated vectors only | **yes** | `kat::check`, `tests/official_nist_kat.rs`, `tests/official_fn_dsa_r3_kat.rs`, fixtures in `vectors/solana-pq-key-registry-v1/` |
| 11 | Tree shape | fixed height 5, 32 leaves, empty leaf `[0;32]`, every pair hashed incl. empty pairs | variable height, odd node carried up, max 8 keys | **yes** | `tree::KeyTree` |
| 12 | Leaf | `H(tag(leaf)‖id:u16‖key_index:u16‖H(pk))` | `H("clawd-pqkr-v1:leaf"‖id‖pk_len:u32‖pk)`, no key index | **yes** | `merkle::leaf_hash` |
| 13 | Node | `H(tag(node)‖l‖r)` | `H("clawd-pqkr-v1:node"‖l‖r)` | **yes** (tag) | `merkle::node_hash` |
| 14 | Key set | `n:u8‖n×(id:u16‖count:u8)`, sorted, counts ≥1, total ≤32, multiple keys per scheme, canonical leaf packing | one key per scheme, ≤8, scheme list stored on chain | **yes** | `key_set::EncodedKeySet`, `keyset::KeySet` (text form `0x0101=1,…`) |
| 15 | Registered root | `H(tag(root)‖wallet‖key_set‖tree_root)` | `H("clawd-pqkr-v1:root"‖authority‖key_count:u8‖root)` | **yes** | `merkle::registered_root` |
| 16 | Proof | exactly 5 siblings, direction from leaf-index bits; leaf index from key set | variable-length steps with an explicit side byte | **yes** | `KeyTree::proof`, `merkle::verify_key` |
| 17 | Self-check | KAT → derive → length check → sign+verify `"solana-pq-key-registry/v1/self-check"` → build root; register only that root | length validation only | **yes** | `tree::checked_commitment` |
| 18 | Imported keys | allowed only on explicit request; holder signs self-check; same leaves | any key list is accepted (no derived/imported distinction) | partial | `tree::checked_commitment_with` |
| 19 | Key file | JSON `solana-pq-key-registry/v1/keys`, camelCase, unknown fields rejected, root must verify | none | **yes** | `keyfile::KeyFile` (+ Python `verify_key_file`) |
| 20 | Update lock | `unlock = HKDF-Expand(PRK, tag(unlock)‖nonce:[16], 32)`, `lock = H(tag(lock)‖unlock)`, fresh random nonce each Create/Update | none: Replace/Remove are ed25519-only | **yes** | `derive::WalletSeed::{unlock,lock}`, `new_lock_nonce` |
| 21 | Passphrase lock | Argon2id(NFKC, `tag(passphrase)‖wallet`, 64 MiB, t=3, p=1, v=0x13, 32) | none | **yes** | `derive::LockSecret::from_passphrase` |
| 22 | PDA | `[b"registry", wallet]` | `[b"pq-key-registry", authority]` | **yes** | `state::find_registry_address` |
| 23 | Account | 114 B: version, bump, wallet, root, lock_nonce, lock | 120 B: `CLWDPQKR`, version, key_count, authority, commitment, schemes, deposit, slots | **yes** | `state::Registry` |
| 24 | Instruction data | `0 Create(root,lock_nonce,lock)`, `1 Update(new_root,unlock,next_nonce,next_lock)`, `2 Close(unlock)`, fixed length, no trailing bytes | `0 Register(commitment,count,schemes)`, `1 Replace(…)`, `2 Remove` | **yes** | `instruction::RegistryInstruction` |
| 25 | Account lists | Create `[s]wallet,[w]registry,system`; Update `[s]wallet,[w]registry`; Close `+[w]destination` | Register: authority signer+writable payer; Remove refunds to authority | **yes** | `instruction::{create,update,close}` |
| 26 | Create funding | client pre-funds PDA with System `Transfer`; program uses `CreateAccountAllowPrefund`; `AccountNotRentExempt` | program pays/tops up via `create_account`/`transfer`/`allocate`/`assign` | **yes (on-chain)** | **closed in `clawd-pq-registry-v1-program`** (Mollusk): prefund `Create` via `CreateAccountAllowPrefund`, pre-existing lamports count, `AccountNotRentExempt`; client side `create_with_deposit` |
| 27 | Top level only | CPI fails `NotTopLevel` (9) | no CPI check | **yes (on-chain)** | **closed in `clawd-pq-registry-v1-program`**: `sol_get_stack_height` check, tested through a CPI caller for `Create`, `Update`, `Close` |
| 28 | Zero root / zero lock / lock reuse | rejected (`ZeroRoot` 3, `ZeroLock` 7, `LockReused` 8) | zero commitment accepted | **yes (on-chain)** | **closed in `clawd-pq-registry-v1-program`**, plus the update lock (`WrongUnlock` 6) enforced on `Update` and `Close` |
| 29 | Error codes | `Custom(0..9)` as tabled | Clawd's own `RegistryError` | **yes (on-chain)** | **closed in `clawd-pq-registry-v1-program`**: codes 0-9 identical, each produced by a test |
| 30 | Versioning | values frozen; change needs `v2` tags, new scheme ID or account version | own namespace `clawd-pqkr-v1`, record version 1 | none (separate namespace) | v1 values pinned by tests |
| 31 | Program ID | placeholder all-zero (= System Program ID) until deployment | `ArWF…PWvD` on Clawd Chain | n/a | builders take `program_id` |

Client-side rows 3-25 are closed by `clawd-pq-registry-v1-compat` (Rust) and, for everything
that is hashing or encoding, by pqai's `src/pq_registry_v1.py`. Rows 22-29 on chain (PDA,
114-byte account, instruction bytes and account lists, prefund `Create`, `NotTopLevel`, the
update lock, the zero/reuse checks and error codes 0-9) are closed by the new
`clawd-pq-registry-v1-program`, adapted from the official Apache-2.0 program. Its tests are the
official program tests ported unchanged in substance, plus spec-conformance tests and an
end-to-end test that runs the official cross-implementation vectors through the compiled program
and gets the vectors' account bytes. (Synced with upstream a1fb25a on 2026-12-20: the official a1fb25a `.so` passes 27 of the program's 28 Mollusk tests; it now accepts trailing instruction bytes, which this program refuses. See the program README.)

Still open, stated plainly:

- **Not deployed.** No program ID has been generated; `ID` is the all-zero placeholder unless
  `CLAWD_PQ_REGISTRY_V1_PROGRAM_ID` is set at build time. Nothing runs on mainnet, devnet or
  Clawd Chain under the v1 format.
- **Mollusk only.** Not yet run on a validator (`solana-test-validator`/LiteSVM) or a live
  cluster; `CreateAccountAllowPrefund` needs the runtime feature `create_account_allow_prefund`
  on whatever cluster it is deployed to.
- **Unaudited.** Neither the official program nor this adaptation has had an audit.
- **The existing Clawd-format program** (`clawd-pq-key-registry-program`, mainnet
  `E47J9WGgbnTUE4fi5s9kfeq3cpgCGXV273itGNEA6weW`, Clawd Chain `ArWF…PWvD`) is unchanged and
  stays on the Clawd format; v1 registrations would live under a new program ID.
- The SBF build here used `cargo-build-sbf 4.4.0` / platform-tools v1.57 on aarch64 Linux;
  the `.so` hash is not yet reproduced on x86_64 or with `solana-verify`.

## Migration

The Clawd keys cannot be carried over. Derivation (#5), Falcon keygen (#9), leaf (#12) and root
(#15) all differ, so every key must be derived again under v1 from the same wallet seed.
`clawd::v1_key_set_for(&[0x0020, 0x0001, 0x0010])` maps Clawd's three implemented families to
the v1 default key set `0x0101=1,0x0201=1,0x0301=1`. `tree::checked_commitment` then gives the
v1 root. The test `migrating_the_clawd_default_scheme_list` checks that root against the one the
official crates computed. Since upstream 09fdd36 (#37) every v1 key set must contain ML-DSA-44, so a
Clawd record without `0x0020` no longer maps on its own: `clawd::v1_key_set_with_ml_dsa_44` adds one
ML-DSA-44 key.
