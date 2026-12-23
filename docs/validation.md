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

## Devnet receipts

```sh
python3 scripts/devnet_receipts.py
```
Re-checks the raw RPC responses in `receipts/devnet/` without a network: hashes, the
devnet genesis hash, every transaction signature, and the facts in `index.json`. It
does **not** prove that the cluster included a transaction; that is the RPC's word.
`--capture` fetches them again with read-only methods.

## The v1 registry crates

```sh
(cd registry/clawd-pq-registry-v1-compat && cargo +1.98.1 test --release --locked)
```
43 tests, including the official known answers. The program crate also needs
`cargo-build-sbf`; its README has the steps. Both run in CI.

## Rust

Toolchain: Rust 1.97.1 (pinned in `rust-toolchain.toml`; LiteSVM 0.18 needs it).
`Cargo.lock` is committed, so `--locked` works.

```sh
cargo test --workspace --all-features --release --locked --lib
cargo test -p clawd-pq-signatures --all-features --release --locked --test vectors
cargo test -p bitsol-vm --release --locked
```
Unit tests and signature vectors. Requires a Rust toolchain compatible with the
workspace. Registry interface tests: `registry/clawd-pq-key-registry-interface/tests/{vectors,lean_conformance}.rs`;
program tests: `registry/clawd-pq-key-registry-program/tests/litesvm.rs`.
A passing host test is not on-chain verification.

The LiteSVM integration tests (`cargo test -p clawd-pq-key-registry-program --test litesvm`)
build the SBF binary first and need `cargo-build-sbf` from the Agave/Solana CLI.
`lean_conformance` skips when `lake` is missing unless `CLAWD_REQUIRE_LEAN=1`.

## Lean

```sh
cd formal
lake build
lake exe conformance ../vectors/pq-key-registry-v1.json
```
Toolchain pinned in `formal/lean-toolchain` (core Lean, no Mathlib). The six
previously open goals now have proof bodies in the source; do not infer assurance
from that alone. The Rust-conformance test can be forced with `CLAWD_REQUIRE_LEAN=1`.

### Named Lean axiom audit

From a clean checkout at the revision under review, run:

```sh
python3 scripts/check_lean_axioms.py --self-test
(cd formal && lake build && lake exe conformance ../vectors/pq-key-registry-v1.json)
python3 scripts/check_lean_axioms.py --output artifacts/pqai-lean-audit.json
```

The audit imports the model and asks Lean for the transitive axiom dependencies of
all six declarations referenced in issue #5. It refuses missing or duplicate
results, unexpected declarations, and any axiom outside the explicit standard
Lean allowlist. A successful run emits a commit-bound JSON report with the pinned
and actual Lean versions and the named dependencies. The dedicated CI job retains
this report only after the build, conformance and named audit succeed.

Scope: the original 120-byte Clawd-format registry model, not the separate
114-byte Solana PQ Key Registry v1 program, the bitSOL VM, or executable SBF.
This is a model-level check under the documented assumptions, not an independent
security audit or an assurance claim about a deployed wallet. The parser self-tests
are synthetic and do not substitute for a real Lean run. Material AI assistance:
audit script, parser fixtures and CI instructions; human review and CI are required.

## Limitations

- The Lean model is hand-written; proofs concern the model, not deployed bytes.
- Vectors fix formats; they do not measure compute or transaction acceptance.
- Everything here is experimental and unaudited.
- Record the toolchain, dependency revisions, inputs and raw output when you
  report a measurement; label estimates as estimates.

## Check the original source pins

```sh
git submodule update --init --recursive
python3 scripts/check_upstream_pins.py
```

The original upstream sources live under `upstream/`, separately from the original
PQai implementations in `integrations/`. The lock file also includes PQSB. This
check compares source URLs, Git links, checked-out revisions and foundation ancestry;
it does not establish runtime interoperability or audit the upstream code.

## Reproduced during the contributor-onboarding update (2026-12-08)

- Current Python suite: 27 tests passed; bitSOL VM vectors match the interpreter.
- Python checker: all 4 registry cases and 4 signature entries passed.
- Root Rust host libraries: 10 tests passed with all features enabled.
- Registry/signature vector suites: 5 tests passed, including malformed inputs
  and hedged-signature verification.
- Rust/Lean comparison: 1 test passed with `CLAWD_REQUIRE_LEAN=1`.
- Existing local Molt/bunker-mode integration tests and the original upstream
  bunkr Node protocol/vector checks passed. All recorded source pins matched.

The local Rust runs used 1.100.1, with the committed Cargo.lock; the repository's
existing default is 1.97.1. Lean used the model's pinned 4.36.0 toolchain. The
conformance harness now probes `lake` from `formal/`, so an elan installation with
no global default can use that pinned toolchain. CI requires the Rust/Lean check
with skipping disabled. (That note predates the proofs: the six inherited goals are now proved and covered
by the named axiom audit above.)
No SBF build, LiteSVM program run, live RPC/transaction or deployment was part of
this update. The host test results do not establish on-chain PQ verification.

`cargo test -p bitsol-vm` checks that the Rust bitSOL VM reproduces every commitment,
evaluation case and rejection in `vectors/bitsol-vm-v1.json` (the file the Python
interpreter generates), and that truncating a policy at any length is an error, not
a panic. It does **not** measure compute units, run on a chain, or verify signatures.
