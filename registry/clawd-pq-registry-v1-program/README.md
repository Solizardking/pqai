# clawd-pq-registry-v1-program (EXPERIMENTAL, UNAUDITED)

On-chain program for the **Solana PQ Key Registry v1** protocol
(`solana-program/pq-key-registry`, `docs/PROTOCOL.md`, frozen v1). It binds a
wallet to a 32-byte Merkle root over post-quantum public keys and is
byte-compatible with the official program:

| PROTOCOL.md | Here |
|---|---|
| Instructions `0 Create(root, lock_nonce, lock)`, `1 Update(new_root, unlock, next_lock_nonce, next_lock)`, `2 Close(unlock)`, fixed length | `interface::{RegistryInstruction, CreateData, UpdateData, CloseData}`, `exact` |
| Account lists (`[s] wallet, [w] registry, system_program` / `[s] wallet, [w] registry` / `+ [w] destination`) | `process_create`, `process_update`, `process_close` |
| PDA `[b"registry", wallet]`, 114-byte account (version, bump, wallet, root, lock_nonce, lock) | `interface::{REGISTRY_SEED, Registry}` |
| Prefund-style `Create`: client transfers the rent-exempt minimum first, program calls `CreateAccountAllowPrefund` without funding; pre-existing lamports count; `AccountNotRentExempt` | `process_create` |
| Update lock `lock = H(tag(lock) ‖ unlock)`, 16-byte nonce, checked on `Update` and `Close` | `load`, `interface::lock_of` |
| `ZeroRoot`, `ZeroLock`, `LockReused`, `NotTopLevel` | `process_*`, `stack_height` |
| Errors `Custom(0..9)` | `interface::RegistryError` |

It is adapted from the official Apache-2.0 program at commit `a1fb25a`
(2026-12-18): the instruction handlers are upstream's, with one deviation
(see `NOTICE` and below). The client side (key derivation,
root, locks, instruction builders) is `../clawd-pq-registry-v1-compat`, which
the tests use to build every instruction. The Clawd-format program
(`../clawd-pq-key-registry-program`) is a separate program and is not changed.

**Program ID.** The program works under whatever ID it is deployed at (it
derives PDAs from the `program_id` the runtime passes). `ID` is for clients:
the all-zero placeholder (as upstream), or the base58 value of
`CLAWD_PQ_REGISTRY_V1_PROGRAM_ID` at build time. No keypair is generated or
committed by this crate. `cargo build-sbf` writes a throwaway
`*-keypair.json` next to the `.so` under `target/deploy/`; `target/` is
git-ignored. Do not commit it.

**Status.** Tested under Mollusk only. Not deployed to any cluster. Not audited.

## Build and test

Needs Rust 1.98.1 (`rust-toolchain.toml`, for mollusk-svm 0.18 / Agave 4.4)
and `cargo-build-sbf` (Agave 4.4.x, platform-tools v1.57).

```sh
cd clawd-pq-registry-v1-program

# 1. Build the program and the CPI test fixture (writes target/deploy/*.so).
cargo build-sbf
cargo build-sbf --manifest-path tests/fixtures/cpi-caller/Cargo.toml

# 2. Run the tests against the built .so.
cargo test --release
```

If you build with another output directory (`--sbf-out-dir DIR` or a custom
`CARGO_TARGET_DIR`), set `SBF_OUT_DIR=DIR` for step 2. On aarch64 Linux,
where Anza ships no Agave release, `cargo install cargo-build-sbf --version
=4.4.0 --locked` works and downloads platform-tools by itself.

Optional program ID for clients:

```sh
CLAWD_PQ_REGISTRY_V1_PROGRAM_ID=<base58> cargo build-sbf
```

## Tests

- `src/interface.rs` (4 unit tests): error codes 0-9, the official lock
  vector, account layout and offsets, instruction lengths.
- `tests/program.rs` (7): the official program tests, ported. Create →
  Update → Close; deposit checks; bad input on Create (zero root,
  already initialized, zero lock, foreign PDA, missing signature,
  read-only registry, wrong System Program); `NotTopLevel` via a CPI caller
  for all three instructions; ownership, zero root/lock, `LockReused`,
  `InvalidDestination`, `Uninitialized`, non-PDA, foreign owner; wrong
  unlock; missing signature, read-only accounts, too few accounts, bad data.
- `tests/spec_conformance.rs` (6): each error code 0-9 produced by name and
  all ten covered; prefund `Create` inside one transaction built by
  `create_with_deposit`; a griefed or over-funded PDA cannot block `Create`;
  a short deposit fails; the update lock over a chain of updates (stale
  unlocks refused on `Update` and `Close`); malformed data; compute units.
- `tests/e2e_official_vectors.rs` (1): wallet seed `07×32` → compat client
  derives the root `59a7565c…f81b` (full keygen and self-check), the locks
  and the instructions, which must equal the official cross-implementation
  vectors; then `Transfer + Create`, `Update`, `Close` run as transactions
  under the vectors' program ID, and the account bytes must equal the
  vectors' 114-byte account (and the vector with the next lock after
  `Update`).
- `tests/interface_parity.rs` (4, host only): this crate's `no_std`
  interface against the compat crate (constants, lock hash, account bytes,
  instruction decoding).

## Upstream a1fb25a, and the one deviation

Upstream moved the interface to wincode zero-copy types and
`solana_hash::Hash`, split `check_registry_account` out of `load`, and made
ML-DSA-44 mandatory as the first key-set entry (enforced client-side; the
compat crate's `key_set.rs` now does the same). The Merkle hashing, account
layout and error codes did not change.

Deposit: upstream now quotes 623,150 lamports for the 114-byte account
((114 + 128) bytes × 2,575 lamports per byte, the rent-exempt minimum).

**Strict length.** wincode's `ZeroCopy::from_bytes` reads a prefix and
ignores trailing bytes, so the upstream program at `a1fb25a` accepts
`Create`/`Update`/`Close` data with extra bytes appended. PROTOCOL.md says
data of the wrong length fails with `InvalidInstructionData`; this program
checks the exact length first (`exact` in `src/lib.rs`). The upstream `.so`,
dropped in as `SBF_OUT_DIR`, therefore fails `malformed_instruction_data`
and passes the other Mollusk tests.

Compute units under Mollusk, same harness, PDA bump 253:

| | Create | Update | Close |
|---|---|---|---|
| this program | 2,608 | 612 | 609 |
| upstream `.so` (`a1fb25a`) | 2,588 | 592 | 594 |

The length check itself costs nothing measurable (2,600 / 605 / 611 with it
disabled); the remaining ~15-20 CU difference comes from the build, not the
handler code. Create cost depends on the bump: upstream quotes
1,924 + 332 × (255 − bump), so 1,924-3,916 CU over the first seven bumps.
