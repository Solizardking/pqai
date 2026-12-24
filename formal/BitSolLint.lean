/-!
# bitSOL VM v1: lint soundness and canonical-encoding injectivity

Core Lean 4 only (toolchain `leanprover/lean4:v4.36.0`, no Mathlib).

This file models, exactly as specified in `src/bitsol_vm.py` (the Python
reference interpreter) and `bitsol-vm/src/lib.rs` (the Rust twin):

* the policy AST (`sig` / `all` / `any` / `threshold` / `before` / `after` /
  `chain`),
* evaluation against a witness of already-verified scheme ids and a
  `(chain, height)` context,
* the canonical v1 bytecode `"BSVM" | 1 | expr` with opcodes
  `0x01 SIG u16le | 0x02 ALL n e* | 0x03 ANY n e* | 0x04 THRESHOLD k n e* |
   0x05 BEFORE u64le | 0x06 AFTER u64le | 0x07 CHAIN u8`,
  child counts in `1..16`, `1 ≤ k ≤ n`, nesting depth `≤ 16`, node count
  `≤ 64`, no trailing bytes, unknown opcodes rejected,
* the static lint: merged height intervals `[lo, hi)` (`hi = none` means
  unbounded) on which classical keys alone can authorize
  (`lintClassical`), and on which post-quantum keys alone cannot
  (`lintPqUnreachable`), per chain.  A scheme id is classical iff bit 15
  is set, matching Python's `scheme & 0x8000` and the Rust `u16` ids.

Bytes are modelled as `List Nat`; the parser rejects any consumed byte
`≥ 256`, and a successful parse consumes every byte, so the accepted
inputs are exactly the byte strings Python's `decode` / Rust's `validate`
accept.  Two implementation differences do not change the accepted set:
the depth limit is the parser's fuel (16) and the node limit is a check
after parsing, whereas Python/Rust count during the walk; only the
*kind* of error differs, and this model returns `Option`, not an error.

Main theorems:

1. `lint_classical_iff` / `lint_classical_iff_exists_classical`:
   the lint reports the classical-only escape hatch open at height `h`
   on chain `c` iff classical keys alone satisfy the policy at `(c, h)`
   (in the strong form: iff some witness consisting only of classical
   scheme ids authorizes).  `lint_pq_unreachable_iff` is the analogue
   for the PQ liveness gap.
2. `decode_injective` / `encode_decode` / `decode_encode`:
   `decode` is injective on canonical encodings; every accepted byte
   string is the canonical encoding of the policy it decodes to, and
   every well-formed policy (within the v1 limits) round-trips.

Out of scope (stated, not faked): the SHA-256 commitment hash itself
(only the canonical bytes fed into it are modelled and proved unique),
signature verification (the witness is caller-verified, as in Python
and Rust), and the Python text form (`parse_text` / `to_text`).
Note: the Rust crate has no lint at all; lint exists only in Python
and in `vectors/bitsol-vm-v1.json`.  See `REPORT.md`.
-/

namespace BitSol

/-- Policy expression, mirroring the Python dataclasses / Rust opcodes. -/
inductive Expr where
  | sig (scheme : Nat)
  | all (children : List Expr)
  | any (children : List Expr)
  | threshold (k : Nat) (children : List Expr)
  | before (height : Nat)
  | after (height : Nat)
  | chain (chainId : Nat)
deriving Repr, Inhabited

/-- Evaluation context: a chain id and that chain's own clock. -/
structure Context where
  chain : Nat
  height : Nat
deriving Repr, Inhabited

/-- Classical iff bit 15 is set (Python `scheme & 0x8000`). -/
def isClassical (scheme : Nat) : Bool := Nat.testBit scheme 15

/-- Custom induction principle for the nested inductive `Expr`:
    the children hypothesis is `∀ c ∈ cs, P c`. -/
theorem expr_ind {P : Expr → Prop}
    (sig : ∀ s, P (.sig s))
    (all : ∀ cs, (∀ c ∈ cs, P c) → P (.all cs))
    (any : ∀ cs, (∀ c ∈ cs, P c) → P (.any cs))
    (threshold : ∀ k cs, (∀ c ∈ cs, P c) → P (.threshold k cs))
    (before : ∀ h, P (.before h))
    (after : ∀ h, P (.after h))
    (chain : ∀ c, P (.chain c)) :
    ∀ e, P e := by
  intro e
  induction e using Expr.rec (motive_2 := fun cs => ∀ c ∈ cs, P c) with
  | sig s => exact sig s
  | all cs ih => exact all cs ih
  | any cs ih => exact any cs ih
  | threshold k cs ih => exact threshold k cs ih
  | before h => exact before h
  | after h => exact after h
  | chain c => exact chain c
  | nil _ hc => cases hc
  | cons head tail ihHead ihTail c hc =>
      cases hc with
      | head => exact ihHead
      | tail _ h => exact ihTail c h

/-! ## Evaluation (Python `evaluate`, Rust `evaluate`) -/

/-- `eval e witness ctx`: true iff the policy authorizes given the set of
    already-verified scheme ids in `witness`.  Threshold counts satisfied
    children, exactly as Python/Rust do. -/
def eval : Expr → List Nat → Context → Bool
  | .sig s, witness, _ => decide (s ∈ witness)
  | .all cs, witness, ctx => cs.all (fun c => eval c witness ctx)
  | .any cs, witness, ctx => cs.any (fun c => eval c witness ctx)
  | .threshold k cs, witness, ctx =>
      decide (k ≤ (cs.filter (fun c => eval c witness ctx)).length)
  | .before h, _, ctx => decide (ctx.height < h)
  | .after h, _, ctx => decide (h ≤ ctx.height)
  | .chain c, _, ctx => decide (ctx.chain = c)
termination_by e _ _ => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-! ## Schemes and heights named by a policy -/

/-- Scheme ids named by `sig` nodes (with duplicates; Python uses a set,
    which has the same membership). -/
def schemes : Expr → List Nat
  | .sig s => [s]
  | .all cs => cs.flatMap schemes
  | .any cs => cs.flatMap schemes
  | .threshold _ cs => cs.flatMap schemes
  | .before _ => []
  | .after _ => []
  | .chain _ => []
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-- Heights named by `before` / `after` nodes (the lint cut points). -/
def heights : Expr → List Nat
  | .sig _ => []
  | .all cs => cs.flatMap heights
  | .any cs => cs.flatMap heights
  | .threshold _ cs => cs.flatMap heights
  | .before h => [h]
  | .after h => [h]
  | .chain _ => []
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-- Nesting depth: a leaf has depth 1 (Python `_limits` starts at 1). -/
def depth : Expr → Nat
  | .sig _ => 1
  | .all cs => 1 + (cs.map depth).foldr Nat.max 0
  | .any cs => 1 + (cs.map depth).foldr Nat.max 0
  | .threshold _ cs => 1 + (cs.map depth).foldr Nat.max 0
  | .before _ => 1
  | .after _ => 1
  | .chain _ => 1
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-- Node count (Python `_limits`, Rust `nodes`). -/
def nodes : Expr → Nat
  | .sig _ => 1
  | .all cs => 1 + (cs.map nodes).foldr (· + ·) 0
  | .any cs => 1 + (cs.map nodes).foldr (· + ·) 0
  | .threshold _ cs => 1 + (cs.map nodes).foldr (· + ·) 0
  | .before _ => 1
  | .after _ => 1
  | .chain _ => 1
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-- Structural well-formedness enforced by the encoding: scheme ids fit
    `u16`, heights fit `u64`, chain ids fit `u8`, child counts in
    `1..16`, threshold `1 ≤ k ≤ n`. -/
def WF : Expr → Prop
  | .sig s => s < 65536
  | .all cs => 1 ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c
  | .any cs => 1 ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c
  | .threshold k cs =>
      1 ≤ k ∧ k ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c
  | .before h => h < 18446744073709551616
  | .after h => h < 18446744073709551616
  | .chain c => c < 256
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega


theorem wf_sig (s : Nat) : WF (.sig s) ↔ s < 65536 := by simp [WF]
theorem wf_all (cs : List Expr) : WF (.all cs) ↔
    1 ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c := by simp [WF]
theorem wf_any (cs : List Expr) : WF (.any cs) ↔
    1 ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c := by simp [WF]
theorem wf_threshold (k : Nat) (cs : List Expr) : WF (.threshold k cs) ↔
    1 ≤ k ∧ k ≤ cs.length ∧ cs.length ≤ 16 ∧ ∀ c ∈ cs, WF c := by simp [WF]
theorem wf_before (h : Nat) : WF (.before h) ↔
    h < 18446744073709551616 := by simp [WF]
theorem wf_after (h : Nat) : WF (.after h) ↔
    h < 18446744073709551616 := by simp [WF]
theorem wf_chain (c : Nat) : WF (.chain c) ↔ c < 256 := by simp [WF]

/-- A policy Python's `encode` accepts and `decode` can return:
    structurally well-formed, depth `≤ 16`, nodes `≤ 64`. -/
def PolicyWF (e : Expr) : Prop := WF e ∧ depth e ≤ 16 ∧ nodes e ≤ 64

theorem depth_pos (e : Expr) : 0 < depth e := by
  cases e <;> simp only [depth] <;> omega

theorem foldr_max_le {l : List Nat} {m : Nat}
    (h : ∀ x ∈ l, x ≤ m) : l.foldr Nat.max 0 ≤ m := by
  induction l with
  | nil => simp only [List.foldr_nil]; omega
  | cons x xs ih =>
      simp only [List.foldr_cons]
      have hx := h x (by simp)
      have hxs := ih (fun y hy => h y (List.mem_cons_of_mem x hy))
      exact Nat.max_le.mpr ⟨hx, hxs⟩

