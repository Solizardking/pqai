# LiteSVM differential harness: `Model.step` vs the real runtime

Issue: Solizardking/Crust #296 (slot `crust-296-1`).
Question: do the registry model's System Program assumptions
(`create_account`, `transfer`, `allocate`, `assign`) hold against the
real runtime, including pre-funded PDA, insufficient funds,
already-allocated account, and Remove followed by Register in one
transaction? Where does the runtime diverge from `Model.step`
(`formal/PqRegistry/Model.lean`) on the shared vectors
(`vectors/pq-key-registry-v1.json`)?

Short answer: every lamport/record outcome the model claims to predict
matches the runtime exactly (46 matched scenarios), including all four
named failure-mode families. Nine divergence classes (D1–D9) sit
outside the model's stated abstractions; each is pinned by a test that
fails if the runtime ever starts agreeing with the model. Two are
worth maintainer attention beyond documentation: the shared vectors'
concrete deposit no longer reproduces under current rent (D8), and a
Register that leaves the authority with rent dust fails at the
transaction level even though the program succeeds (D9).

## Pins

| Item | Value |
|---|---|
| Repo commit | `f22365ffcc93a55e98833fac0031b3d5feb89f4a` |
| Program | `clawd-pq-key-registry-program` built from source in this repo |
| Program ELF | `target/deploy/clawd_pq_key_registry_program.so`, sha256 `8af71c91117a1d154f8759788cb076db41e96cf5b52dd1679df59ee833e06c3d` (75,640 bytes) |
| Runtime actually exercised | **LiteSVM 0.18.3** (real Agave system program `solana-system-program 4.3.2`, BPF loader, rent/clock sysvars) — not a mock, not `solana-program-test` |
| SBF build | `cargo-build-sbf 4.5.0`, platform-tools v1.57, Solana CLI 4.4.1 |
| Host toolchain | cargo/rustc 1.97.1 (repo `rust-toolchain.toml`) |
| Cluster rent in LiteSVM | `minimum_balance(120) = 1,259,840` lamports (248 × 5,080; SIMD-0437 `set_lamports_per_byte_to_5080` active in LiteSVM defaults), `minimum_balance(0) = 650,240` |
| Keys | synthetic keypairs only; no mainnet writes |

## Reproduce (one command block)

```bash
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
cargo-build-sbf --manifest-path registry/clawd-pq-key-registry-program/Cargo.toml
cargo test -p clawd-pq-key-registry-program --test model_differential --test litesvm -- --nocapture
```

Expected: `model_differential` 16 passed, existing `litesvm` 3 passed,
with 46 `MATCH` lines and 26 `DIVERGE` lines printed. Verified twice
in a row (see Raw outputs). The only dependency added is
`serde_json` as a dev-dependency of the program crate (already a
workspace dependency), to parse the shared vectors.

## What was built

`tests/model_differential.rs` (new, 1,934 lines):

* A line-by-line Rust transliteration of `Model.step`,
  `stepRegister`/`stepReplace`/`stepRemove`/`load`
  (`formal/PqRegistry/Model.lean`), `Instruction.unpack`
  (`Instruction.lean`) and `Scheme.validateSchemes` (`Scheme.lean`),
  preserving check order. Lamports are `u128` (Lean `Nat`): no u64
  overflow, no fees, CPI failure impossible — exactly the model's
  abstractions.
* A LiteSVM driver that runs the same scenario against the built SBF
  program and compares **exact** outcomes: success vs named error,
  full record fields (authority, commitment, schemes, deposit,
  registered/updated slot), and exact authority + PDA lamports.
* Fee isolation: a third-party payer pays transaction fees in every
  scenario except the explicit fee scenarios, so lamport deltas are
  comparable to the fee-free model to the lamport.
* Divergence scenarios assert the specific runtime outcome **and**
  that it differs from the model prediction, so the divergence table
  cannot silently go stale.
* Negative controls: the comparator is shown to reject wrong
  lamports, wrong error names, Ok-vs-Err swaps, and a tampered vector
  commitment; direct system-program calls pin the CPI callee's own
  failure modes.

Shared vectors: the vector authority has no known secret key, so the
exact `register_data_hex` / `replace_data_hex` / `remove_data_hex`
bytes from all 4 cases are sent signed by a synthetic authority
(instruction data does not embed the authority), at the vectors'
registered/updated slots (1000/2000), and the resulting record is
compared field-by-field. All 8 `invalid_instruction_data_hex` vectors
are sent raw and compared against model `unpack`.

## Coverage: matched scenarios (model predicts runtime exactly)

