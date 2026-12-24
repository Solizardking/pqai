# bitSOL VM v1 formal model — report (issue #297)

Lean proof that (1) the lint reports the classical-only escape hatch
open at height `h` iff classical keys alone satisfy the policy at `h`,
and (2) `decode` is injective on canonical encodings, for the v1
bytecode in `src/bitsol_vm.py`.

## Pins

| Item | Pin |
|---|---|
| Repository commit modelled | `f22365ffcc93a55e98833fac0031b3d5feb89f4a` |
| Lean toolchain | `leanprover/lean4:v4.36.0` (`formal/lean-toolchain`; `Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)`) |
| Lean dependencies | core only, no Mathlib (`formal/lakefile.toml` has no dependencies) |
| `src/bitsol_vm.py` sha256 | `b6fc8edb43a83786b3ce0917ed3a8fa5f77eae42a19b57e6290bcae92b595ecd` |
| `bitsol-vm/src/lib.rs` sha256 | `2d630305c682cdd7fd052e01f40651a7d03448519f1e21ae2d9e9d0b81b0e9a9` |
| `vectors/bitsol-vm-v1.json` sha256 | `8131f6aca8f1bea56206d646cd01c36420913e033f91aa489be397e4031f490c` |
| Python (recorded run) | 3.12.3 |
| Rust (recorded run) | rustc 1.97.1, cargo 1.97.1 |

## Files

* `formal/BitSolLint.lean` — the model and proofs (67 theorems, no
  `sorry` / `admit` / `native_decide` / new axioms).
* `formal/BitSolAudit.lean` — `#print axioms` for every theorem.
* `formal/check_bitsol_conformance.py` — conformance check (below).
* `formal/lakefile.toml` — adds the `BitSolLint` library target.
* `formal/README.md`, `formal/REPORT.md` — docs (this file).

## Reproduce (one command block)

```sh
cd formal
lake build
lake env lean BitSolAudit.lean
python3 check_bitsol_conformance.py
cd ..
python3 -m unittest discover -s tests
cargo test -p bitsol-vm
```

(`lake`/`lean` from the pinned toolchain in `formal/lean-toolchain`,
e.g. `~/.elan/bin` on PATH.  The conformance script also accepts
`--with-rust` to run the cargo test itself.)

## What is modelled, exactly

* AST: `sig` / `all` / `any` / `threshold` / `before` / `after` /
  `chain`, mirroring the Python dataclasses.  `eval` mirrors Python
  `evaluate` / Rust `evaluate`, including threshold counting satisfied
  children, `before h` iff `height < h`, `after h` iff `height >= h`,
  and a scheme being classical iff bit 15 is set (Python
  `scheme & 0x8000`, Rust `u16` ids).
* Bytecode: `"BSVM" | 1 | expr`, opcodes `0x01 SIG u16le`,
  `0x02 ALL n e*`, `0x03 ANY n e*`, `0x04 THRESHOLD k n e*`,
  `0x05 BEFORE u64le`, `0x06 AFTER u64le`, `0x07 CHAIN u8`; child
  counts `1..16`, `1 <= k <= n`, depth `<= 16`, nodes `<= 64`, no
  trailing bytes, unknown opcodes rejected.  `encodePolicy` /
  `decode` / `evalPolicy` mirror Python `encode` / `decode` and Rust
  `validate` / `evaluate`.  Bytes are `List Nat`; the parser rejects
  any consumed byte `>= 256` and a successful parse consumes every
  byte, so the accepted inputs are exactly the byte strings Python
  and Rust accept.
* Lint: cut points `0` plus every `before`/`after` height, sorted and
  deduplicated; intervals `[lo, hi)` between consecutive cuts
  (`hi = none` is unbounded); adjacent intervals merged, as Python
  `_intervals` / `_merge`.  `lintClassical` is Python
  `classical_only`, `lintPqUnreachable` is `pq_unreachable`,
  `noPqNamed` is `no_pq_named`, for any chain id.

Implementation differences that do not change the accepted set or any
output: the depth limit is the parser fuel (16) and the node limit is
checked after parsing, whereas Python/Rust count during the walk;
errors are `Option.none`, not Python's `PolicyError` messages or
Rust's `Error` variants, so error *kinds* and their precedence are
not modelled.  Scheme/height collections are lists with duplicates
where Python uses sets; membership (the only thing evaluation and
lint depend on) is identical.

## Main theorems

Lint theorems hold for **every** AST (no well-formedness hypothesis),
matching Python `lint`, which also accepts any AST:

