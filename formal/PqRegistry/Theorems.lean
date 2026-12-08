import PqRegistry.Model

/-!
# Transition properties

Each theorem states one property from `docs/FORMAL-VERIFICATION.md`.
Hypotheses named `hOff` are the PDA off-curve assumption (`derive a ≠ a`);
`hClock` is clock monotonicity. A `sorry` marks a goal left for the prover.
-/

namespace PqRegistry

variable {env : Env} {s s' : State} {c : Call} {ix : Ix}

/-! ## Characterisation of successful steps (used by the proofs below) -/

def registerTopUp (env : Env) (s : State) (p : Bytes) : Nat :=
  if s.lamports p = 0 then env.rentMin RECORD_LEN else env.rentMin RECORD_LEN - s.lamports p

theorem stepRegister_ok {com sch} (h : stepRegister env s c com sch = .ok s') :
    c.systemProgram = true ∧ s.records c.authority = none ∧ c.authorityWritable = true ∧
    validateSchemes sch = .ok () ∧ registerTopUp env s c.recordAddr ≤ s.lamports c.authority ∧
    s' = { records := (update s.records c.authority (some
              { authority := c.authority, commitment := com, schemes := sch,
                deposit := env.rentMin RECORD_LEN,
                registeredSlot := env.slot, updatedSlot := env.slot }))
           lamports := (move s.lamports c.authority c.recordAddr
              (registerTopUp env s c.recordAddr)) } := by
  unfold stepRegister at h
  simp only at h
  repeat' (split at h)
  all_goals first | contradiction | skip
  all_goals
    injection h with h
    subst h
    refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩ <;> simp_all [registerTopUp] <;> omega

theorem stepReplace_ok {com sch} (h : stepReplace env s c com sch = .ok s') :
    ∃ r, s.records c.authority = some r ∧ r.authority = c.authority ∧
      validateSchemes sch = .ok () ∧
      s' = { s with records := (update s.records c.authority
               (some { r with commitment := com, schemes := sch, updatedSlot := env.slot })) } := by
  unfold stepReplace load at h
  cases hr : s.records c.authority with
  | none => simp [hr] at h
  | some r =>
    by_cases ha : r.authority = c.authority
    · cases hv : validateSchemes sch with
      | error e => simp [hr, ha, hv] at h
      | ok u =>
        simp only [hr, ha, hv, ite_true, Except.ok.injEq] at h
        exact ⟨r, rfl, ha, rfl, by rw [← h, ha]⟩
    · simp [hr, ha] at h

theorem stepRemove_ok (h : stepRemove s c = .ok s') :
    ∃ r, s.records c.authority = some r ∧ r.authority = c.authority ∧
      c.authorityWritable = true ∧
      s' = { records := (update s.records c.authority none)
             lamports := (fun x => if x = c.authority then
                 s.lamports c.authority + s.lamports c.recordAddr
               else if x = c.recordAddr then 0 else s.lamports x) } := by
  unfold stepRemove load at h
  cases hr : s.records c.authority with
  | none => simp [hr] at h
  | some r =>
    by_cases ha : r.authority = c.authority
    · by_cases hw : c.authorityWritable = false
      · simp [hr, ha, hw] at h
      · simp [hr, ha, hw] at h
        exact ⟨r, rfl, ha, by simpa using hw, h.symm⟩
    · simp [hr, ha] at h