theorem le_foldr_max {l : List Nat} {x : Nat} (hx : x ∈ l) :
    x ≤ l.foldr Nat.max 0 := by
  induction l with
  | nil => cases hx
  | cons y ys ih =>
      simp only [List.foldr_cons]
      cases hx with
      | head => exact Nat.le_max_left _ _
      | tail _ h =>
          exact Nat.le_trans (ih h) (Nat.le_max_right _ _)

/-- Depth of a child is strictly below the parent's depth. -/
theorem depth_child_lt {cs : List Expr} {c : Expr} (hc : c ∈ cs) :
    depth c < 1 + (cs.map depth).foldr Nat.max 0 := by
  have h : depth c ∈ cs.map depth := List.mem_map_of_mem hc
  have := le_foldr_max h
  omega

/-! ## Little-endian byte encoding -/

/-- `n`-byte little-endian encoding of `v mod 256^n`
    (Python `struct.pack("<H"/"<Q")`, Rust `to_le_bytes`). -/
def encodeLE : Nat → Nat → List Nat
  | 0, _ => []
  | n + 1, v => (v % 256) :: encodeLE n (v / 256)

/-- Little-endian decoding (Python `struct.unpack`, Rust `from_le_bytes`). -/
def decodeLE : List Nat → Nat
  | [] => 0
  | b :: bs => b + 256 * decodeLE bs

theorem length_encodeLE (n v : Nat) : (encodeLE n v).length = n := by
  induction n generalizing v with
  | zero => rfl
  | succ n ih => simp [encodeLE, ih]

theorem mem_encodeLE_lt {n v b : Nat} (hb : b ∈ encodeLE n v) : b < 256 := by
  induction n generalizing v with
  | zero => cases hb
  | succ n ih =>
      simp only [encodeLE, List.mem_cons] at hb
      cases hb with
      | inl h => rw [h]; exact Nat.mod_lt _ (by decide)
      | inr h => exact ih h

theorem mod256_add (v A : Nat) (hA : 0 < A) :
    v % 256 + 256 * ((v / 256) % A) = v % (256 * A) := by
  have e1 := Nat.mod_add_div v 256
  have e2 := Nat.mod_add_div (v / 256) A
  have hv : v = (v % 256 + 256 * ((v / 256) % A))
      + (256 * A) * ((v / 256) / A) := by
    have hmul : (256 * A) * ((v / 256) / A)
        = 256 * (A * ((v / 256) / A)) := Nat.mul_assoc 256 A _
    omega
  have hlt : v % 256 + 256 * ((v / 256) % A) < 256 * A := by
    have h1 : v % 256 < 256 := Nat.mod_lt _ (by decide)
    have h2 : (v / 256) % A < A := Nat.mod_lt _ hA
    omega
  have hmod : v % (256 * A) = v % 256 + 256 * ((v / 256) % A) := by
    calc v % (256 * A)
        = ((v % 256 + 256 * ((v / 256) % A))
            + (256 * A) * ((v / 256) / A)) % (256 * A) := by rw [← hv]
      _ = v % 256 + 256 * ((v / 256) % A) := by
          rw [Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hlt]
  exact hmod.symm

theorem decodeLE_encodeLE (n v : Nat) :
    decodeLE (encodeLE n v) = v % 256 ^ n := by
  induction n generalizing v with
  | zero => simp [encodeLE, decodeLE, Nat.mod_one]
  | succ n ih =>
      have h1 : 256 ^ (n + 1) = 256 * 256 ^ n := by
        rw [Nat.pow_succ, Nat.mul_comm]
      have h2 : (0 : Nat) < 256 ^ n := Nat.pow_pos (by decide)
      simp only [encodeLE, decodeLE, ih, h1]
      exact mod256_add v (256 ^ n) h2

theorem encodeLE_decodeLE (bs : List Nat)
    (h : ∀ b ∈ bs, b < 256) :
    encodeLE bs.length (decodeLE bs) = bs := by
  induction bs with
  | nil => rfl
  | cons b bs ih =>
      have hb : b < 256 := h b (by simp)
      have hbs : ∀ x ∈ bs, x < 256 :=
        fun x hx => h x (List.mem_cons_of_mem b hx)
      have hmod : (b + 256 * decodeLE bs) % 256 = b := by omega
      have hdiv : (b + 256 * decodeLE bs) / 256 = decodeLE bs := by omega
      simp only [List.length_cons, decodeLE, encodeLE, hmod, hdiv, ih hbs]

theorem decodeLE_lt (bs : List Nat) (h : ∀ b ∈ bs, b < 256) :
    decodeLE bs < 256 ^ bs.length := by
  induction bs with
  | nil => simp [decodeLE]
  | cons b bs ih =>
      have hb : b < 256 := h b (by simp)
      have hbs : ∀ x ∈ bs, x < 256 :=
        fun x hx => h x (List.mem_cons_of_mem b hx)
      have h1 : 256 ^ (bs.length + 1) = 256 * 256 ^ bs.length := by
        rw [Nat.pow_succ, Nat.mul_comm]
      simp only [List.length_cons, decodeLE, h1]
      have := ih hbs
      omega

/-! ## Canonical bytecode encoding (Python `_encode` / `encode`) -/

/-- Encoding of one expression (without the `"BSVM" | 1` header). -/
def encodeExpr : Expr → List Nat
  | .sig s => 1 :: encodeLE 2 s
  | .all cs => 2 :: cs.length :: cs.flatMap encodeExpr
  | .any cs => 3 :: cs.length :: cs.flatMap encodeExpr
  | .threshold k cs => 4 :: k :: cs.length :: cs.flatMap encodeExpr
  | .before h => 5 :: encodeLE 8 h
  | .after h => 6 :: encodeLE 8 h
  | .chain c => [7, c]
termination_by e => sizeOf e
decreasing_by
  all_goals
    have h1 := List.sizeOf_lt_of_mem (by assumption)
    simp only [Expr.all.sizeOf_spec, Expr.any.sizeOf_spec,
      Expr.threshold.sizeOf_spec] at *
    omega

/-- Full canonical policy bytes: magic `BSVM`, version 1, expression. -/
def encodePolicy (e : Expr) : List Nat :=
  [66, 83, 86, 77, 1] ++ encodeExpr e

/-! ## Bytecode parser (Python `decode`, Rust `validate`/`walk`)

`parseExpr fuel bs` parses one expression; `fuel` is the remaining
nesting-depth budget, so `parseExpr 16` enforces depth `≤ 16` exactly.
The node-count limit is checked in `decode` after parsing. -/