```lean
theorem lint_classical_iff (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintClassical e chain, InSpan h iv)
      ↔ eval e (classicalWitness e) ⟨chain, h⟩ = true

theorem lint_classical_iff_exists_classical (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintClassical e chain, InSpan h iv)
      ↔ ∃ witness : List Nat,
          (∀ s ∈ witness, isClassical s = true)
            ∧ eval e witness ⟨chain, h⟩ = true

theorem lint_pq_unreachable_iff (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintPqUnreachable e chain, InSpan h iv)
      ↔ eval e (pqWitness e) ⟨chain, h⟩ = false
```

where `InSpan h iv` is `iv.1 <= h ∧ ∀ hi, iv.2 = some hi → h < hi`,
`classicalWitness e` is every classical scheme the policy names, and
`pqWitness e` every non-classical one.  The proof goes through
monotonicity of evaluation in the witness (`eval_mono`; there is no
`NOT`) and constancy of evaluation between cut points
(`eval_height_congr`).

Canonical-encoding theorems, where `PolicyWF e` is structural
well-formedness (scheme `< 2^16`, height `< 2^64`, chain `< 256`,
child counts `1..16`, `1 <= k <= n`) plus depth `<= 16` and
nodes `<= 64` — exactly what Python `encode` accepts:

```lean
theorem decode_injective {b1 b2 : List Nat} {e : Expr}
    (h1 : decode b1 = some e) (h2 : decode b2 = some e) :
    b1 = b2

theorem encode_decode {bs : List Nat} {e : Expr}
    (h : decode bs = some e) :
    encodePolicy e = bs ∧ PolicyWF e

theorem decode_encode {e : Expr} (h : PolicyWF e) :
    decode (encodePolicy e) = some e

theorem encode_injective {e1 e2 : Expr}
    (h1 : PolicyWF e1) (h2 : PolicyWF e2)
    (h : encodePolicy e1 = encodePolicy e2) :
    e1 = e2
```

So every accepted byte string is the canonical encoding of the
policy it decodes to: there is no second encoding of any policy, and
the bytes fed into the commitment hash are unique per policy.

## Coverage and out of scope

Covered: full v1 bytecode decode/encode (not just the AST), evaluation
on ASTs and on bytes, lint intervals including merging, all v1 limits,
unknown scheme ids, `u64`-max heights, chain ids up to 255.

Out of scope, stated rather than faked:

* The SHA-256 commitment hash itself.  Only the canonical bytes fed
  into it are modelled and proved unique per policy; the hash is
  checked against the vectors by the Python and Rust test suites.
* Signature verification (the witness is caller-verified, exactly as
  in Python and Rust).
* The Python text form (`parse_text` / `to_text`) and CLI.
* Error kinds/messages (see above).

## Divergences found

* **Rust has no lint.**  `bitsol-vm/src/lib.rs` exposes only
  `validate`, `commitment` and `evaluate`.  Lint exists only in
  Python and in the `lint` fields of `vectors/bitsol-vm-v1.json`, so
  lint agreement is Lean = Python = vectors; Rust agreement covers
  validate/evaluate/commitment via `cargo test -p bitsol-vm`.
* **Existing tests do not check the vector lint fields.**  Python
  `test_vectors` checks encoding, commitment, eval cases and invalid
  encodings but not `lint`; the Rust vector test likewise ignores
  `lint`.  The conformance script checks Python lint against the
  vector lint fields directly — they agree on all 5 policies × 6
  chains.
* No other disagreement was found: Lean, Python and the vectors agree
  on every conformance check below, including all truncations of the
  vector policies, the invalid encodings, limit edge cases and seeded
  random policies.  Python/Rust/Lean acceptance sets for bytecode are
  the same; only error reporting differs (above).

## Recorded test output

```text
$ cd formal && lake build
Build completed successfully (36 jobs).

$ lake env lean BitSolAudit.lean
(67 lines, appendix below; only propext / Quot.sound / Classical.choice)

$ python3 check_bitsol_conformance.py
checks: 1198 Lean-vs-Python comparisons, 2640 Python lint brute-force membership checks
PASS: Lean model agrees with Python interpreter and vectors on all 1198 checks
NOTE: Rust bitsol-vm has no lint function; lint agreement is Python + vectors only. Rust validate/evaluate/commitment agreement is via cargo test -p bitsol-vm.

$ cd .. && python3 -m unittest discover -s tests
Ran 57 tests in 0.212s
OK (skipped=1)

$ cargo test -p bitsol-vm
running 4 tests
test depth_and_node_limits ... ok
test policies_commitments_and_cases ... ok
test invalid_encodings_are_rejected ... ok
test truncation_at_every_length_is_an_error_not_a_panic ... ok
test result: ok. 4 passed; 0 failed
```

