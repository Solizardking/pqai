# Validation

Commands and what each one does and does not establish. Run from the repo root.

## Dependency-free (Python 3.10+)

```sh
python3 scripts/clawd/check_vectors.py
```
Recomputes registry leaves, Merkle roots, commitments, inclusion proofs,
instruction data, record bytes and HKDF-SHA512 seed derivation from the JSON
vectors alone. Expected: `checked 4 registry cases and 4 signature entries: OK`.
It does **not** recheck PDA addresses or PQ public keys/signatures.

## Integrations

```sh
python3 scripts/check_integrations.py
```
Checks the PQSB pin and runs the `molt` (Falcon verifier) and `bunker-mode` tests.

## Rust

Known issue: the full workspace does not resolve (the program crate's `litesvm`
dev-dependency conflicts with the pinned Solana crates, and there is no
`Cargo.lock`), so `--locked` commands fail. The signatures crate builds in a
workspace without the program crate; run
`cargo test -p clawd-pq-signatures --all-features --release --test vectors` there.

```sh
cargo test --workspace --all-features --release --locked --lib
cargo test -p clawd-pq-signatures --all-features --release --locked --test vectors
```
Unit tests and signature vectors. Requires a Rust toolchain compatible with the
workspace. Registry interface tests: `registry/clawd-pq-key-registry-interface/tests/{vectors,lean_conformance}.rs`;
program tests: `registry/clawd-pq-key-registry-program/tests/litesvm.rs`.
A passing host test is not on-chain verification.

## Lean

```sh
cd formal
lake build
lake exe conformance ../vectors/pq-key-registry-v1.json
```
Toolchain pinned in `formal/lean-toolchain` (core Lean, no Mathlib). Six goals
contain `sorry` (five in `PqRegistry/Serialization.lean`, one in
`PqRegistry/Theorems.lean`); a successful build is not a complete proof.
The Rust-conformance test can be forced with `CLAWD_REQUIRE_LEAN=1`.

## Limitations

- The Lean model is hand-written; proofs concern the model, not deployed bytes.
- Vectors fix formats; they do not measure compute or transaction acceptance.
- Everything here is experimental and unaudited.
- Record the toolchain, dependency revisions, inputs and raw output when you
  report a measurement; label estimates as estimates.