mutual
def parseExpr : Nat → List Nat → Option (Expr × List Nat)
  | 0, _ => none
  | _fuel + 1, [] => none
  | fuel + 1, op :: rest =>
      if op = 1 then
        match rest with
        | a :: b :: rest' =>
            if a < 256 ∧ b < 256 then some (.sig (a + 256 * b), rest')
            else none
        | _ => none
      else if op = 2 then
        match rest with
        | n :: rest' =>
            if 1 ≤ n ∧ n ≤ 16 then
              (parseChildren fuel n rest').map fun p => (.all p.1, p.2)
            else none
        | [] => none
      else if op = 3 then
        match rest with
        | n :: rest' =>
            if 1 ≤ n ∧ n ≤ 16 then
              (parseChildren fuel n rest').map fun p => (.any p.1, p.2)
            else none
        | [] => none
      else if op = 4 then
        match rest with
        | k :: n :: rest' =>
            if 1 ≤ k ∧ k ≤ n ∧ n ≤ 16 then
              (parseChildren fuel n rest').map fun p => (.threshold k p.1, p.2)
            else none
        | _ => none
      else if op = 5 then
        match rest with
        | a :: b :: c :: d :: e :: f :: g :: h :: rest' =>
            if a < 256 ∧ b < 256 ∧ c < 256 ∧ d < 256
                ∧ e < 256 ∧ f < 256 ∧ g < 256 ∧ h < 256 then
              some (.before (decodeLE [a, b, c, d, e, f, g, h]), rest')
            else none
        | _ => none
      else if op = 6 then
        match rest with
        | a :: b :: c :: d :: e :: f :: g :: h :: rest' =>
            if a < 256 ∧ b < 256 ∧ c < 256 ∧ d < 256
                ∧ e < 256 ∧ f < 256 ∧ g < 256 ∧ h < 256 then
              some (.after (decodeLE [a, b, c, d, e, f, g, h]), rest')
            else none
        | _ => none
      else if op = 7 then
        match rest with
        | c :: rest' =>
            if c < 256 then some (.chain c, rest') else none
        | [] => none
      else none
termination_by fuel _ => (fuel, 0, 0)

def parseChildren : Nat → Nat → List Nat → Option (List Expr × List Nat)
  | _, 0, bs => some ([], bs)
  | fuel, n + 1, bs =>
      match parseExpr fuel bs with
      | some (e, rest) =>
          (parseChildren fuel n rest).map fun p => (e :: p.1, p.2)
      | none => none
termination_by fuel n _ => (fuel, 1, n)
end

/-- Decode a full policy: header, one expression, no trailing bytes,
    node count `≤ 64`.  `none` is Python's `PolicyError` / Rust's `Error`
    (the specific error kind is not modelled). -/
def decode (bs : List Nat) : Option Expr :=
  match bs with
  | 66 :: 83 :: 86 :: 77 :: 1 :: rest =>
      match parseExpr 16 rest with
      | some (e, []) => if nodes e ≤ 64 then some e else none
      | _ => none
  | _ => none

/-- Evaluate policy *bytes* (Rust `evaluate`): `none` if invalid. -/
def evalPolicy (bs : List Nat) (witness : List Nat) (ctx : Context) :
    Option Bool :=
  (decode bs).map fun e => eval e witness ctx


/- Equation lemmas for `parseExpr`, one per opcode.  The generated
   equations split on how many bytes follow the opcode; these do not. -/
theorem parseExpr_sig {fuel a b : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (1 :: a :: b :: rest)
      = if a < 256 ∧ b < 256 then some (.sig (a + 256 * b), rest)
        else none := by
  simp [parseExpr]

theorem parseExpr_all {fuel n : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (2 :: n :: rest)
      = if 1 ≤ n ∧ n ≤ 16 then
          (parseChildren fuel n rest).map (fun p => (.all p.1, p.2))
        else none := by
  cases rest with
  | nil => simp [parseExpr]
  | cons b rest' => simp [parseExpr]

theorem parseExpr_any {fuel n : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (3 :: n :: rest)
      = if 1 ≤ n ∧ n ≤ 16 then
          (parseChildren fuel n rest).map (fun p => (.any p.1, p.2))
        else none := by
  cases rest with
  | nil => simp [parseExpr]
  | cons b rest' => simp [parseExpr]

theorem parseExpr_threshold {fuel k n : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (4 :: k :: n :: rest)
      = if 1 ≤ k ∧ k ≤ n ∧ n ≤ 16 then
          (parseChildren fuel n rest).map (fun p => (.threshold k p.1, p.2))
        else none := by
  simp [parseExpr]

theorem parseExpr_before8 {fuel a b c d e f g h : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (5 :: a :: b :: c :: d :: e :: f :: g :: h :: rest)
      = if a < 256 ∧ b < 256 ∧ c < 256 ∧ d < 256
            ∧ e < 256 ∧ f < 256 ∧ g < 256 ∧ h < 256 then
          some (.before (decodeLE [a, b, c, d, e, f, g, h]), rest)
        else none := by
  simp [parseExpr]

theorem parseExpr_after8 {fuel a b c d e f g h : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (6 :: a :: b :: c :: d :: e :: f :: g :: h :: rest)
      = if a < 256 ∧ b < 256 ∧ c < 256 ∧ d < 256
            ∧ e < 256 ∧ f < 256 ∧ g < 256 ∧ h < 256 then
          some (.after (decodeLE [a, b, c, d, e, f, g, h]), rest)
        else none := by
  simp [parseExpr]

theorem parseExpr_chain {fuel c : Nat} {rest : List Nat} :
    parseExpr (fuel + 1) (7 :: c :: rest)
      = if c < 256 then some (.chain c, rest) else none := by
  cases rest with
  | nil => simp [parseExpr]
  | cons b rest' => simp [parseExpr]

theorem parseExpr_bad_op {fuel op : Nat} {rest : List Nat}
    (h1 : op ≠ 1) (h2 : op ≠ 2) (h3 : op ≠ 3) (h4 : op ≠ 4)
    (h5 : op ≠ 5) (h6 : op ≠ 6) (h7 : op ≠ 7) :
    parseExpr (fuel + 1) (op :: rest) = none := by
  cases rest with
  | nil => simp [parseExpr, h1, h2, h3, h4, h5, h6, h7]
  | cons a rest1 =>
      cases rest1 with
      | nil => simp [parseExpr, h1, h2, h3, h4, h5, h6, h7]
      | cons b rest2 => simp [parseExpr, h1, h2, h3, h4, h5, h6, h7]

/-! ## Parser correctness: encoding parses back, parsing yields canonical bytes -/

theorem parseChildren_encode {cs : List Expr} {fuel : Nat}
    (hWF : ∀ c ∈ cs, WF c)
    (hdepth : ∀ c ∈ cs, depth c ≤ fuel)
    (hIH : ∀ c ∈ cs, ∀ fuel rest, WF c → depth c ≤ fuel →
      parseExpr fuel (encodeExpr c ++ rest) = some (c, rest)) :
    ∀ rest, parseChildren fuel cs.length (cs.flatMap encodeExpr ++ rest)
      = some (cs, rest) := by
  induction cs with
  | nil => intro rest; simp [parseChildren]
  | cons a cs ih =>
      intro rest
      have haWF := hWF a (by simp)
      have haDepth := hdepth a (by simp)
      have hparse := hIH a (by simp) fuel (cs.flatMap encodeExpr ++ rest)
        haWF haDepth
      have hchild := ih
        (fun c hc => hWF c (List.mem_cons_of_mem a hc))
        (fun c hc => hdepth c (List.mem_cons_of_mem a hc))
        (fun c hc => hIH c (List.mem_cons_of_mem a hc)) rest
      simp only [List.length_cons, List.flatMap_cons, List.append_assoc]
      simp [parseChildren, hparse, hchild]

theorem parseExpr_before {fuel : Nat} {bs rest : List Nat}
    (hlen : bs.length = 8) (hbytes : ∀ b ∈ bs, b < 256) :
    parseExpr (fuel + 1) (5 :: (bs ++ rest))
      = some (.before (decodeLE bs), rest) := by
  match bs, hlen with
  | [a, b, c, d, e, f, g, h], _ =>
      have ha := hbytes a (by simp)
      have hb := hbytes b (by simp)
      have hc := hbytes c (by simp)
      have hd := hbytes d (by simp)
      have he := hbytes e (by simp)
      have hf := hbytes f (by simp)
      have hg := hbytes g (by simp)
      have hh := hbytes h (by simp)
      simp [parseExpr, ha, hb, hc, hd, he, hf, hg, hh]

theorem parseExpr_after {fuel : Nat} {bs rest : List Nat}
    (hlen : bs.length = 8) (hbytes : ∀ b ∈ bs, b < 256) :
    parseExpr (fuel + 1) (6 :: (bs ++ rest))
      = some (.after (decodeLE bs), rest) := by
  match bs, hlen with
  | [a, b, c, d, e, f, g, h], _ =>
      have ha := hbytes a (by simp)
      have hb := hbytes b (by simp)
      have hc := hbytes c (by simp)
      have hd := hbytes d (by simp)
      have he := hbytes e (by simp)
      have hf := hbytes f (by simp)
      have hg := hbytes g (by simp)
      have hh := hbytes h (by simp)
      simp [parseExpr, ha, hb, hc, hd, he, hf, hg, hh]

/-- Encoding a well-formed expression within the depth budget parses
    back to exactly that expression, consuming exactly its bytes. -/
theorem parseExpr_encode (e : Expr) :
    ∀ fuel rest, WF e → depth e ≤ fuel →
      parseExpr fuel (encodeExpr e ++ rest) = some (e, rest) := by
  induction e using expr_ind with
  | sig s =>
      intro fuel rest hWF hdepth
      have hs : s < 65536 := (wf_sig s).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hval : s % 256 + 256 * ((s / 256) % 256) = s := by
            have h := mod256_add s 256 (by decide)
            rw [Nat.mod_eq_of_lt (show s < 256 * 256 by omega)] at h
            exact h
          have ha : s % 256 < 256 := Nat.mod_lt _ (by decide)
          have hb : (s / 256) % 256 < 256 := Nat.mod_lt _ (by decide)
          simp only [encodeExpr, encodeLE, List.cons_append, List.nil_append]
          rw [parseExpr_sig]
          simp [ha, hb, hval]
  | all cs ih =>
      intro fuel rest hWF hdepth
      obtain ⟨h1, h16, hcsWF⟩ := (wf_all cs).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hchildDepth : ∀ c ∈ cs, depth c ≤ fuel := by
            intro c hc
            have hlt := depth_child_lt hc
            simp only [depth] at hdepth
            omega
          have hchild := parseChildren_encode hcsWF hchildDepth
            (fun c hc => ih c hc) rest
          simp only [encodeExpr, List.cons_append]
          rw [parseExpr_all]
          simp [h1, h16, hchild]
  | any cs ih =>
      intro fuel rest hWF hdepth
      obtain ⟨h1, h16, hcsWF⟩ := (wf_any cs).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hchildDepth : ∀ c ∈ cs, depth c ≤ fuel := by
            intro c hc
            have hlt := depth_child_lt hc
            simp only [depth] at hdepth
            omega
          have hchild := parseChildren_encode hcsWF hchildDepth
            (fun c hc => ih c hc) rest
          simp only [encodeExpr, List.cons_append]
          rw [parseExpr_any]
          simp [h1, h16, hchild]
  | threshold k cs ih =>
      intro fuel rest hWF hdepth
      obtain ⟨hk1, hkn, h16, hcsWF⟩ := (wf_threshold k cs).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hchildDepth : ∀ c ∈ cs, depth c ≤ fuel := by
            intro c hc
            have hlt := depth_child_lt hc
            simp only [depth] at hdepth
            omega
          have hchild := parseChildren_encode hcsWF hchildDepth
            (fun c hc => ih c hc) rest
          simp only [encodeExpr, List.cons_append]
          rw [parseExpr_threshold]
          simp [hk1, hkn, h16, hchild]
  | before h =>
      intro fuel rest hWF hdepth
      have hh : h < 18446744073709551616 := (wf_before h).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hdec : decodeLE (encodeLE 8 h) = h := by
            rw [decodeLE_encodeLE]
            exact Nat.mod_eq_of_lt (by
              have : (256 : Nat) ^ 8 = 18446744073709551616 := by decide
              omega)
          simp only [encodeExpr, List.cons_append]
          rw [parseExpr_before (length_encodeLE 8 h)
            (fun b hb => mem_encodeLE_lt hb), hdec]
  | after h =>
      intro fuel rest hWF hdepth
      have hh : h < 18446744073709551616 := (wf_after h).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          have hdec : decodeLE (encodeLE 8 h) = h := by
            rw [decodeLE_encodeLE]
            exact Nat.mod_eq_of_lt (by
              have : (256 : Nat) ^ 8 = 18446744073709551616 := by decide
              omega)
          simp only [encodeExpr, List.cons_append]
          rw [parseExpr_after (length_encodeLE 8 h)
            (fun b hb => mem_encodeLE_lt hb), hdec]
  | chain c =>
      intro fuel rest hWF hdepth
      have hc : c < 256 := (wf_chain c).mp hWF
      cases fuel with
      | zero => simp [depth] at hdepth
      | succ fuel =>
          simp only [encodeExpr, List.cons_append, List.nil_append]
          rw [parseExpr_chain]
          simp [hc]

theorem parseChildren_sound_of {fuel : Nat}
    (hE : ∀ {bs : List Nat} {e : Expr} {rest : List Nat},
      parseExpr fuel bs = some (e, rest) →
      encodeExpr e ++ rest = bs ∧ WF e ∧ depth e ≤ fuel) :
    ∀ {n : Nat} {bs : List Nat} {cs : List Expr} {rest : List Nat},
      parseChildren fuel n bs = some (cs, rest) →
      cs.length = n ∧ cs.flatMap encodeExpr ++ rest = bs
        ∧ ∀ c ∈ cs, WF c ∧ depth c ≤ fuel := by
  intro n
  induction n with
  | zero =>
      intro bs cs rest h
      simp only [parseChildren, Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      exact ⟨rfl, rfl, fun c hc => by cases hc⟩
  | succ n ih =>
      intro bs cs rest h
      cases hhead : parseExpr fuel bs with
      | none => simp [parseChildren, hhead] at h
      | some p =>
          obtain ⟨e, rest1⟩ := p
          cases htail : parseChildren fuel n rest1 with
          | none => simp [parseChildren, hhead, htail] at h
          | some q =>
              obtain ⟨cs', rest2⟩ := q
              simp [parseChildren, hhead, htail] at h
              obtain ⟨rfl, rfl⟩ := h
              obtain ⟨hencE, hWFE, hdepthE⟩ := hE hhead
              obtain ⟨hlen, henc, hcs⟩ := ih htail
              refine ⟨by simp [hlen], ?_, ?_⟩
              · simp only [List.flatMap_cons, List.append_assoc, henc, hencE]
              · intro c hc
                cases hc with
                | head => exact ⟨hWFE, hdepthE⟩
                | tail _ hc => exact hcs c hc

/-- Soundness: anything the parser accepts is the canonical encoding of
    a well-formed expression within the depth budget.  In particular
    there is no second, non-canonical encoding of the same policy. -/
theorem parseExpr_sound : ∀ (fuel : Nat) {bs : List Nat} {e : Expr}
    {rest : List Nat},
    parseExpr fuel bs = some (e, rest) →
    encodeExpr e ++ rest = bs ∧ WF e ∧ depth e ≤ fuel := by
  intro fuel
  induction fuel with
  | zero =>
      intro bs e rest h
      simp [parseExpr] at h
  | succ fuel ih =>
      intro bs e rest h
      cases bs with
      | nil => simp [parseExpr] at h
      | cons op rest0 =>
          by_cases hop1 : op = 1
          · subst hop1
            cases rest0 with
            | nil => simp [parseExpr] at h
            | cons a rest1 =>
                cases rest1 with
                | nil => simp [parseExpr] at h
                | cons b rest2 =>
                    rw [parseExpr_sig] at h
                    by_cases hb : a < 256 ∧ b < 256
                    · rw [ite_eq_left hb] at h
                      simp only [Option.some.injEq] at h
                      obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                      obtain ⟨ha, hb'⟩ := hb
                      refine ⟨?_, ?_, by simp [depth]⟩
                      · have e1 : (a + 256 * b) % 256 = a := by omega
                        have e2 : ((a + 256 * b) / 256) % 256 = b := by omega
                        simp [encodeExpr, encodeLE, e1, e2]
                      · rw [wf_sig]; omega
                    · simp [hb] at h
          · by_cases hop2 : op = 2
            · subst hop2
              cases rest0 with
              | nil => simp [parseExpr] at h
              | cons n rest1 =>
                  rw [parseExpr_all] at h
                  by_cases hb : 1 ≤ n ∧ n ≤ 16
                  · rw [ite_eq_left hb] at h
                    cases hchild : parseChildren fuel n rest1 with
                    | none => simp [hchild] at h
                    | some p =>
                        obtain ⟨cs, rest2⟩ := p
                        simp only [hchild, Option.map_some, Option.some.injEq] at h
                        obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                        obtain ⟨hlen, henc, hcs⟩ :=
                          parseChildren_sound_of (fun hh => ih hh) hchild
                        refine ⟨?_, ?_, ?_⟩
                        · simp only [encodeExpr, List.cons_append, hlen, henc]
                        · rw [wf_all]
                          exact ⟨by omega, by omega,
                            fun c hc => (hcs c hc).1⟩
                        · simp only [depth]
                          have hmax : (cs.map depth).foldr Nat.max 0 ≤ fuel :=
                            foldr_max_le (by
                              intro x hx
                              obtain ⟨c, hc, rfl⟩ := List.mem_map.mp hx
                              exact (hcs c hc).2)
                          omega
                  · simp [hb] at h
            · by_cases hop3 : op = 3
              · subst hop3
                cases rest0 with
                | nil => simp [parseExpr] at h
                | cons n rest1 =>
                    rw [parseExpr_any] at h
                    by_cases hb : 1 ≤ n ∧ n ≤ 16
                    · rw [ite_eq_left hb] at h
                      cases hchild : parseChildren fuel n rest1 with
                      | none => simp [hchild] at h
                      | some p =>
                          obtain ⟨cs, rest2⟩ := p
                          simp only [hchild, Option.map_some,
                            Option.some.injEq] at h
                          obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                          obtain ⟨hlen, henc, hcs⟩ :=
                            parseChildren_sound_of (fun hh => ih hh) hchild
                          refine ⟨?_, ?_, ?_⟩
                          · simp only [encodeExpr, List.cons_append, hlen, henc]
                          · rw [wf_any]
                            exact ⟨by omega, by omega,
                              fun c hc => (hcs c hc).1⟩
                          · simp only [depth]
                            have hmax : (cs.map depth).foldr Nat.max 0 ≤ fuel :=
                              foldr_max_le (by
                                intro x hx
                                obtain ⟨c, hc, rfl⟩ := List.mem_map.mp hx
                                exact (hcs c hc).2)
                            omega
                    · simp [hb] at h
              · by_cases hop4 : op = 4
                · subst hop4
                  cases rest0 with
                  | nil => simp [parseExpr] at h
                  | cons k rest1 =>
                      cases rest1 with
                      | nil => simp [parseExpr] at h
                      | cons n rest2 =>
                          rw [parseExpr_threshold] at h
                          by_cases hb : 1 ≤ k ∧ k ≤ n ∧ n ≤ 16
                          · rw [ite_eq_left hb] at h
                            cases hchild : parseChildren fuel n rest2 with
                            | none => simp [hchild] at h
                            | some p =>
                                obtain ⟨cs, rest3⟩ := p
                                simp only [hchild, Option.map_some,
                                  Option.some.injEq] at h
                                obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                                obtain ⟨hlen, henc, hcs⟩ :=
                                  parseChildren_sound_of (fun hh => ih hh)
                                    hchild
                                refine ⟨?_, ?_, ?_⟩
                                · simp only [encodeExpr, List.cons_append,
                                    hlen, henc]
                                · rw [wf_threshold]
                                  exact ⟨hb.1, by omega, by omega,
                                    fun c hc => (hcs c hc).1⟩
                                · simp only [depth]
                                  have hmax :
                                      (cs.map depth).foldr Nat.max 0 ≤ fuel :=
                                    foldr_max_le (by
                                      intro x hx
                                      obtain ⟨c, hc, rfl⟩ := List.mem_map.mp hx
                                      exact (hcs c hc).2)
                                  omega
                          · simp [hb] at h
                · by_cases hop5 : op = 5
                  · subst hop5
                    cases rest0 with
                    | nil => simp [parseExpr] at h
                    | cons a r1 => cases r1 with
                      | nil => simp [parseExpr] at h
                      | cons b r2 => cases r2 with
                        | nil => simp [parseExpr] at h
                        | cons c r3 => cases r3 with
                          | nil => simp [parseExpr] at h
                          | cons d r4 => cases r4 with
                            | nil => simp [parseExpr] at h
                            | cons e8 r5 => cases r5 with
                              | nil => simp [parseExpr] at h
                              | cons f r6 => cases r6 with
                                | nil => simp [parseExpr] at h
                                | cons g r7 => cases r7 with
                                  | nil => simp [parseExpr] at h
                                  | cons h8 rest1 =>
                                      rw [parseExpr_before8] at h
                                      by_cases hb : a < 256 ∧ b < 256 ∧ c < 256
                                          ∧ d < 256 ∧ e8 < 256 ∧ f < 256
                                          ∧ g < 256 ∧ h8 < 256
                                      · rw [ite_eq_left hb] at h
                                        simp only [Option.some.injEq] at h
                                        obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                                        refine ⟨?_, ?_, by simp [depth]⟩
                                        · have henc : encodeLE
                                              [a, b, c, d, e8, f, g, h8].length
                                              (decodeLE
                                                [a, b, c, d, e8, f, g, h8])
                                              = [a, b, c, d, e8, f, g, h8] :=
                                            encodeLE_decodeLE _
                                              (by
                                                intro x hx
                                                simp only [List.mem_cons,
                                                  List.not_mem_nil,
                                                  or_false] at hx
                                                obtain ⟨ha, hb1, hc, hd, he,
                                                  hf, hg, hh⟩ := hb
                                                omega)
                                          simp only [List.length_cons,
                                            List.length_nil] at henc
                                          simp [encodeExpr, henc]
                                        · rw [wf_before]
                                          have hlt := decodeLE_lt
                                            [a, b, c, d, e8, f, g, h8]
                                            (by
                                              intro x hx
                                              simp only [List.mem_cons,
                                                List.not_mem_nil,
                                                or_false] at hx
                                              obtain ⟨ha, hb1, hc, hd, he,
                                                hf, hg, hh⟩ := hb
                                              omega)
                                          simp only [List.length_cons,
                                            List.length_nil] at hlt
                                          have hpow : (256 : Nat) ^ 8
                                              = 18446744073709551616 := by
                                            decide
                                          omega
                                      · simp [hb] at h
                  · by_cases hop6 : op = 6
                    · subst hop6
                      cases rest0 with
                      | nil => simp [parseExpr] at h
                      | cons a r1 => cases r1 with
                        | nil => simp [parseExpr] at h
                        | cons b r2 => cases r2 with
                          | nil => simp [parseExpr] at h
                          | cons c r3 => cases r3 with
                            | nil => simp [parseExpr] at h
                            | cons d r4 => cases r4 with
                              | nil => simp [parseExpr] at h
                              | cons e8 r5 => cases r5 with
                                | nil => simp [parseExpr] at h
                                | cons f r6 => cases r6 with
                                  | nil => simp [parseExpr] at h
                                  | cons g r7 => cases r7 with
                                    | nil => simp [parseExpr] at h
                                    | cons h8 rest1 =>
                                        rw [parseExpr_after8] at h
                                        by_cases hb : a < 256 ∧ b < 256
                                            ∧ c < 256 ∧ d < 256 ∧ e8 < 256
                                            ∧ f < 256 ∧ g < 256 ∧ h8 < 256
                                        · rw [ite_eq_left hb] at h
                                          simp only [Option.some.injEq] at h
                                          obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                                          refine ⟨?_, ?_, by simp [depth]⟩
                                          · have henc : encodeLE
                                                [a, b, c, d, e8, f, g, h8].length
                                                (decodeLE
                                                  [a, b, c, d, e8, f, g, h8])
                                                = [a, b, c, d, e8, f, g, h8] :=
                                              encodeLE_decodeLE _
                                                (by
                                                  intro x hx
                                                  simp only [List.mem_cons,
                                                    List.not_mem_nil,
                                                    or_false] at hx
                                                  obtain ⟨ha, hb1, hc, hd, he,
                                                    hf, hg, hh⟩ := hb
                                                  omega)
                                            simp only [List.length_cons,
                                              List.length_nil] at henc
                                            simp [encodeExpr, henc]
                                          · rw [wf_after]
                                            have hlt := decodeLE_lt
                                              [a, b, c, d, e8, f, g, h8]
                                              (by
                                                intro x hx
                                                simp only [List.mem_cons,
                                                  List.not_mem_nil,
                                                  or_false] at hx
                                                obtain ⟨ha, hb1, hc, hd, he,
                                                  hf, hg, hh⟩ := hb
                                                omega)
                                            simp only [List.length_cons,
                                              List.length_nil] at hlt
                                            have hpow : (256 : Nat) ^ 8
                                                = 18446744073709551616 := by
                                              decide
                                            omega
                                        · simp [hb] at h
                    · by_cases hop7 : op = 7
                      · subst hop7
                        cases rest0 with
                        | nil => simp [parseExpr] at h
                        | cons c rest1 =>
                            rw [parseExpr_chain] at h
                            by_cases hb : c < 256
                            · rw [ite_eq_left hb] at h
                              simp only [Option.some.injEq] at h
                              obtain ⟨rfl, rfl⟩ := Prod.mk.inj h
                              exact ⟨by simp [encodeExpr],
                                (wf_chain c).mpr hb, by simp [depth]⟩
                            · simp [hb] at h
                      · rw [parseExpr_bad_op hop1 hop2 hop3 hop4 hop5 hop6
                          hop7] at h
                        cases h

/-! ## Decode / encode round-trips and injectivity -/

/-- Every well-formed policy within the v1 limits decodes from its
    canonical encoding. -/
theorem decode_encode {e : Expr} (h : PolicyWF e) :
    decode (encodePolicy e) = some e := by
  obtain ⟨hWF, hdepth, hnodes⟩ := h
  have hparse := parseExpr_encode e 16 [] hWF hdepth
  simp only [encodePolicy, List.append_nil] at *
  simp [decode, hparse, hnodes]

/-- Every accepted byte string is the canonical encoding of the policy
    it decodes to, and that policy is within the v1 limits. -/
theorem encode_decode {bs : List Nat} {e : Expr}
    (h : decode bs = some e) :
    encodePolicy e = bs ∧ PolicyWF e := by
  cases bs with
  | nil => simp [decode] at h
  | cons b0 bs1 => cases bs1 with
    | nil => simp [decode] at h
    | cons b1 bs2 => cases bs2 with
      | nil => simp [decode] at h
      | cons b2 bs3 => cases bs3 with
        | nil => simp [decode] at h
        | cons b3 bs4 => cases bs4 with
          | nil => simp [decode] at h
          | cons b4 rest =>
              by_cases h0 : b0 = 66
              · subst h0
                by_cases h1 : b1 = 83
                · subst h1
                  by_cases h2 : b2 = 86
                  · subst h2
                    by_cases h3 : b3 = 77
                    · subst h3
                      by_cases h4 : b4 = 1
                      · subst h4
                        simp only [decode] at h
                        cases hparse : parseExpr 16 rest with
                        | none => simp [hparse] at h
                        | some p =>
                            obtain ⟨e', rest'⟩ := p
                            cases rest' with
                            | cons x xs => simp [hparse] at h
                            | nil =>
                                simp only [hparse] at h
                                by_cases hnodes : nodes e' ≤ 64
                                · rw [ite_eq_left hnodes] at h
                                  simp only [Option.some.injEq] at h
                                  subst h
                                  obtain ⟨henc, hWF, hdepth⟩ :=
                                    parseExpr_sound 16 hparse
                                  simp only [List.append_nil] at henc
                                  exact ⟨by simp [encodePolicy, henc],
                                    hWF, hdepth, hnodes⟩
                                · simp [hnodes] at h
                      · simp [decode, h4] at h
                    · simp [decode, h3] at h
                  · simp [decode, h2] at h
                · simp [decode, h1] at h
              · simp [decode, h0] at h

/-- **Decode is injective on canonical encodings**: two accepted byte
    strings that decode to the same policy are byte-for-byte equal.
    Equivalently, each policy has exactly one accepted encoding. -/
theorem decode_injective {b1 b2 : List Nat} {e : Expr}
    (h1 : decode b1 = some e) (h2 : decode b2 = some e) :
    b1 = b2 := by
  have e1 := (encode_decode h1).1
  have e2 := (encode_decode h2).1
  rw [← e1, ← e2]

/-- Encoding is injective on well-formed policies. -/
theorem encode_injective {e1 e2 : Expr}
    (h1 : PolicyWF e1) (h2 : PolicyWF e2)
    (h : encodePolicy e1 = encodePolicy e2) :
    e1 = e2 := by
  have d1 := decode_encode h1
  have d2 := decode_encode h2
  rw [h] at d1
  rw [d1] at d2
  exact Option.some.inj d2

/-- Bytecode evaluation agrees with AST evaluation on canonical bytes. -/
theorem evalPolicy_encode {e : Expr} (h : PolicyWF e)
    (witness : List Nat) (ctx : Context) :
    evalPolicy (encodePolicy e) witness ctx = some (eval e witness ctx) := by
  simp [evalPolicy, decode_encode h]

/-! ## Lint intervals: cut points, spans, merging (Python `_intervals`,
    `_merge`) -/

/-- Insert into a sorted list, dropping duplicates. -/
def insertSorted (x : Nat) : List Nat → List Nat
  | [] => [x]
  | y :: ys =>
      if x < y then x :: y :: ys
      else if x = y then y :: ys
      else y :: insertSorted x ys

/-- Sorted list of distinct elements (Python `sorted({...})`). -/
def sortDedup : List Nat → List Nat
  | [] => []
  | x :: xs => insertSorted x (sortDedup xs)

theorem mem_insertSorted {x z : Nat} {l : List Nat} :
    z ∈ insertSorted x l ↔ z = x ∨ z ∈ l := by
  induction l with
  | nil => simp [insertSorted]
  | cons y ys ih =>
      by_cases h1 : x < y
      · simp only [insertSorted, h1, ↓reduceIte, List.mem_cons]
      · by_cases h2 : x = y
        · subst h2
          simp [insertSorted, h1]
        · simp only [insertSorted, h1, h2, ↓reduceIte, List.mem_cons, ih]
          constructor <;> intro h
          · cases h with
            | inl h => exact Or.inr (Or.inl h)
            | inr h =>
                cases h with
                | inl h => exact Or.inl h
                | inr h => exact Or.inr (Or.inr h)
          · cases h with
            | inl h => exact Or.inr (Or.inl h)
            | inr h =>
                cases h with
                | inl h => exact Or.inl h
                | inr h => exact Or.inr (Or.inr h)

theorem pairwise_insertSorted {x : Nat} {l : List Nat}
    (h : List.Pairwise (· < ·) l) :
    List.Pairwise (· < ·) (insertSorted x l) := by
  induction l with
  | nil => simp [insertSorted]
  | cons y ys ih =>
      rw [List.pairwise_cons] at h
      obtain ⟨hy, hys⟩ := h
      by_cases h1 : x < y
      · simp only [insertSorted, h1, ↓reduceIte]
        rw [List.pairwise_cons]
        refine ⟨?_, List.pairwise_cons.mpr ⟨hy, hys⟩⟩
        intro a ha
        cases ha with
        | head => exact h1
        | tail _ ha => exact Nat.lt_trans h1 (hy a ha)
      · by_cases h2 : x = y
        · subst h2
          simp only [insertSorted, h1, ↓reduceIte]
          exact List.pairwise_cons.mpr ⟨hy, hys⟩
        · simp only [insertSorted, h1, h2, ↓reduceIte]
          rw [List.pairwise_cons]
          refine ⟨?_, ih hys⟩
          intro a ha
          rw [mem_insertSorted] at ha
          cases ha with
          | inl ha => rw [ha]; omega
          | inr ha => exact hy a ha

theorem mem_sortDedup {x : Nat} {l : List Nat} :
    x ∈ sortDedup l ↔ x ∈ l := by
  induction l with
  | nil => simp [sortDedup]
  | cons y ys ih =>
      simp only [sortDedup, mem_insertSorted, ih, List.mem_cons]

theorem pairwise_sortDedup (l : List Nat) :
    List.Pairwise (· < ·) (sortDedup l) := by
  induction l with
  | nil => simp [sortDedup]
  | cons y ys ih => exact pairwise_insertSorted ih

/-- Lint cut points: `0` and every `before`/`after` height, sorted and
    deduplicated (Python `_intervals`). -/
def cuts (e : Expr) : List Nat := sortDedup (0 :: heights e)

theorem mem_cuts {e : Expr} {t : Nat} :
    t ∈ cuts e ↔ t = 0 ∨ t ∈ heights e := by
  simp [cuts, mem_sortDedup]

theorem zero_mem_cuts (e : Expr) : 0 ∈ cuts e := mem_cuts.mpr (Or.inl rfl)

theorem cuts_sorted (e : Expr) : List.Pairwise (· < ·) (cuts e) :=
  pairwise_sortDedup _

/-- Height intervals `[lo, hi)` between consecutive cut points;
    `hi = none` means unbounded. -/
def intervalsOf : List Nat → List (Nat × Option Nat)
  | [] => []
  | x :: xs => (x, xs.head?) :: intervalsOf xs

/-- `h` lies in the span `[lo, hi)`. -/
def InSpan (h : Nat) (iv : Nat × Option Nat) : Prop :=
  iv.1 ≤ h ∧ ∀ hi, iv.2 = some hi → h < hi

theorem mem_intervalsOf_lo_mem {l : List Nat} {iv : Nat × Option Nat}
    (h : iv ∈ intervalsOf l) : iv.1 ∈ l := by
  induction l with
  | nil => cases h
  | cons x xs ih =>
      simp only [intervalsOf, List.mem_cons] at h
      cases h with
      | inl h => rw [h]; simp
      | inr h => exact List.mem_cons_of_mem x (ih h)

/-- The interval starting at `lo` ends at or before the next cut point:
    no cut point lies strictly inside an interval.  This is what makes
    evaluation constant on each interval. -/
theorem mem_intervalsOf_successor {l : List Nat} {iv : Nat × Option Nat}
    (hsorted : List.Pairwise (· < ·) l)
    (h : iv ∈ intervalsOf l) {t : Nat} (ht : t ∈ l) (hlt : iv.1 < t) :
    ∃ hi, iv.2 = some hi ∧ hi ≤ t := by
  induction l with
  | nil => cases h
  | cons x xs ih =>
      rw [List.pairwise_cons] at hsorted
      obtain ⟨hx, hxs⟩ := hsorted
      simp only [intervalsOf, List.mem_cons] at h
      cases h with
      | inl h =>
          rw [h] at hlt ⊢
          simp only at hlt ⊢
          cases ht with
          | head => omega
          | tail _ ht =>
              cases xs with
              | nil => cases ht
              | cons y ys =>
                  simp only [List.head?_cons]
                  refine ⟨y, rfl, ?_⟩
                  cases ht with
                  | head => omega
                  | tail _ ht =>
                      have hy : List.Pairwise (· < ·) (y :: ys) := hxs
                      rw [List.pairwise_cons] at hy
                      exact Nat.le_of_lt (hy.1 t ht)
      | inr h =>
          have hlo : iv.1 ∈ xs := mem_intervalsOf_lo_mem h
          have hxlo : x < iv.1 := hx iv.1 hlo
          cases ht with
          | head => omega
          | tail _ ht => exact ih hxs h ht

/-- Every height lies in some interval, provided the first cut point
    is at or below it. -/
theorem intervalsOf_cover {x : Nat} {xs : List Nat} {h : Nat}
    (hsorted : List.Pairwise (· < ·) (x :: xs)) (hx : x ≤ h) :
    ∃ iv ∈ intervalsOf (x :: xs), InSpan h iv := by
  induction xs generalizing x with
  | nil =>
      exact ⟨(x, none), by simp [intervalsOf],
        hx, fun hi hhi => by cases hhi⟩
  | cons y ys ih =>
      by_cases hy : h < y
      · exact ⟨(x, some y), by simp [intervalsOf],
          hx, fun hi hhi => by
            injection hhi with hhi; omega⟩
      · have hsorted' : List.Pairwise (· < ·) (y :: ys) :=
          (List.pairwise_cons.mp hsorted).2
        obtain ⟨iv, hiv, hspan⟩ := ih hsorted' (by omega)
        exact ⟨iv, List.mem_cons_of_mem _ hiv, hspan⟩

/-- A span is well-formed if its end, when present, is past its start. -/
def SpanOK (iv : Nat × Option Nat) : Prop :=
  ∀ hi, iv.2 = some hi → iv.1 < hi

theorem mem_intervalsOf_spanOK {l : List Nat} {iv : Nat × Option Nat}
    (hsorted : List.Pairwise (· < ·) l)
    (h : iv ∈ intervalsOf l) : SpanOK iv := by
  induction l with
  | nil => cases h
  | cons x xs ih =>
      rw [List.pairwise_cons] at hsorted
      obtain ⟨hx, hxs⟩ := hsorted
      simp only [intervalsOf, List.mem_cons] at h
      cases h with
      | inl h =>
          rw [h]
          intro hi hhi
          simp only at hhi ⊢
          cases xs with
          | nil => cases hhi
          | cons y ys =>
              simp only [List.head?_cons, Option.some.injEq] at hhi
              rw [← hhi]
              exact hx y (by simp)
      | inr h => exact ih hxs h

theorem pairwise_intervalsOf_lo {l : List Nat}
    (hsorted : List.Pairwise (· < ·) l) :
    List.Pairwise (fun a b : Nat × Option Nat => a.1 ≤ b.1)
      (intervalsOf l) := by
  induction l with
  | nil => simp [intervalsOf]
  | cons x xs ih =>
      rw [List.pairwise_cons] at hsorted
      obtain ⟨hx, hxs⟩ := hsorted
      simp only [intervalsOf]
      rw [List.pairwise_cons]
      refine ⟨?_, ih hxs⟩
      intro iv hiv
      have hlo : iv.1 ∈ xs := mem_intervalsOf_lo_mem hiv
      exact Nat.le_of_lt (hx iv.1 hlo)

/-- Merge adjacent spans, as Python `_merge` does: `[a,b)` followed by
    `[b,c)` becomes `[a,c)`. -/
def mergeGo (cur : Nat × Option Nat) :
    List (Nat × Option Nat) → List (Nat × Option Nat)
  | [] => [cur]
  | iv :: rest =>
      if cur.2 = some iv.1 then mergeGo (cur.1, iv.2) rest
      else cur :: mergeGo iv rest

def mergeSpans : List (Nat × Option Nat) → List (Nat × Option Nat)
  | [] => []
  | iv :: rest => mergeGo iv rest

theorem inSpan_merge {a b : Nat × Option Nat} {h : Nat}
    (hadj : a.2 = some b.1) (hle : a.1 ≤ b.1) (hb : SpanOK b) :
    InSpan h (a.1, b.2) ↔ InSpan h a ∨ InSpan h b := by
  constructor
  · intro hm
    obtain ⟨hlo, hhi⟩ := hm
    by_cases hlt : h < b.1
    · exact Or.inl ⟨hlo, fun hi hhi' => by
        rw [hadj] at hhi'
        injection hhi' with hhi'
        omega⟩
    · exact Or.inr ⟨by omega, hhi⟩
  · intro hm
    cases hm with
    | inl hm =>
        obtain ⟨hlo, hhi⟩ := hm
        have hlt : h < b.1 := hhi b.1 hadj
        refine ⟨hlo, fun hi hhi' => ?_⟩
        have : b.1 < hi := hb hi hhi'
        omega
    | inr hm =>
        obtain ⟨hlo, hhi⟩ := hm
        exact ⟨by omega, hhi⟩

theorem mergeGo_mem {cur : Nat × Option Nat}
    {l : List (Nat × Option Nat)} {h : Nat}
    (hcur : SpanOK cur)
    (hl : ∀ iv ∈ l, SpanOK iv)
    (hle : ∀ iv ∈ l, cur.1 ≤ iv.1)
    (hpair : List.Pairwise (fun a b : Nat × Option Nat => a.1 ≤ b.1) l) :
    (∃ iv ∈ mergeGo cur l, InSpan h iv)
      ↔ InSpan h cur ∨ ∃ iv ∈ l, InSpan h iv := by
  induction l generalizing cur with
  | nil =>
      simp only [mergeGo, List.mem_cons, List.not_mem_nil, or_false]
      constructor
      · intro hm
        obtain ⟨iv, hiv, hspan⟩ := hm
        rw [← hiv]
        exact Or.inl hspan
      · intro hm
        cases hm with
        | inl hm => exact ⟨cur, rfl, hm⟩
        | inr hm => obtain ⟨iv, hiv, _⟩ := hm; cases hiv
  | cons iv rest ih =>
      rw [List.pairwise_cons] at hpair
      obtain ⟨hivle, hpairRest⟩ := hpair
      have hivOK : SpanOK iv := hl iv (by simp)
      have hrestOK : ∀ x ∈ rest, SpanOK x :=
        fun x hx => hl x (List.mem_cons_of_mem iv hx)
      by_cases hadj : cur.2 = some iv.1
      · have hcur' : SpanOK (cur.1, iv.2) := by
          intro hi hhi
          have h1 : cur.1 ≤ iv.1 := hle iv (by simp)
          have h2 : iv.1 < hi := hivOK hi hhi
          omega
        have hle' : ∀ x ∈ rest, (cur.1, iv.2).1 ≤ x.1 :=
          fun x hx => hle x (List.mem_cons_of_mem iv hx)
        simp only [mergeGo, hadj, ↓reduceIte]
        rw [ih hcur' hrestOK hle' hpairRest,
          inSpan_merge hadj (hle iv (by simp)) hivOK]
        constructor
        · intro hm
          cases hm with
          | inl hm =>
              cases hm with
              | inl hm => exact Or.inl hm
              | inr hm =>
                  exact Or.inr ⟨iv, by simp, hm⟩
          | inr hm =>
              obtain ⟨x, hx, hspan⟩ := hm
              exact Or.inr ⟨x, List.mem_cons_of_mem iv hx, hspan⟩
        · intro hm
          cases hm with
          | inl hm => exact Or.inl (Or.inl hm)
          | inr hm =>
              obtain ⟨x, hx, hspan⟩ := hm
              cases hx with
              | head => exact Or.inl (Or.inr hspan)
              | tail _ hx => exact Or.inr ⟨x, hx, hspan⟩
      · have hle' : ∀ x ∈ rest, iv.1 ≤ x.1 := hivle
        have hmerge : mergeGo cur (iv :: rest) = cur :: mergeGo iv rest := by
          simp [mergeGo, hadj]
        rw [hmerge]
        have hih := ih hivOK hrestOK hle' hpairRest
        constructor
        · intro hm
          obtain ⟨x, hx, hspan⟩ := hm
          cases hx with
          | head => exact Or.inl hspan
          | tail _ hx =>
              cases hih.mp ⟨x, hx, hspan⟩ with
              | inl hm => exact Or.inr ⟨iv, by simp, hm⟩
              | inr hm =>
                  obtain ⟨y, hy, hspany⟩ := hm
                  exact Or.inr ⟨y, List.mem_cons_of_mem iv hy, hspany⟩
        · intro hm
          cases hm with
          | inl hm => exact ⟨cur, by simp, hm⟩
          | inr hm =>
              obtain ⟨x, hx, hspan⟩ := hm
              cases hx with
              | head =>
                  obtain ⟨y, hy, hspany⟩ := hih.mpr (Or.inl hspan)
                  exact ⟨y, List.mem_cons_of_mem cur hy, hspany⟩
              | tail _ hx =>
                  obtain ⟨y, hy, hspany⟩ :=
                    hih.mpr (Or.inr ⟨x, hx, hspan⟩)
                  exact ⟨y, List.mem_cons_of_mem cur hy, hspany⟩

/-- Merging does not change which heights are covered. -/
theorem mergeSpans_mem {l : List (Nat × Option Nat)} {h : Nat}
    (hl : ∀ iv ∈ l, SpanOK iv)
    (hpair : List.Pairwise (fun a b : Nat × Option Nat => a.1 ≤ b.1) l) :
    (∃ iv ∈ mergeSpans l, InSpan h iv) ↔ ∃ iv ∈ l, InSpan h iv := by
  cases l with
  | nil => simp [mergeSpans]
  | cons iv rest =>
      rw [List.pairwise_cons] at hpair
      obtain ⟨hivle, hpairRest⟩ := hpair
      simp only [mergeSpans]
      rw [mergeGo_mem (hl iv (by simp))
        (fun x hx => hl x (List.mem_cons_of_mem iv hx)) hivle hpairRest]
      constructor
      · intro hm
        cases hm with
        | inl hm => exact ⟨iv, by simp, hm⟩
        | inr hm =>
            obtain ⟨x, hx, hspan⟩ := hm
            exact ⟨x, List.mem_cons_of_mem iv hx, hspan⟩
      · intro hm
        obtain ⟨x, hx, hspan⟩ := hm
        cases hx with
        | head => exact Or.inl hspan
        | tail _ hx => exact Or.inr ⟨x, hx, hspan⟩

/-! ## Evaluation is monotone in the witness and constant between
    cut points.  These are the two facts that make the lint exact
    (Python: "policies are monotone in signatures"). -/

theorem all_congr_of_forall {α : Type} {l : List α}
    {p q : α → Bool} (h : ∀ x ∈ l, p x = q x) :
    l.all p = l.all q := by
  induction l with
  | nil => rfl
  | cons a l ih =>
      simp only [List.all_cons, h a (by simp),
        ih (fun x hx => h x (List.mem_cons_of_mem a hx))]

theorem any_congr_of_forall {α : Type} {l : List α}
    {p q : α → Bool} (h : ∀ x ∈ l, p x = q x) :
    l.any p = l.any q := by
  induction l with
  | nil => rfl
  | cons a l ih =>
      simp only [List.any_cons, h a (by simp),
        ih (fun x hx => h x (List.mem_cons_of_mem a hx))]

theorem filter_length_congr_of_forall {α : Type} {l : List α}
    {p q : α → Bool} (h : ∀ x ∈ l, p x = q x) :
    (l.filter p).length = (l.filter q).length := by
  induction l with
  | nil => rfl
  | cons a l ih =>
      have ha : p a = q a := h a (by simp)
      have ih' := ih (fun x hx => h x (List.mem_cons_of_mem a hx))
      cases hp : p a <;> cases hq : q a <;> simp [List.filter, hp, hq, ih']
        at ha ⊢

theorem filter_length_le_of_imp {α : Type} {l : List α}
    {p q : α → Bool} (h : ∀ x ∈ l, p x = true → q x = true) :
    (l.filter p).length ≤ (l.filter q).length := by
  induction l with
  | nil => simp
  | cons a l ih =>
      have ih' := ih (fun x hx => h x (List.mem_cons_of_mem a hx))
      by_cases hp : p a = true
      · have hq : q a = true := h a (by simp) hp
        simp [List.filter, hp, hq]
        omega
      · have hp' : p a = false := by
          cases hpa : p a with
          | false => rfl
          | true => exact absurd hpa hp
        cases hq : q a <;> simp [List.filter, hp', hq] <;> omega

theorem heights_child_mem {cs : List Expr} {c : Expr} (hc : c ∈ cs)
    {t : Nat} (ht : t ∈ heights c) :
    t ∈ cs.flatMap heights :=
  List.mem_flatMap.mpr ⟨c, hc, ht⟩

theorem schemes_child_mem {cs : List Expr} {c : Expr} (hc : c ∈ cs)
    {s : Nat} (hs : s ∈ schemes c) :
    s ∈ cs.flatMap schemes :=
  List.mem_flatMap.mpr ⟨c, hc, hs⟩

/-- Evaluation at height `h` equals evaluation at height `lo` when no
    `before`/`after` threshold separates them. -/
theorem eval_height_congr (e : Expr) {witness : List Nat} {chain lo h : Nat}
    (H : ∀ t ∈ heights e, (h < t ↔ lo < t) ∧ (t ≤ h ↔ t ≤ lo)) :
    eval e witness ⟨chain, h⟩ = eval e witness ⟨chain, lo⟩ := by
  induction e using expr_ind with
  | sig s => simp only [eval]
  | all cs ih =>
      simp only [eval]
      apply all_congr_of_forall
      intro c hc
      apply ih c hc
      intro t ht
      exact H t (by
        simp only [heights]
        exact heights_child_mem hc ht)
  | any cs ih =>
      simp only [eval]
      apply any_congr_of_forall
      intro c hc
      apply ih c hc
      intro t ht
      exact H t (by
        simp only [heights]
        exact heights_child_mem hc ht)
  | threshold k cs ih =>
      simp only [eval]
      have hlen : (cs.filter (fun c => eval c witness ⟨chain, h⟩)).length
          = (cs.filter (fun c => eval c witness ⟨chain, lo⟩)).length :=
        filter_length_congr_of_forall (fun c hc => ih c hc (fun t ht =>
          H t (by
            simp only [heights]
            exact heights_child_mem hc ht)))
      rw [hlen]
  | before t =>
      have ht := (H t (by simp [heights])).1
      simp only [eval]
      rw [decide_eq_decide]
      exact ht
  | after t =>
      have ht := (H t (by simp [heights])).2
      simp only [eval]
      rw [decide_eq_decide]
      exact ht
  | chain c => simp only [eval]

/-- Monotonicity: enlarging the witness (on schemes the policy names)
    never revokes authorization.  There is no `NOT` in the language. -/
theorem eval_mono (e : Expr) {w1 w2 : List Nat} {ctx : Context}
    (H : ∀ s ∈ schemes e, s ∈ w1 → s ∈ w2) :
    eval e w1 ctx = true → eval e w2 ctx = true := by
  induction e using expr_ind with
  | sig s =>
      intro hev
      simp only [eval, decide_eq_true_eq] at hev ⊢
      exact H s (by simp [schemes]) hev
  | all cs ih =>
      intro hev
      simp only [eval, List.all_eq_true] at hev ⊢
      intro c hc
      exact ih c hc (fun s hs => H s (by
        simp only [schemes]
        exact schemes_child_mem hc hs)) (hev c hc)
  | any cs ih =>
      intro hev
      simp only [eval, List.any_eq_true] at hev ⊢
      obtain ⟨c, hc, hevc⟩ := hev
      exact ⟨c, hc, ih c hc (fun s hs => H s (by
        simp only [schemes]
        exact schemes_child_mem hc hs)) hevc⟩
  | threshold k cs ih =>
      intro hev
      simp only [eval, decide_eq_true_eq] at hev ⊢
      have hle := filter_length_le_of_imp
        (l := cs)
        (p := fun c => eval c w1 ctx)
        (q := fun c => eval c w2 ctx)
        (fun c hc hevc => ih c hc (fun s hs => H s (by
          simp only [schemes]
          exact schemes_child_mem hc hs)) hevc)
      omega
  | before t => intro hev; simp only [eval] at hev ⊢; exact hev
  | after t => intro hev; simp only [eval] at hev ⊢; exact hev
  | chain c => intro hev; simp only [eval] at hev ⊢; exact hev

/-- Monotonicity for a plain witness superset. -/
theorem eval_mono_witness (e : Expr) {w1 w2 : List Nat} {ctx : Context}
    (H : ∀ s ∈ w1, s ∈ w2) :
    eval e w1 ctx = true → eval e w2 ctx = true :=
  eval_mono e (fun s _ hs => H s hs)

/-! ## The lint (Python `lint`) -/

/-- The strongest classical-only witness: every classical scheme the
    policy names. -/
def classicalWitness (e : Expr) : List Nat :=
  (schemes e).filter isClassical

/-- The strongest post-quantum-only witness. -/
def pqWitness (e : Expr) : List Nat :=
  (schemes e).filter (fun s => !isClassical s)

/-- Merged height intervals on which classical keys alone can
    authorize on `chain` (Python `classical_only`). -/
def lintClassical (e : Expr) (chain : Nat) : List (Nat × Option Nat) :=
  mergeSpans ((intervalsOf (cuts e)).filter
    (fun iv => eval e (classicalWitness e) ⟨chain, iv.1⟩))

/-- Merged height intervals on which post-quantum keys alone cannot
    authorize on `chain` (Python `pq_unreachable`). -/
def lintPqUnreachable (e : Expr) (chain : Nat) :
    List (Nat × Option Nat) :=
  mergeSpans ((intervalsOf (cuts e)).filter
    (fun iv => !eval e (pqWitness e) ⟨chain, iv.1⟩))

/-- Python `no_pq_named`. -/
def noPqNamed (e : Expr) : Bool := (pqWitness e).isEmpty

theorem noPqNamed_iff {e : Expr} :
    noPqNamed e = true ↔ ∀ s ∈ schemes e, isClassical s = true := by
  simp only [noPqNamed, pqWitness, List.isEmpty_iff, List.filter_eq_nil_iff]
  constructor
  · intro h s hs
    have := h s hs
    cases hc : isClassical s with
    | true => rfl
    | false => simp [hc] at this
  · intro h s hs
    simp [h s hs]

theorem exists_span_filter_intervals {e : Expr} {p : Nat → Bool}
    {h : Nat}
    (hconst : ∀ lo, (∀ t ∈ heights e,
        (h < t ↔ lo < t) ∧ (t ≤ h ↔ t ≤ lo)) → p h = p lo) :
    (∃ iv ∈ mergeSpans ((intervalsOf (cuts e)).filter
        (fun iv => p iv.1)), InSpan h iv) ↔ p h = true := by
  have hsorted := cuts_sorted e
  have hmerge : (∃ iv ∈ mergeSpans ((intervalsOf (cuts e)).filter
        (fun iv => p iv.1)), InSpan h iv)
      ↔ ∃ iv ∈ (intervalsOf (cuts e)).filter (fun iv => p iv.1),
          InSpan h iv :=
    mergeSpans_mem
      (fun iv hiv => mem_intervalsOf_spanOK hsorted
        (List.mem_filter.mp hiv).1)
      ((pairwise_intervalsOf_lo hsorted).filter _)
  rw [hmerge]
  constructor
  · intro hm
    obtain ⟨iv, hiv, hspan⟩ := hm
    obtain ⟨hivInt, hp⟩ := List.mem_filter.mp hiv
    have hloMem : iv.1 ∈ cuts e := mem_intervalsOf_lo_mem hivInt
    have hcomparisons : ∀ t ∈ heights e,
        (h < t ↔ iv.1 < t) ∧ (t ≤ h ↔ t ≤ iv.1) := by
      intro t ht
      have htCuts : t ∈ cuts e := mem_cuts.mpr (Or.inr ht)
      by_cases hlt : iv.1 < t
      · obtain ⟨hi, hhi, hle⟩ :=
          mem_intervalsOf_successor hsorted hivInt htCuts hlt
        have hh : h < hi := hspan.2 hi hhi
        omega
      · have hlo : iv.1 ≤ h := hspan.1
        omega
    rw [hconst iv.1 hcomparisons]
    exact hp
  · intro hp
    -- The first cut point is 0, so some interval covers `h`.
    have hhead : ∃ x xs, cuts e = x :: xs ∧ x = 0 := by
      cases hc : cuts e with
      | nil =>
          have := zero_mem_cuts e
          rw [hc] at this
          cases this
      | cons x xs =>
          refine ⟨x, xs, rfl, ?_⟩
          by_cases hx : x = 0
          · exact hx
          · have h0 : (0 : Nat) ∈ x :: xs := by
              have := zero_mem_cuts e
              rw [hc] at this
              exact this
            cases h0 with
            | head => exact absurd rfl hx
            | tail _ h0 =>
                have hpair := cuts_sorted e
                rw [hc, List.pairwise_cons] at hpair
                have := hpair.1 0 h0
                omega
    obtain ⟨x, xs, hc, rfl⟩ := hhead
    have hsorted' : List.Pairwise (· < ·) (0 :: xs) := by
      rw [← hc]
      exact hsorted
    obtain ⟨iv, hivInt, hspan⟩ := intervalsOf_cover hsorted' (Nat.zero_le h)
    have hivInt' : iv ∈ intervalsOf (cuts e) := by
      rw [hc]
      exact hivInt
    have hloMem : iv.1 ∈ cuts e := mem_intervalsOf_lo_mem hivInt'
    have hcomparisons : ∀ t ∈ heights e,
        (h < t ↔ iv.1 < t) ∧ (t ≤ h ↔ t ≤ iv.1) := by
      intro t ht
      have htCuts : t ∈ cuts e := mem_cuts.mpr (Or.inr ht)
      by_cases hlt : iv.1 < t
      · obtain ⟨hi, hhi, hle⟩ :=
          mem_intervalsOf_successor hsorted hivInt' htCuts hlt
        have hh : h < hi := hspan.2 hi hhi
        omega
      · have hlo : iv.1 ≤ h := hspan.1
        omega
    refine ⟨iv, List.mem_filter.mpr ⟨hivInt', ?_⟩, hspan⟩
    rw [← hconst iv.1 hcomparisons]
    exact hp

/-- **Lint soundness and completeness (classical escape hatch).**
    The lint reports the classical-only escape hatch open at height
    `h` on `chain` iff classical keys alone satisfy the policy there,
    taking "classical keys" to be every classical scheme the policy
    names (the strongest classical-only witness). -/
theorem lint_classical_iff (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintClassical e chain, InSpan h iv)
      ↔ eval e (classicalWitness e) ⟨chain, h⟩ = true := by
  unfold lintClassical
  exact exists_span_filter_intervals
    (p := fun lo => eval e (classicalWitness e) ⟨chain, lo⟩)
    (fun lo hcomp => eval_height_congr e hcomp)

/-- Strong form: the escape hatch is open at `h` iff *some* witness
    consisting only of classical scheme ids authorizes at `h`.
    (Monotonicity plus the fact that unnamed schemes are irrelevant.) -/
theorem lint_classical_iff_exists_classical (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintClassical e chain, InSpan h iv)
      ↔ ∃ witness : List Nat,
          (∀ s ∈ witness, isClassical s = true)
            ∧ eval e witness ⟨chain, h⟩ = true := by
  rw [lint_classical_iff]
  constructor
  · intro hev
    refine ⟨classicalWitness e, ?_, hev⟩
    intro s hs
    exact (List.mem_filter.mp hs).2
  · intro hm
    obtain ⟨witness, hclass, hev⟩ := hm
    apply eval_mono e _ hev
    intro s hsSchemes hsWitness
    exact List.mem_filter.mpr ⟨hsSchemes, hclass s hsWitness⟩

/-- **Lint soundness and completeness (PQ liveness gap).**
    The lint reports a PQ liveness gap at height `h` on `chain` iff
    post-quantum keys alone cannot satisfy the policy there. -/
theorem lint_pq_unreachable_iff (e : Expr) (chain h : Nat) :
    (∃ iv ∈ lintPqUnreachable e chain, InSpan h iv)
      ↔ eval e (pqWitness e) ⟨chain, h⟩ = false := by
  have hiff := exists_span_filter_intervals
    (e := e) (p := fun lo => !eval e (pqWitness e) ⟨chain, lo⟩) (h := h)
    (fun lo hcomp => by
      rw [eval_height_congr e hcomp])
  unfold lintPqUnreachable
  rw [hiff]
  cases hev : eval e (pqWitness e) ⟨chain, h⟩ <;> simp

/-- The lint on policy *bytes*: decode first, then lint.  For canonical
    bytes this is `lintClassical` of the decoded policy. -/
theorem lintClassical_encode {e : Expr} (h : PolicyWF e) (chain : Nat) :
    (match decode (encodePolicy e) with
     | some e' => lintClassical e' chain
     | none => []) = lintClassical e chain := by
  rw [decode_encode h]

end BitSol
