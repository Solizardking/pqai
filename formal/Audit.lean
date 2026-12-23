import PqRegistry

/-!
Audit the six inherited registry-model goals from contribution track #5.
This file is run by the pinned Lean toolchain; the results are checked against
an explicit axiom allowlist. It is not a proof of the v1 program or SBF bytes.
-/

#print axioms PqRegistry.readLe_leBytes
#print axioms PqRegistry.decode_encode
#print axioms PqRegistry.encode_decode
#print axioms PqRegistry.decode_wf
#print axioms PqRegistry.unpack_pack
#print axioms PqRegistry.step_preserves_deposit_backed