/-- Every successful step was signed by `c.authority` and targeted its PDA. -/
theorem step_ok_preconditions (h : step env s c ix = .ok s') :
    c.authoritySigned = true ∧ c.recordAddr = env.derive c.authority ∧
    c.recordWritable = true := by
  unfold step at h
  by_cases h1 : c.authoritySigned = false
  · simp [h1] at h
  by_cases h2 : c.recordAddr ≠ env.derive c.authority
  · simp [h1, h2] at h
  by_cases h3 : c.recordWritable = false
  · simp [h1, h2, h3] at h
  simp_all

theorem step_ok_dispatch (h : step env s c ix = .ok s') :
    match ix with
    | .register com sch => stepRegister env s c com sch = .ok s'
    | .replace com sch => stepReplace env s c com sch = .ok s'
    | .remove => stepRemove s c = .ok s' := by
  obtain ⟨h1, h2, h3⟩ := step_ok_preconditions h
  unfold step at h
  simp [h1, h2, h3] at h
  cases ix <;> simpa using h

/-! ## Signature and PDA preconditions -/

/-- No instruction succeeds without the authority's Ed25519 signature. -/
theorem step_requires_signature (h : c.authoritySigned = false) :
    step env s c ix = .error .missingAuthoritySignature := by
  simp [step, h]

/-- No instruction succeeds on any record account other than the authority's PDA. -/
theorem step_requires_pda (hs : c.authoritySigned = true)
    (hp : c.recordAddr ≠ env.derive c.authority) :
    step env s c ix = .error .wrongRecordAddress := by
  simp [step, hs, hp]

/-! ## Frame: other owners are untouched -/

/-- No transition changes the record of an owner other than the signer. -/
theorem step_frame_records (h : step env s c ix = .ok s') {o : Bytes}
    (ho : o ≠ c.authority) : s'.records o = s.records o := by
  have hd := step_ok_dispatch h
  cases ix with
  | register com sch =>
    obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok hd; simp [update, ho]
  | replace com sch =>
    obtain ⟨r, -, -, -, rfl⟩ := stepReplace_ok hd; simp [update, ho]
  | remove =>
    obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok hd; simp [update, ho]

/-- Only the owner can create, modify or remove their record: any record
that changes belongs to the signer of the instruction. -/
theorem only_owner_changes_record (h : step env s c ix = .ok s') {o : Bytes}
    (hchg : s'.records o ≠ s.records o) :
    o = c.authority ∧ c.authoritySigned = true := by
  refine ⟨?_, (step_ok_preconditions h).1⟩
  by_cases ho : o = c.authority
  · exact ho
  · exact absurd (step_frame_records h ho) hchg

/-- No transition changes the lamports of any account other than the signer
and the signer's record PDA. -/
theorem step_frame_lamports (h : step env s c ix = .ok s') {x : Bytes}
    (hx : x ≠ c.authority) (hp : x ≠ c.recordAddr) :
    s'.lamports x = s.lamports x := by
  have hd := step_ok_dispatch h
  cases ix with
  | register com sch =>
    obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok hd; simp [move, hx, hp]
  | replace com sch =>
    obtain ⟨r, -, -, -, rfl⟩ := stepReplace_ok hd; rfl
  | remove =>
    obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok hd; simp [hx, hp]

/-! ## Register -/

/-- A successful `Register` creates exactly the expected record. -/
theorem register_creates {com sch} (h : step env s c (.register com sch) = .ok s') :
    s'.records c.authority = some
      { authority := c.authority, commitment := com, schemes := sch,
        deposit := env.rentMin RECORD_LEN,
        registeredSlot := env.slot, updatedSlot := env.slot } := by
  obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok (step_ok_dispatch h)
  simp [update]

/-- `Register` fails whenever the signer already has a record. -/
theorem register_fails_if_registered {com sch}
    (hr : (s.records c.authority).isSome = true) :
    ∃ e, step env s c (.register com sch) = .error e := by
  cases hs : step env s c (.register com sch) with
  | error e => exact ⟨e, rfl⟩
  | ok s' =>
    obtain ⟨-, hn, -⟩ := stepRegister_ok (step_ok_dispatch hs)
    simp [hn] at hr

/-- `Register` is not repeatable: after a successful `Register`, no further
`Register` for the same authority succeeds (whoever sends it). -/
theorem register_not_repeatable {com sch} (h : step env s c (.register com sch) = .ok s')
    {env' : Env} {c' : Call} (hc : c'.authority = c.authority) {com' sch'} :
    ∃ e, step env' s' c' (.register com' sch') = .error e := by
  apply register_fails_if_registered
  rw [hc, register_creates h]
  rfl

/-- After `Register` the record PDA holds at least the rent-exempt deposit. -/
theorem register_rent_exempt {com sch} (h : step env s c (.register com sch) = .ok s')
    (hOff : env.derive c.authority ≠ c.authority) :
    s'.lamports c.recordAddr ≥ env.rentMin RECORD_LEN := by
  obtain ⟨-, hpda, -⟩ := step_ok_preconditions h
  obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok (step_ok_dispatch h)
  have hne : c.recordAddr ≠ c.authority := by rw [hpda]; exact hOff
  simp only [move, hne, ite_false, ite_true]
  unfold registerTopUp
  split <;> omega

/-- `Register` needs the authority to afford the deposit (or the top-up of a
pre-funded PDA). -/
theorem register_requires_funds {com sch} (h : step env s c (.register com sch) = .ok s') :
    s.lamports c.authority ≥
      (if s.lamports c.recordAddr = 0 then env.rentMin RECORD_LEN
       else env.rentMin RECORD_LEN - s.lamports c.recordAddr) := by
  obtain ⟨-, -, -, -, hf, -⟩ := stepRegister_ok (step_ok_dispatch h)
  exact hf

/-! ## Replace -/

/-- `Replace` keeps `authority`, `deposit` and `registered_slot`, sets
`updated_slot` to the current slot, and moves no lamports. -/
theorem replace_preserves {com sch} (h : step env s c (.replace com sch) = .ok s') :
    ∃ r r', s.records c.authority = some r ∧ s'.records c.authority = some r' ∧
      r'.authority = r.authority ∧ r'.deposit = r.deposit ∧
      r'.registeredSlot = r.registeredSlot ∧ r'.updatedSlot = env.slot ∧
      r'.commitment = com ∧ r'.schemes = sch ∧ s'.lamports = s.lamports := by
  obtain ⟨r, hr, -, -, rfl⟩ := stepReplace_ok (step_ok_dispatch h)
  exact ⟨r, { r with commitment := com, schemes := sch, updatedSlot := env.slot }, hr,
    by simp [update], rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- With a monotonic clock, `Replace` only increases `updated_slot`. -/
theorem replace_updated_slot_monotone {com sch} (h : step env s c (.replace com sch) = .ok s')
    {r : Record} (hr : s.records c.authority = some r) (hClock : r.updatedSlot ≤ env.slot) :
    ∃ r', s'.records c.authority = some r' ∧ r.updatedSlot ≤ r'.updatedSlot ∧
      r'.registeredSlot = r.registeredSlot := by
  obtain ⟨r0, r', h0, h', -, -, hreg, hupd, -⟩ := replace_preserves h
  rw [hr] at h0
  cases h0
  exact ⟨r', h', by omega, hreg⟩

/-! ## Remove -/

/-- `Remove` deletes the record. -/
theorem remove_deletes (h : step env s c .remove = .ok s') :
    s'.records c.authority = none := by
  obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok (step_ok_dispatch h)
  simp [update]

/-- `Remove` needs an existing record owned by the signer. -/
theorem remove_requires_record (h : step env s c .remove = .ok s') :
    ∃ r, s.records c.authority = some r ∧ r.authority = c.authority := by
  obtain ⟨r, hr, ha, -⟩ := stepRemove_ok (step_ok_dispatch h)
  exact ⟨r, hr, ha⟩

/-- `Remove` transfers the record account's entire balance to the owner and
leaves the record account at 0 (balance part of the Remove refund property;
see `remove_transfers_entire_balance` for the full statement). -/
theorem remove_refunds_balance (h : step env s c .remove = .ok s')
    (hOff : env.derive c.authority ≠ c.authority) :
    s'.lamports c.authority = s.lamports c.authority + s.lamports c.recordAddr ∧
    s'.lamports c.recordAddr = 0 := by
  obtain ⟨-, hpda, -⟩ := step_ok_preconditions h
  obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok (step_ok_dispatch h)
  have hne : c.recordAddr ≠ c.authority := by rw [hpda]; exact hOff
  simp [hne]

/-- Corollary of `remove_refunds_balance`: if the record account's balance
equals the stored deposit (nobody sent it extra lamports), `Remove` refunds
exactly the deposit. In general the refund is the entire balance, which is
≥ the deposit (`remove_transfers_entire_balance`); this full-balance close is
intended behaviour. -/
theorem remove_refunds_exactly_deposit (h : step env s c .remove = .ok s')
    (hOff : env.derive c.authority ≠ c.authority) {r : Record}
    (_hr : s.records c.authority = some r) (hbal : s.lamports c.recordAddr = r.deposit) :
    s'.lamports c.authority = s.lamports c.authority + r.deposit ∧
    s'.lamports c.recordAddr = 0 := by
  rw [← hbal]
  exact remove_refunds_balance h hOff

/-! ## Conservation and invariants -/

/-- Lamports are conserved between the signer and its record PDA. -/
theorem step_conserves_lamports (h : step env s c ix = .ok s')
    (hOff : env.derive c.authority ≠ c.authority) :
    s'.lamports c.authority + s'.lamports c.recordAddr =
      s.lamports c.authority + s.lamports c.recordAddr := by
  obtain ⟨-, hpda, -⟩ := step_ok_preconditions h
  have hne : c.recordAddr ≠ c.authority := by rw [hpda]; exact hOff
  have hd := step_ok_dispatch h
  cases ix with
  | register com sch =>
    obtain ⟨-, -, -, -, hf, rfl⟩ := stepRegister_ok hd
    simp only [move, hne, ite_false, ite_true]
    omega
  | replace com sch =>
    obtain ⟨r, -, -, -, rfl⟩ := stepReplace_ok hd; rfl
  | remove =>
    obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok hd; simp [hne]

/-- Every stored record names its owner. -/
def RecordsBound (s : State) : Prop := ∀ o r, s.records o = some r → r.authority = o

theorem step_preserves_records_bound (hinv : RecordsBound s)
    (h : step env s c ix = .ok s') : RecordsBound s' := by
  have hd := step_ok_dispatch h
  intro o r' ho
  cases ix with
  | register com sch =>
    obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok hd
    simp only [update] at ho
    split at ho
    · cases ho; simp_all
    · exact hinv o r' ho
  | replace com sch =>
    obtain ⟨r, -, ha, -, rfl⟩ := stepReplace_ok hd
    simp only [update] at ho
    split at ho
    · cases ho; simp_all
    · exact hinv o r' ho
  | remove =>
    obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok hd
    simp only [update] at ho
    split at ho
    · cases ho
    · exact hinv o r' ho

/-- The record PDA of every registered owner holds at least its deposit.
Assumptions: PDA derivation is injective, and no PDA is a signer
(PDAs are off the Ed25519 curve). Only this program can debit its accounts. -/
def DepositBacked (env : Env) (s : State) : Prop :=
  ∀ o r, s.records o = some r → s.lamports (env.derive o) ≥ r.deposit

/-- **Remove refund property.** `Remove` transfers the record account's
entire balance to the owner (the record account ends at 0), and that balance
is ≥ the stored deposit, given the `DepositBacked` invariant
(`step_preserves_deposit_backed`). -/
theorem remove_transfers_entire_balance (h : step env s c .remove = .ok s')
    (hOff : env.derive c.authority ≠ c.authority) (hinv : DepositBacked env s) :
    ∃ r, s.records c.authority = some r ∧
      s'.lamports c.authority = s.lamports c.authority + s.lamports c.recordAddr ∧
      s'.lamports c.recordAddr = 0 ∧
      s.lamports c.recordAddr ≥ r.deposit := by
  obtain ⟨-, hpda, -⟩ := step_ok_preconditions h
  obtain ⟨r, hr, -⟩ := remove_requires_record h
  obtain ⟨h1, h2⟩ := remove_refunds_balance h hOff
  refine ⟨r, hr, h1, h2, ?_⟩
  rw [hpda]
  exact hinv _ r hr

theorem step_preserves_deposit_backed (hinv : DepositBacked env s)
    (hInj : ∀ a b, env.derive a = env.derive b → a = b)
    (hSigner : ∀ o, env.derive o ≠ c.authority)
    (h : step env s c ix = .ok s') : DepositBacked env s' := by
  obtain ⟨-, hpda, -⟩ := step_ok_preconditions h
  have hd := step_ok_dispatch h
  intro o r' ho
  -- every account the step touches is `c.authority` or `derive c.authority`
  have hne : env.derive o ≠ c.authority := hSigner o
  cases ix with
  | register com sch =>
    obtain ⟨-, -, -, -, -, rfl⟩ := stepRegister_ok hd
    simp only [update] at ho
    by_cases hoa : o = c.authority
    · subst hoa
      simp only [↓reduceIte, Option.some.injEq] at ho
      subst ho
      simp only [move, hpda, hne, ↓reduceIte, registerTopUp]
      split <;> omega
    · simp only [hoa, ↓reduceIte] at ho
      have hp : env.derive o ≠ c.recordAddr := by
        rw [hpda]; exact fun e => hoa (hInj _ _ e)
      simp only [move, hne, hp, ↓reduceIte]
      exact hinv o r' ho
  | replace com sch =>
    obtain ⟨r, hr, -, -, rfl⟩ := stepReplace_ok hd
    simp only [update] at ho
    by_cases hoa : o = c.authority
    · subst hoa
      simp only [↓reduceIte, Option.some.injEq] at ho
      subst ho
      exact hinv _ r hr
    · simp only [hoa, ↓reduceIte] at ho
      exact hinv o r' ho
  | remove =>
    obtain ⟨r, -, -, -, rfl⟩ := stepRemove_ok hd
    simp only [update] at ho
    by_cases hoa : o = c.authority
    · simp [hoa] at ho
    · simp only [hoa, ↓reduceIte] at ho
      have hp : env.derive o ≠ c.recordAddr := by
        rw [hpda]; exact fun e => hoa (hInj _ _ e)
      simp only [hne, hp, ↓reduceIte]
      exact hinv o r' ho

end PqRegistry
