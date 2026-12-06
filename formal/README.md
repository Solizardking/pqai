# formal/: Lean 4 model of the Clawd Chain PQ key registry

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