The 1198 conformance comparisons are: every vector policy (decode +
re-encode, lint classical/PQ on all 6 chains, `no_pq_named`, every
eval case), every truncation of every vector policy, every invalid
vector encoding, the 3 Python demo policies, hand-built limit cases
(depth 16 accepted / 17 rejected, 64 nodes accepted / 65 rejected,
16 children accepted / 17 rejected, threshold `k=0` rejected,
`u64`-max height, chain 255, unknown scheme `0x7777`, a `>= 256`
"byte", empty and header-only inputs), and 40 seeded random policies
(lint on all 6 chains plus 6 sampled evals each).  The 2640
brute-force checks assert Python lint interval membership equals
classical-only evaluation at sampled heights for those random
policies.  The script exits non-zero on any mismatch and removes its
generated Lean file afterwards.

## Appendix: `#print axioms` output

```text
'BitSol.expr_ind' does not depend on any axioms
'BitSol.wf_sig' depends on axioms: [propext, Quot.sound]
'BitSol.wf_all' depends on axioms: [propext, Quot.sound]
'BitSol.wf_any' depends on axioms: [propext, Quot.sound]
'BitSol.wf_threshold' depends on axioms: [propext, Quot.sound]
'BitSol.wf_before' depends on axioms: [propext, Quot.sound]
'BitSol.wf_after' depends on axioms: [propext, Quot.sound]
'BitSol.wf_chain' depends on axioms: [propext, Quot.sound]
'BitSol.depth_pos' depends on axioms: [propext, Quot.sound]
'BitSol.foldr_max_le' depends on axioms: [propext, Quot.sound]
'BitSol.le_foldr_max' depends on axioms: [propext]
'BitSol.depth_child_lt' depends on axioms: [propext, Quot.sound]
'BitSol.length_encodeLE' depends on axioms: [propext]
'BitSol.mem_encodeLE_lt' depends on axioms: [propext]
'BitSol.mod256_add' depends on axioms: [propext, Quot.sound]
'BitSol.decodeLE_encodeLE' depends on axioms: [propext, Quot.sound]
'BitSol.encodeLE_decodeLE' depends on axioms: [propext, Quot.sound]
'BitSol.decodeLE_lt' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_sig' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_all' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_any' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_threshold' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_before8' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_after8' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_chain' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_bad_op' depends on axioms: [propext, Quot.sound]
'BitSol.parseChildren_encode' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_before' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_after' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_encode' depends on axioms: [propext, Quot.sound]
'BitSol.parseChildren_sound_of' depends on axioms: [propext, Quot.sound]
'BitSol.parseExpr_sound' depends on axioms: [propext, Quot.sound]
'BitSol.decode_encode' depends on axioms: [propext, Quot.sound]
'BitSol.encode_decode' depends on axioms: [propext, Quot.sound]
'BitSol.decode_injective' depends on axioms: [propext, Quot.sound]
'BitSol.encode_injective' depends on axioms: [propext, Quot.sound]
'BitSol.evalPolicy_encode' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.mem_insertSorted' depends on axioms: [propext]
'BitSol.pairwise_insertSorted' depends on axioms: [propext, Quot.sound]
'BitSol.mem_sortDedup' depends on axioms: [propext]
'BitSol.pairwise_sortDedup' depends on axioms: [propext, Quot.sound]
'BitSol.mem_cuts' depends on axioms: [propext, Quot.sound]
'BitSol.zero_mem_cuts' depends on axioms: [propext, Quot.sound]
'BitSol.cuts_sorted' depends on axioms: [propext, Quot.sound]
'BitSol.mem_intervalsOf_lo_mem' depends on axioms: [propext]
'BitSol.mem_intervalsOf_successor' depends on axioms: [propext, Quot.sound]
'BitSol.intervalsOf_cover' depends on axioms: [propext, Quot.sound]
'BitSol.mem_intervalsOf_spanOK' depends on axioms: [propext]
'BitSol.pairwise_intervalsOf_lo' depends on axioms: [propext]
'BitSol.inSpan_merge' depends on axioms: [propext, Quot.sound]
'BitSol.mergeGo_mem' depends on axioms: [propext, Quot.sound]
'BitSol.mergeSpans_mem' depends on axioms: [propext, Quot.sound]
'BitSol.all_congr_of_forall' depends on axioms: [propext]
'BitSol.any_congr_of_forall' depends on axioms: [propext]
'BitSol.filter_length_congr_of_forall' depends on axioms: [propext]
'BitSol.filter_length_le_of_imp' depends on axioms: [propext, Quot.sound]
'BitSol.heights_child_mem' depends on axioms: [propext, Quot.sound]
'BitSol.schemes_child_mem' depends on axioms: [propext, Quot.sound]
'BitSol.eval_height_congr' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.eval_mono' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.eval_mono_witness' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.noPqNamed_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.exists_span_filter_intervals' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.lint_classical_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.lint_classical_iff_exists_classical' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.lint_pq_unreachable_iff' depends on axioms: [propext, Classical.choice, Quot.sound]
'BitSol.lintClassical_encode' depends on axioms: [propext, Classical.choice, Quot.sound]
```
