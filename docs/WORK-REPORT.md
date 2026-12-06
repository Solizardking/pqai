# PQ key registry — work report (2026-12-05)

**Repo:** Solizardking/clawd-chain-sdk, cloned at `~/workspace/clawd-chain-sdk-work`
**Base HEAD:** `1be496970fb811cbcc71786ed1cbeadc2c901fa9` (main)
**Branch:** `pq-registry-solana-integration` (local only — **not pushed, nothing deployed**)
**Approval basis:** dev's plain-words approval in the main chat, 2026-12-05 ~02:37 EST,
to edit/build this cloned tree despite the earlier execution-risk flag.

## What the program is (verified against code)

A commitment-only PQ key registry: it stores a SHA-256 Merkle commitment to an
authority's PQ public keys, never sees the keys, and verifies no PQ signature
on chain. Authorization is the classical Ed25519 transaction signature.
Crates: `clawd-pq-key-registry-interface` (wire formats, reference model) +
`clawd-pq-key-registry-program` (SBF program). PDA `["pq-key-registry",
authority]`, fixed 120-byte `RegistryRecord`, instructions Register (0) /
Replace (1) / Remove (2). Program id `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`,
claimed in-repo (docs/POST-QUANTUM-PLAN.md §5a) as deployed 2026-12-04 on
**Clawd Chain only**. No Solana deployment exists anywhere in the code/docs.

## Findings addressed

1. **Medium — stale/contradictory docs (FIXED).** Root `README.md` claimed
   "nothing on the live chain … runs a PQ key registry yet" and its example
   said "once one exists"; `clawd-pq-signatures/src/lib.rs` claimed "no PQ
   key registry program". Both contradicted the program README and
   POST-QUANTUM-PLAN §5a. All three spots now state: registry is live on
   Clawd Chain (commitments only, no PQ verification), and there is **no
   Solana deployment**.
2. **Medium — reference-model divergence (FIXED).** The interface crate's
   reference `processor::apply` modelled Remove as refunding exactly
   `deposit_lamports` and Register as always charging the full deposit.
   The on-chain program (and SPEC P6/P8, and the Lean model in `formal/`)
   do the opposite-intended thing: Register accepts a pre-funded PDA and
   charges only the shortfall; Remove is a full-balance close refunding
   the record's entire balance (which can exceed the deposit). The model
   now matches the program — see changes below. Tests previously passed
   only because their cases had balance == deposit.
3. **Low — extra accounts silently ignored (DOCUMENTED, behaviour kept).**
   The program destructures the accounts it needs and ignores the rest
   (`rest @ ..`). Noted in the reference model's module docs and in the
   integration doc; no behaviour change.
4. **High — upgrade authority is a hot test wallet (OPEN, dev decision).**
   Per §5a the Clawd Chain deployment's upgrade authority is a bot hot
   wallet; its holder can replace the program. Not fixed here — needs the
   dev's call (hardware key / multisig / make immutable).
5. **By design (documented, not a bug):** no on-chain PQ verification and
   no check that a commitment is a real Merkle root over valid keys; a
   forged-Ed25519 attacker can Replace a record. The registry only gains
   its security property once an off-chain verifier / precompile / Anza
   Phase-1 freeze uses pre-Q-day commitments.

## Changes made

| file | change |
|---|---|
| `clawd-pq-key-registry-interface/src/processor.rs` | Reference model aligned to the program: `Context` gains `record_lamports` (current record-account balance; non-zero with `record: None` = pre-funded PDA). Register now requires/charges only `required_deposit.saturating_sub(record_lamports)` (SPEC P6); `Effect::Created.deposit` is documented as the lamports the authority actually moves. Remove refunds `record_lamports` — the full balance (SPEC P8). Module docs explain both behaviours and the extra-accounts note. New unit test `prefunded_register_and_full_balance_remove`; `lifecycle` test updated to set `record_lamports`. |
| `clawd-pq-key-registry-program/tests/litesvm.rs` | One line: `record_lamports: 0` in the existing `Context` construction (Register case). No test logic changed. |
| `README.md` | Status banner corrected (registry live on Clawd Chain, commitments only, no Solana deployment); example comment corrected; Docs list links the new integration doc. |
| `clawd-pq-signatures/src/lib.rs` | Crate docs corrected: registry program exists on Clawd Chain (commitments only); the true statements kept — no PQ verification in the runtime, no feature gate. |
| `clawd-pq-key-registry-program/README.md` | Links the new integration doc. |
| `docs/PQ-KEY-REGISTRY-INTEGRATION.md` | **New.** Integration guide (below). |
| `clawd-pq-key-registry-interface/examples/client_flow.rs` | **New.** Runnable offline Rust client example (below). |
| `PQ-REGISTRY-WORK-REPORT.md` | This report (repo root of the work clone). |

