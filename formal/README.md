# formal/: Lean 4 models of the Clawd Chain PQ key registry and bitSOL VM

```sh
lake build                                         # library + conformance exe
lake exe conformance ../vectors/pq-key-registry-v1.json
```

* `PqRegistry/Bytes.lean`: little-endian helpers, hex, executable SHA-256.
* `PqRegistry/Scheme.lean`: scheme ids, errors, `validateSchemes`.
* `PqRegistry/Record.lean`: the 120-byte record, `encode` / `decode`.
* `PqRegistry/Instruction.lean`: `Ix`, `pack` / `unpack`.
* `PqRegistry/Commitment.lean`: leaf, node, Merkle root, authority commitment.
* `PqRegistry/Model.lean`: state, calls, `step` (Register / Replace / Remove).
* `PqRegistry/Theorems.lean`: transition properties.
* `PqRegistry/Serialization.lean`: encoding properties.
* `Conformance.lean`: runs the JSON vectors through the model.

Toolchain `leanprover/lean4:v4.36.0`, core Lean only (no Mathlib). The
mapping to Rust and the theorem status table are in
[`../docs/FORMAL-VERIFICATION.md`](../docs/FORMAL-VERIFICATION.md).
The Aristotle status for this work is recorded in
[`../docs/FORMAL-VERIFICATION.md`](../docs/FORMAL-VERIFICATION.md) (§ Aristotle).

## bitSOL VM v1 (`BitSolLint.lean`, issue #297)

```sh
lake build BitSolLint
lake env lean BitSolAudit.lean        # #print axioms for every theorem
python3 check_bitsol_conformance.py   # Lean vs Python vs vectors
```

* `BitSolLint.lean`: policy AST, evaluation, canonical v1 bytecode
  encode/decode, and the classical-escape-hatch / PQ-liveness lint.
  Proves lint soundness+completeness (`lint_classical_iff`,
  `lint_classical_iff_exists_classical`, `lint_pq_unreachable_iff`)
  and decode injectivity on canonical encodings (`decode_injective`,
  `encode_decode`, `decode_encode`).  Core Lean only, no `sorry`.
* `BitSolAudit.lean`: `#print axioms` for all 67 theorems in
  `BitSolLint.lean` (only `propext` / `Quot.sound` / `Classical.choice`).
* `check_bitsol_conformance.py`: generated-Lean conformance check
  against `src/bitsol_vm.py` and `vectors/bitsol-vm-v1.json`.
* `REPORT.md`: pins, coverage, divergences, and recorded test output.