| Family | Scenarios |
|---|---|
| Shared vectors | 4 cases × Register/Replace/Remove (12), 8 invalid-data vectors |
| Pre-funded PDA (`transfer`+`allocate`+`assign` path) | 1 lamport, deposit−1, exactly deposit, deposit+69, 5 SOL — authority pays only the shortfall; stored `deposit_lamports` is always cluster `rentMin(120)`, PDA ends at max(balance, deposit) |
| `create_account` path | empty PDA in every Register above |
| Insufficient funds | empty PDA one lamport short / exactly enough; pre-funded one short of top-up / exact top-up; pre-funded ≥ deposit with a **zero-lamport authority** (succeeds, third-party payer) |
| Same transaction | Remove→Register and Register→Remove→Register in one tx match model step composition, slots included |
| Remove | full-balance refund including +69 lamports sent after Register |
| Forged record naming another authority | Replace/Remove `AuthorityMismatch`, Register `AlreadyRegistered` — model and runtime agree |
| Flags/accounts | unsigned authority, wrong PDA, wrong system program (`IncorrectProgramId`), authority-readonly Replace, extra trailing accounts ignored, already-registered + wrong-system precedence |

Direct system-program checks (hand-encoded system instructions, real
system program): `create_account` on a fresh account succeeds, on a
pre-funded account fails `Custom(0)` (this is why Register branches on
`have == 0`); second `allocate` fails `Custom(0)`; over-balance
`transfer` fails `Custom(1)`, exact-balance succeeds. One surprise:
`assign` on an account **with** 120 bytes of data **succeeds** in this
runtime (owner changes, data kept), contrary to the older documented
assumption that assign requires empty data. The registry's
allocate-then-assign order does not rely on either behaviour.

## Divergences (every one found, with reproduction)

| ID | Model prediction | Runtime (LiteSVM) | Reproduction |
|---|---|---|---|
| D1 | `records = none` ⇒ Register proceeds (model assumes PDA data empty + system-owned whenever no record exists) | Register ⇒ `AlreadyRegistered` for system-owned PDA with 1 or 120 data bytes, foreign-owned PDA (empty or with data), program-owned garbage; Replace/Remove on program-owned garbage ⇒ `Custom(7) InvalidAccountData`, model `NotRegistered` | `already_allocated_and_foreign_owned_pda_diverge` |
| D2 | Composing two `step`s keeps step 1's effect when step 2 errors | Transaction atomicity rolls back everything (Register+Register, Remove+Remove in one tx leave pre-tx state) | `same_transaction_atomicity_diverges_from_naive_composition` |
| D3 | `Call.systemProgram : Bool` cannot express an absent account | Missing system/record account ⇒ `NotEnoughAccountKeys` | `writable_flags_and_account_list` |
| D4 | First error is signer/load check (`step` takes a decoded `Ix`) | `unpack` runs first: invalid scheme + unsigned ⇒ `UnknownScheme`, invalid-scheme Replace unregistered ⇒ `UnknownScheme` (already documented as not modelled in `docs/FORMAL-VERIFICATION.md`) | `error_precedence_unpack_first_diverges` |
| D5 | No transaction fee: authority with exactly `deposit` registers | Authority-as-payer with `deposit` or `deposit+4999` ⇒ `InsufficientDeposit` (5000-lamport fee taken first); with `deposit+5000` succeeds leaving authority at 0, model says 5000 | `fee_abstraction_diverges_when_authority_pays` |
| D6 | One `Err.invalidAccountData` | Two encodings: bare `InstructionError::InvalidAccountData` (record/authority not writable) vs `Custom(7)` (record unpack failure in `load`) | `writable_flags_and_account_list`, D1 garbage cases |
| D7 | `Nat` lamports: Remove refund always succeeds | Forged near-`u64::MAX` authority ⇒ `ArithmeticOverflow` (`checked_add` in processor) | `remove_full_balance_and_overflow` |
| D8 | Vectors store `deposit_lamports = 1,726,080` (`Rent::default()` = 248 × 6,960 at generation time) | Program reads the cluster Rent sysvar; LiteSVM/Agave 4.x with SIMD-0437 rent reduction stores **1,259,840** (248 × 5,080). Model matches once `Env.rentMin` is the cluster value; the vectors' concrete number does not reproduce | `vectors_register_replace_remove_match_model` (prints D8 per case) |
| D9 | Register only needs authority ≥ top-up | Authority left with dust (non-zero, below 0-byte rent-exempt 650,240) ⇒ whole tx fails `InsufficientFundsForRent`, no record created, even though the program itself succeeded. Ending at exactly 0 or ≥ 650,240 succeeds and matches | `rent_dust_authority_diverges` |

### Reachability notes

