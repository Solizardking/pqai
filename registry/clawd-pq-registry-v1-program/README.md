# clawd-pq-registry-v1-program (EXPERIMENTAL, UNAUDITED)

> **Compatibility hold (2026-12-26):** The implementation and receipts below remain pinned to historical upstream `a1fb25a`. Upstream [PR #67](https://github.com/solana-program/pq-key-registry/pull/67) changed Update/Close authorization and the registry layout; it was merged at `c9fedb9979a0d928b78c2cc9db03fadb90734958`. This port does **not** yet implement that revision. Do not use its legacy instruction builders or account decoder for the newer protocol or for real assets. The separate Clawd-format deployment remains unchanged. See [compatibility upgrade plan](REBASE-67.md).

On-chain program for the **Solana PQ Key Registry v1** protocol
(`solana-program/pq-key-registry`, `docs/PROTOCOL.md`, frozen v1). It binds a
wallet to a 32-byte Merkle root over post-quantum public keys and is
byte-compatible with the official program:

| PROTOCOL.md | Here |
|---|---|
| Instructions `0 Create(root, lock_nonce, lock)`, `1 Update(new_root, unlock, next_lock_nonce, next_lock)`, `2 Close(unlock)`, fixed length | `interface::{RegistryInstruction, CreateData, UpdateData, CloseData, exact}` (wincode zero-copy, exact length) |
| Account lists (`[s] wallet, [w] registry, system_program` / `[s] wallet, [w] registry` / `+ [w] destination`) | `process_create`, `process_update`, `process_close` |
| PDA `[b"registry", wallet]`, 114-byte account (version, bump, wallet, root, lock_nonce, lock) | `interface::{REGISTRY_SEED, Registry}` (wincode zero-copy) |
| Prefund-style `Create`: client transfers the rent-exempt minimum first, program calls `CreateAccountAllowPrefund` without funding; pre-existing lamports count; `AccountNotRentExempt` | `process_create` |
| Update lock `lock = H(tag(lock) ‖ unlock)`, 16-byte nonce, checked on `Update` and `Close` | `load`, `interface::lock_of` |
| `ZeroRoot`, `ZeroLock`, `LockReused`, `NotTopLevel` | `process_*`, `stack_height` |
| Errors `Custom(0..9)` | `interface::RegistryError` |

It is adapted from the official Apache-2.0 program (synced to `a1fb25a`); the
instruction handlers are upstream's apart from an exact-length check on
instruction data (see `NOTICE`). The client side (key derivation,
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
and `cargo-build-sbf` (Agave 4.4.x, platform-tools v1.57). On a fresh
aarch64 Debian box, `cargo install` needs a C toolchain first
(`build-essential`).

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

CI builds with the checked releases in `scripts/ci_tools.py` (Agave 4.4.2,
platform-tools v1.57) and compares the program with `program.so.sha256`. A change
to the source or the tools has to update that file.

## Tests

Synced with upstream `a1fb25a` (2026-12-18); see `NOTICE`.

- `src/interface.rs` (4 unit tests): error codes 0-9, the official lock
  vector, account layout and offsets (wincode zero-copy), instruction
  layout, discriminators and exact lengths.
- `tests/upstream_access.rs` (7) and `tests/upstream_create.rs` (9): the
  official program tests at `a1fb25a` (`program/tests/{access,create}.rs`,
  cb3fa69 #51), ported through a small interface shim
  (`tests/upstream_common`). Lifecycle; deposit; bad input on `Create`;
  empty system account; same-root update rotates the lock; close to the
  wallet; close overflow; `create_with_deposit` in a transaction; Close and
  Create again in one transaction; `NotTopLevel` via a CPI caller;
  ownership; unlock; signature and accounts; malformed registry data
  (empty, short, version 0, version 2 → `InvalidAccountData`).
- `tests/spec_conformance.rs` (7): each error code 0-9 produced by name and
  all ten covered; prefund `Create` inside one transaction built by
  `create_with_deposit`; a griefed or over-funded PDA cannot block `Create`;
  a short deposit fails; the update lock over a chain of updates (stale
  unlocks refused on `Update` and `Close`); malformed data (including one
  trailing byte); compute units, and `Create` by PDA bump.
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

The official `a1fb25a` program's `.so`, dropped in as `SBF_OUT_DIR`, passes
27 of these 28 Mollusk tests. The exception is `malformed_instruction_data`:
upstream now reads instruction fields with `wincode::ZeroCopy::from_bytes`,
which ignores trailing bytes, so `Close` with 34 bytes of data gets past
decoding (it then fails on accounts). This crate keeps PROTOCOL.md's rule
that data of the wrong length is `InvalidInstructionData`.

## Compute units

Measured under Mollusk (Agave 4.4.2), as upstream's
`program/benches/compute_units.md`:

| | this crate | upstream a1fb25a |
|---|---|---|
| Create, bump 255 | 1,944 | 1,924 |
| Create, bump 254 | 2,276 | 2,256 |
| Create, bump 253 | 2,608 | 2,588 |
| Create, bump 249 | 3,936 | 3,916 |
| Update | 612 | 592 |
| Close | 609 | 596 / 594 |

`Create` costs 1,944 + 332 × (255 − bump): `derive_program_address` pays
one address derivation per bump candidate (before the sync, with
`find_program_address`, `Create` was about 6,200). The extra ~20 CU are the
exact-length check.

## Deposit

`Create` needs the rent-exempt minimum for 114 bytes at the PDA, read from
the Rent sysvar: `(128 + 114) × lamports_per_byte`. PROTOCOL.md quotes
623,150 lamports for mainnet and devnet on 2026-12-11 (2,575 per byte).
Mollusk and a fresh test validator use Agave's `Rent::default()`, 1,684,320
lamports, which the tests and vectors use. Clients must read the Rent sysvar
(`getMinimumBalanceForRentExemption(114)`), not hard-code either value.