## Solana integration artifacts

* **`docs/PQ-KEY-REGISTRY-INTEGRATION.md`** — deployment status stated
  honestly (Clawd Chain only; Solana = pending dev decision; retired
  placeholder id must not be used; hot-wallet upgrade-authority caveat),
  120-byte account layout with offsets, instruction table (tags, data,
  accounts, semantics incl. pre-funded Register and full-balance Remove),
  error-code pointer, scheme table, commitment construction, PDA
  derivation in Rust + TypeScript (Solana Kit / web3.js), a dependency-free
  TypeScript snippet for instruction-data encoding, the end-to-end
  wallet/dapp flow (derive → commit → register → read back → replace /
  remove), and the off-chain inclusion-verification flow for verifiers.
* **Rust client example** (`examples/client_flow.rs`) — the existing Rust
  builders (`instruction::{register,replace,remove}`) already covered
  instruction construction, so the gap filled is the *flow*: key set →
  `authority_commitment` → PDA → all three instructions → record
  pack/unpack round-trip → inclusion proof + `verify_inclusion`.
  A TypeScript *package* was **not** added: this repo has no TS package
  infrastructure for the Clawd crates (the `*-wasm-js` dirs are upstream
  wasm bindings with their own build), and an untestable TS module would
  be worse than the byte-exact layouts + snippets in the integration doc,
  which TS implementers can use with the shared vectors in
  `vectors/pq-key-registry-v1.json`.

## Verification — exact commands and results

Environment: rustup auto-installed the pinned toolchain (Rust/cargo
1.97.1). `cargo` is at `~/.cargo/bin` (not on PATH). Network to crates.io
was very slow: the first `cargo test` attempt failed downloading
`derive_arbitrary` ("transfer too slow"); a subsequent `cargo fetch`
completed (~12 min) and all runs below are after it.

| command | result |
|---|---|
| `cargo test -p clawd-pq-key-registry-interface` | **PASS** — 9 unit tests (incl. new `processor::tests::prefunded_register_and_full_balance_remove` and updated `lifecycle`), 1 lean-conformance test, 2 vector tests, 0 doc-tests; 0 failed |
| `cargo test -p clawd-pq-key-registry-program --lib` | **PASS (compile)** — 0 unit tests exist in the program lib; its real tests are the LiteSVM integration tests (below) |
| `cargo check -p clawd-pq-key-registry-program --all-targets` | **PASS** — includes `tests/litesvm.rs` compiling against the new `Context` field |
| `cargo check -p clawd-pq-signatures` | **PASS** |
| `cargo run -p clawd-pq-key-registry-interface --example client_flow` | **PASS** — PDA derived as `DEwo3fVboBeJe3g9vAmp84HEn7xguh7vT2WjiSq4kLsJ` (matches the committed vectors for authority `[0x11; 32]`), record round-trip and inclusion-proof assertions held |

**Not run, honestly:**
* LiteSVM integration tests (`cargo test -p clawd-pq-key-registry-program`
  in full): they need the built SBF binary; `cargo-build-sbf` is **not
  installed** on this box and the fresh clone has no `target/deploy/*.so`.
  So `cargo build-sbf` was not run either.
* `cargo fmt --check`: the `rustfmt` component is not installed for
  toolchain 1.97.1. New/edited code follows the files' existing style by
  hand.
* Workspace-wide `cargo test` / `cargo check`: out of scope for this
  change; only the three touched crates were built.

## Open dev decisions

1. **Solana deployment** — deploy the program to a Solana cluster
   (devnet first?) or not; if yes, a new program id / keypair decision
   and whether `PROGRAM_ID` in the interface crate changes or becomes
   per-cluster. Until then all Solana-side material is
   integration-ready documentation + builders, with no live program.
2. **Upgrade-authority hardening** on Clawd Chain — move
   `4Q7P4iFSFFWcryjhN94Dua7HYsumxrav1Ewv5kmTxgr6`'s authority to a
   hardware key / multisig, or set the program immutable (§5a).
3. **Push** — this branch is local only; pushing / opening a PR is a
   separate go-ahead.