* **D1 states are forged-only** (`set_account`). The record PDA is
  derived under this program's id, so only this program can sign for
  it via `invoke_signed`; its only CPIs create/allocate/assign to
  itself, and Remove resizes to 0 and assigns back to system. No
  external keypair can be the PDA (off-curve), and no other program
  can sign for it. So system-owned-with-data / foreign-owned /
  program-owned-garbage PDAs are unreachable through this program as
  written — the divergence is between the model's state abstraction
  and the processor's guard (`owner != system || !data_is_empty`),
  not an exploitable path. The processor guard is strictly more
  defensive than the model.
* **D7** needs balances near `u64::MAX`; total real supply makes it
  unreachable with real lamports. It is a model boundary, already
  noted in `Model.lean` ("u64 overflow checks are not modelled").
* **D9 is reachable by an ordinary user** whose wallet holds
  `deposit + dust` (or top-up + dust) and who pays their own fee or
  not: registration fails with a rent error that neither the model
  nor the program's own error set mentions. Clients should ensure
  the authority ends at 0 or ≥ rent-exempt minimum after Register.
* **D8** affects anyone replaying the vectors against a current
  cluster or LiteSVM and expecting `deposit_lamports = 1,726,080`,
  and any client hard-coding that deposit instead of reading the
  Rent sysvar. The program itself is correct (reads the sysvar);
  the vector fixture and its `deposit_note` are stale under
  SIMD-0437 rent.

### Suggested model/doc amendments (not applied here)

1. State the D1 precondition as a theorem hypothesis
   (`records a = none → PDA system-owned ∧ data empty`) or extend
   `State` with owner/data-length so `AlreadyRegistered` /
   `InvalidAccountData` are predicted, not assumed away.
2. Note D2/D5/D9 next to the existing "CPI failure modes / compute
   units not modelled" list in `docs/FORMAL-VERIFICATION.md`:
   transaction atomicity, fees, and the rent-dust post-condition are
   transaction-level effects outside `step`.
3. Split `Err.invalidAccountData` into the two runtime encodings
   (D6), or document that the model identifies them.
4. Regenerate or annotate the vectors' deposit for SIMD-0437 rent
   (D8), e.g. record `lamports_per_byte` alongside `deposit_lamports`.

## Out of scope / not exercised

* Deployed devnet/mainnet bytes (only the SBF built from this commit).
* PDA derivation itself (taken from `find_record_address`; the model
  abstracts it as `Env.derive`).
* Compute-unit limits, account-size/realloc limits beyond 120 bytes,
  rent sysvar *changes* mid-lifecycle (deposit stored at Register vs
  a later rent change), clock going backwards.
* CPI depth / other programs calling the registry via CPI.
* Lean proof checking (`lake build`) — the model was transliterated,
  not re-proved; transliteration fidelity is by construction and
  check-order comments, not machine-checked against Lean.

## Raw outputs (trimmed; full logs reproduced by the command above)

Run 1 (`model_differential` only, after fixes):

```text
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.44s
MATCH=46 DIVERGE=26
system/create_account fresh: Ok(())
system/create_account prefunded: Some(InstructionError(0, Custom(0)))
system/allocate fresh: Ok(())
system/allocate already-allocated: Some(InstructionError(0, Custom(0)))
system/assign with-data: Ok(())
system/transfer insufficient: Some(InstructionError(0, Custom(1)))
system/transfer exact: Ok(())
rent: deposit_120=1259840 rent_exempt_0_bytes=650240
```

Run 2 (both test files, the reproduce block above):

```text
Running tests/litesvm.rs
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.72s
Running tests/model_differential.rs
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.73s
MATCH=46 DIVERGE=26
DIVERGE  vector/one-slh-dsa-key/deposit [D8]: vector=1726080 litesvm_rent_min_120=1259840
DIVERGE  rent-dust/empty-pda-dust-100 [D9]: model=Ok(...) runtime=Err("InsufficientFundsForRent { account_index: 1 }")
DIVERGE  allocated/system-owned-120-zero-bytes/register [D1]: model=Ok(...) runtime=Err("AlreadyRegistered")
DIVERGE  fee/authority-payer/exact-deposit [D5]: model=Ok(...) runtime=Err("InsufficientDeposit")
DIVERGE  precedence/invalid-scheme+unsigned [D4]: model=Err("MissingAuthoritySignature") runtime=Err("UnknownScheme")
DIVERGE  remove/refund-overflow [D7]: model=Ok(...) runtime=Err("InstructionError(0, ArithmeticOverflow)")
```

Baseline before this change: existing `litesvm` suite 3 passed.
No program or interface source was modified; the diff is the new
test file, this report, and one `serde_json` dev-dependency line
(+ its `Cargo.lock` entry).
