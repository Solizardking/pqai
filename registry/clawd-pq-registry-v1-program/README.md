# clawd-pq-registry-v1-program (EXPERIMENTAL, UNAUDITED)

On-chain program for the **Solana PQ Key Registry v1** protocol
(`solana-program/pq-key-registry`, `docs/PROTOCOL.md`, frozen v1). It binds a
wallet to a 32-byte Merkle root over post-quantum public keys and is
byte-compatible with the official program:

| PROTOCOL.md | Here |
|---|---|
| Instructions `0 Create(root, lock_nonce, lock)`, `1 Update(new_root, unlock, next_lock_nonce, next_lock)`, `2 Close(unlock)`, fixed length | `interface::RegistryInstruction::unpack` |
| Account lists (`[s] wallet, [w] registry, system_program` / `[s] wallet, [w] registry` / `+ [w] destination`) | `process_create`, `process_update`, `process_close` |
| PDA `[b"registry", wallet]`, 114-byte account (version, bump, wallet, root, lock_nonce, lock) | `interface::{REGISTRY_SEED, Registry}` |
| Prefund-style `Create`: client transfers the rent-exempt minimum first, program calls `CreateAccountAllowPrefund` without funding; pre-existing lamports count; `AccountNotRentExempt` | `process_create` |
| Update lock `lock = H(tag(lock) ‖ unlock)`, 16-byte nonce, checked on `Update` and `Close` | `load`, `interface::lock_of` |
| `ZeroRoot`, `ZeroLock`, `LockReused`, `NotTopLevel` | `process_*`, `stack_height` |
| Errors `Custom(0..9)` | `interface::RegistryError` |

It is adapted from the official Apache-2.0 program; the instruction handlers
are upstream's, unchanged (see `NOTICE`). The client side (key derivation,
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

The official program's `.so`, dropped in as `SBF_OUT_DIR`, passes the same
14 Mollusk tests (all but the host-only parity and unit tests).
