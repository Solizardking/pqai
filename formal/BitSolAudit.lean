import BitSolLint

/-!
Axiom audit for the bitSOL VM v1 lint / canonical-encoding model
(issue #297).  Every theorem in `BitSolLint.lean` is listed; the only
allowed axioms are `propext`, `Quot.sound` and `Classical.choice`
(in practice most depend on none).  Run with the pinned toolchain:

```sh
lake build BitSolLint
lake env lean BitSolAudit.lean
```
-/

#print axioms BitSol.expr_ind
#print axioms BitSol.wf_sig
#print axioms BitSol.wf_all
#print axioms BitSol.wf_any
#print axioms BitSol.wf_threshold
#print axioms BitSol.wf_before
#print axioms BitSol.wf_after
#print axioms BitSol.wf_chain
#print axioms BitSol.depth_pos
#print axioms BitSol.foldr_max_le
#print axioms BitSol.le_foldr_max
#print axioms BitSol.depth_child_lt
#print axioms BitSol.length_encodeLE
#print axioms BitSol.mem_encodeLE_lt
#print axioms BitSol.mod256_add
#print axioms BitSol.decodeLE_encodeLE
#print axioms BitSol.encodeLE_decodeLE
#print axioms BitSol.decodeLE_lt
#print axioms BitSol.parseExpr_sig
#print axioms BitSol.parseExpr_all
#print axioms BitSol.parseExpr_any
#print axioms BitSol.parseExpr_threshold
#print axioms BitSol.parseExpr_before8
#print axioms BitSol.parseExpr_after8
#print axioms BitSol.parseExpr_chain
#print axioms BitSol.parseExpr_bad_op
#print axioms BitSol.parseChildren_encode
#print axioms BitSol.parseExpr_before
#print axioms BitSol.parseExpr_after
#print axioms BitSol.parseExpr_encode
#print axioms BitSol.parseChildren_sound_of
#print axioms BitSol.parseExpr_sound
#print axioms BitSol.decode_encode
#print axioms BitSol.encode_decode
#print axioms BitSol.decode_injective
#print axioms BitSol.encode_injective
#print axioms BitSol.evalPolicy_encode
#print axioms BitSol.mem_insertSorted
#print axioms BitSol.pairwise_insertSorted
#print axioms BitSol.mem_sortDedup
#print axioms BitSol.pairwise_sortDedup
#print axioms BitSol.mem_cuts
#print axioms BitSol.zero_mem_cuts
#print axioms BitSol.cuts_sorted
#print axioms BitSol.mem_intervalsOf_lo_mem
#print axioms BitSol.mem_intervalsOf_successor
#print axioms BitSol.intervalsOf_cover
#print axioms BitSol.mem_intervalsOf_spanOK
#print axioms BitSol.pairwise_intervalsOf_lo
#print axioms BitSol.inSpan_merge
#print axioms BitSol.mergeGo_mem
#print axioms BitSol.mergeSpans_mem
#print axioms BitSol.all_congr_of_forall
#print axioms BitSol.any_congr_of_forall
#print axioms BitSol.filter_length_congr_of_forall
#print axioms BitSol.filter_length_le_of_imp
#print axioms BitSol.heights_child_mem
#print axioms BitSol.schemes_child_mem
#print axioms BitSol.eval_height_congr
#print axioms BitSol.eval_mono
#print axioms BitSol.eval_mono_witness
#print axioms BitSol.noPqNamed_iff
#print axioms BitSol.exists_span_filter_intervals
#print axioms BitSol.lint_classical_iff
#print axioms BitSol.lint_classical_iff_exists_classical
#print axioms BitSol.lint_pq_unreachable_iff
#print axioms BitSol.lintClassical_encode
