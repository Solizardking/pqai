import PqRegistry.Record
import PqRegistry.Instruction

/-!
# Serialization properties of the 120-byte record and instruction data
-/

namespace PqRegistry

theorem leBytes_length (w n : Nat) : (leBytes w n).length = w := by
  simp [leBytes]

theorem flatMap_leBytes_length (l : List Nat) :
    (l.flatMap (leBytes 2)).length = 2 * l.length := by
  induction l with
  | nil => rfl
  | cons x t ih => simp [List.flatMap_cons, leBytes_length, ih]; omega

theorem validateSchemes_length {l : List Nat} (h : validSchemes l = true) :
    0 < l.length ∧ l.length ≤ MAX_KEYS := by
  unfold validSchemes validateSchemes at h
  by_cases h1 : l.isEmpty
  · simp [h1, Except.isOk, Except.toBool] at h
  by_cases h2 : l.length > MAX_KEYS
  · simp [h1, h2, Except.isOk, Except.toBool] at h
  constructor
  · cases l with
    | nil => simp at h1
    | cons => simp
  · omega

/-- The record a well-formed `RegistryRecord` packs to is exactly 120 bytes. -/
theorem encode_length {r : Record} (h : r.WF) : (encode r).length = RECORD_LEN := by
  obtain ⟨ha, hc, hs, -⟩ := h
  have hl := validateSchemes_length hs
  unfold encode
  simp only [List.length_append, flatMap_leBytes_length, leBytes_length, zeros,
    List.length_replicate, ha, hc, DISC, List.length_cons, List.length_nil]
  unfold RECORD_LEN
  unfold MAX_KEYS at *
  omega

/-- Anything `decode` accepts is exactly 120 bytes long. -/
theorem decode_length {b : Bytes} {r : Record} (h : decode b = some r) :
    b.length = RECORD_LEN := by
  unfold decode at h
  by_cases hl : b.length ≠ RECORD_LEN
  · simp [hl] at h
  · simpa using hl

theorem leBytes_succ (w n : Nat) :
    leBytes (w + 1) n = UInt8.ofNat (n % 256) :: leBytes w (n / 256) := by
  simp only [leBytes, List.range_succ_eq_map, List.map_cons, List.map_map]
  congr 1
  · simp
  · apply List.map_congr_left
    intro i _
    simp only [Function.comp, Nat.pow_succ, Nat.div_div_eq_div_mul]
    rw [Nat.mul_comm]

/-- Little-endian round trip. -/
theorem readLe_leBytes (w n : Nat) (h : n < 256 ^ w) : readLe (leBytes w n) = n := by
  induction w generalizing n with
  | zero => simp [leBytes, readLe]; simp at h; omega
  | succ w ih =>
    rw [leBytes_succ, readLe, ih (n / 256) (by rw [Nat.pow_succ] at h; omega)]
    simp
    omega

theorem readLe_lt (l : Bytes) : readLe l < 256 ^ l.length := by
  induction l with
  | nil => simp [readLe]
  | cons b t ih =>
    have := b.toNat_lt
    simp only [readLe, List.length_cons, Nat.pow_succ]
    omega

theorem leBytes_readLe (l : Bytes) : leBytes l.length (readLe l) = l := by
  induction l with
  | nil => simp [leBytes]
  | cons b t ih =>
    have := b.toNat_lt
    rw [List.length_cons, leBytes_succ, readLe]
    have h1 : (b.toNat + 256 * readLe t) % 256 = b.toNat := by omega
    have h2 : (b.toNat + 256 * readLe t) / 256 = readLe t := by omega
    rw [h1, h2, ih, UInt8.ofNat_toNat]

/-! ## Slices -/

theorem slice_length (b : Bytes) (o n : Nat) (h : o + n ≤ b.length) : (slice b o n).length = n := by
  simp [slice]; omega

theorem slice_append_right (A B : Bytes) (o n : Nat) (h : A.length ≤ o) :
    slice (A ++ B) o n = slice B (o - A.length) n := by
  simp [slice, List.drop_append, List.drop_eq_nil_of_le h]

theorem slice_append_left (A B : Bytes) (o n : Nat) (h : o + n ≤ A.length) :
    slice (A ++ B) o n = slice A o n := by
  simp only [slice, List.drop_append]
  rw [List.take_append_of_le_length (by simp; omega)]

theorem slice_whole (A B : Bytes) : slice (A ++ B) 0 A.length = A := by
  simp [slice]

theorem slice_slice (b : Bytes) (o m o' n : Nat) (h : o' + n ≤ m) :
    slice (slice b o m) o' n = slice b (o + o') n := by
  simp only [slice, List.drop_take, List.drop_drop, List.take_take]
  congr 1; omega

theorem slice_add (b : Bytes) (o n m : Nat) :
    slice b o n ++ slice b (o + n) m = slice b o (n + m) := by
  simp only [slice]
  rw [List.take_add, List.drop_drop]

theorem slice_all (b : Bytes) : slice b 0 b.length = b := by simp [slice]

theorem slice_mid (A X C : Bytes) (o n : Nat) (ho : A.length = o) (hn : X.length = n) :
    slice (A ++ X ++ C) o n = X := by
  subst ho hn
  rw [slice_append_left _ _ _ _ (by simp), slice_append_right _ _ _ _ (Nat.le_refl _), Nat.sub_self]
  simp [slice]

theorem slice_two (b : Bytes) (o : Nat) (h : o + 2 ≤ b.length) : slice b o 2 = [b[o]!, b[o + 1]!] := by
  induction o generalizing b with
  | zero =>
    match b, h with
    | x :: y :: _, _ => simp [slice]
  | succ o ih =>
    match b, h with
    | x :: b', h =>
      simp only [List.length_cons] at h
      have := ih b' (by omega)
      simp only [slice, List.drop_succ_cons] at this ⊢
      rw [this]
      simp

theorem eq_zeros_of_any (l : Bytes) (h : ¬ (l.any (· ≠ 0) = true)) : l = zeros l.length := by
  simp only [zeros, List.eq_replicate_iff, true_and]
  intro x hx
  simp only [List.any_eq_true, ne_eq, decide_eq_true_eq, not_exists, not_and, Decidable.not_not] at h
  exact h x hx

/-! ## Scheme ids: 2-byte chunks -/

theorem slice_flatMap (l : List Nat) (T : Bytes) (i : Nat) (hi : i < l.length) :
    slice (l.flatMap (leBytes 2) ++ T) (2 * i) 2 = leBytes 2 l[i] := by
  induction l generalizing i with
  | nil => simp at hi
  | cons x t ih =>
    simp only [List.flatMap_cons, List.append_assoc]
    cases i with
    | zero =>
      rw [slice_append_left _ _ _ _ (by simp [leBytes_length])]
      simp only [slice, Nat.mul_zero, List.drop_zero]
      exact List.take_of_length_le (by simp [leBytes_length])
    | succ i =>
      rw [slice_append_right _ _ _ _ (by simp [leBytes_length]; omega), leBytes_length]
      have : 2 * (i + 1) - 2 = 2 * i := by omega
      rw [this, ih i (by simp at hi; omega)]
      simp

theorem chunks (n : Nat) (L : Bytes) (h : L.length = 2 * n) :
    ((List.range n).map fun i => readLe (slice L (2 * i) 2)).flatMap (leBytes 2) = L := by
  induction n generalizing L with
  | zero => simp at h; simp [h]
  | succ n ih =>
    match L, h with
    | x :: y :: L', h =>
      simp only [List.length_cons] at h
      rw [List.range_succ_eq_map, List.map_cons, List.map_map, List.flatMap_cons]
      have e0 : slice (x :: y :: L') (2 * 0) 2 = [x, y] := by simp [slice]
      have e1 : leBytes 2 (readLe [x, y]) = [x, y] := leBytes_readLe [x, y]
      rw [e0, e1]
      have : ((List.range n).map ((fun i => readLe (slice (x :: y :: L') (2 * i) 2)) ∘ Nat.succ)) =
          (List.range n).map fun i => readLe (slice L' (2 * i) 2) := by
        apply List.map_congr_left
        intro i _
        simp only [Function.comp, slice]
        rw [show 2 * (i + 1) = 2 * i + 2 by omega]
        simp
      rw [this, ih L' (by omega)]
      simp



/-- Reading the scheme ids back from their 2-byte encodings. -/
theorem readLe_chunks (l : List Nat) (hl : ∀ x ∈ l, x < 2 ^ 16) :
    (List.range l.length).map (fun i => readLe (((l.flatMap (leBytes 2)).drop (2 * i)).take 2)) = l := by
  apply List.ext_getElem (by simp)
  intro i h1 h2
  simp only [List.getElem_map, List.getElem_range]
  have e := slice_flatMap l [] i h2
  simp only [List.append_nil, slice] at e
  rw [e, readLe_leBytes _ _ (by simpa using hl _ (List.getElem_mem h2))]

set_option linter.unusedSimpArgs false in
/-- Round trip: decoding the packed bytes of a well-formed record gives the
record back (`RegistryRecord::unpack(pack(r)) == r`). -/
theorem decode_encode {r : Record} (h : r.WF) : decode (encode r) = some r := by
  have hlen := encode_length h
  obtain ⟨ha, hc, hv, hsb, hd, hr, hu⟩ := h
  obtain ⟨hk0, hk8⟩ := validateSchemes_length hv
  unfold MAX_KEYS at hk8
  generalize hk : r.schemes.length = k at hk0 hk8
  have lD : DISC.length = 8 := rfl
  have hE : encode r = DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot := by
    simp only [encode, MAX_KEYS, hk]
  have E : ∀ (A X C : Bytes), encode r = A ++ X ++ C → ∀ o n, A.length = o → X.length = n →
      slice (encode r) o n = X := fun A X C e o n ho hn => by rw [e]; exact slice_mid A X C o n ho hn
  have sD : slice (encode r) 0 8 = DISC :=
    E [] (DISC) ([VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 0 8
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sVK : slice (encode r) 8 2 = [VERSION, UInt8.ofNat k] :=
    E (DISC) ([VERSION, UInt8.ofNat k]) (zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 8 2
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sR : slice (encode r) 10 6 = zeros 6 :=
    E (DISC ++ [VERSION, UInt8.ofNat k]) (zeros 6) (r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 10 6
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sA : slice (encode r) 16 32 = r.authority :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6) (r.authority) (r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 16 32
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sC : slice (encode r) 48 32 = r.commitment :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority) (r.commitment) (r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 48 32
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sP : slice (encode r) (80 + 2 * k) (16 - 2 * k) = zeros (2 * (8 - k)) :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2)) (zeros (2 * (8 - k))) (leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) (80 + 2 * k) (16 - 2 * k)
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sDep : slice (encode r) 96 8 = leBytes 8 r.deposit :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k))) (leBytes 8 r.deposit) (leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 96 8
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sReg : slice (encode r) 104 8 = leBytes 8 r.registeredSlot :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit) (leBytes 8 r.registeredSlot) (leBytes 8 r.updatedSlot) (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 104 8
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have sUpd : slice (encode r) 112 8 = leBytes 8 r.updatedSlot :=
    E (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment ++ r.schemes.flatMap (leBytes 2) ++ zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot) (leBytes 8 r.updatedSlot) [] (by rw [hE]; try simp only [List.append_assoc, List.nil_append, List.append_nil]) 112 8
      (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega) (by simp only [List.length_append, List.length_nil, lD, zeros, List.length_replicate, ha, hc, flatMap_leBytes_length, hk, leBytes_length, List.length_cons] <;> omega)
  have pre80 : (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment).length = 80 := by
    simp [lD, zeros, ha, hc]
  have sS : ∀ i (hi : i < r.schemes.length), slice (encode r) (80 + 2 * i) 2 = leBytes 2 r.schemes[i] := by
    intro i hi
    have e : encode r = (DISC ++ [VERSION, UInt8.ofNat k] ++ zeros 6 ++ r.authority ++ r.commitment) ++
        (r.schemes.flatMap (leBytes 2) ++ (zeros (2 * (8 - k)) ++ leBytes 8 r.deposit ++
          leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot)) := by
      rw [hE]; try simp only [List.append_assoc]
    rw [e, slice_append_right _ _ _ _ (by rw [pre80]; omega), pre80, show 80 + 2 * i - 80 = 2 * i by omega]
    exact slice_flatMap _ _ _ hi
  have hS : (List.range k).map (fun i => readLe (slice (encode r) (80 + 2 * i) 2)) = r.schemes := by
    apply List.ext_getElem (by simp [hk])
    intro i h1 h2
    simp only [List.getElem_map, List.getElem_range]
    have := hsb _ (List.getElem_mem h2)
    rw [sS i h2, readLe_leBytes _ _ (by simpa using this)]
  have h89 := sVK
  rw [slice_two _ _ (by rw [hlen]; decide)] at h89
  simp only [List.cons.injEq, and_true] at h89
  obtain ⟨h8, h9⟩ := h89
  have h9' : (encode r)[9]!.toNat = k := by
    rw [h9]; simp; omega
  have b64 : ∀ x, x < 2 ^ 64 → readLe (leBytes 8 x) = x := fun x hx => readLe_leBytes 8 x (by simpa using hx)
  unfold decode
  simp only [hlen, ne_eq, not_true_eq_false, ite_false, sD, h8, h9', hS, sR, sA, sC, sP, sDep, sReg, sUpd,
    b64 _ hd, b64 _ hr, b64 _ hu, hv, zeros]
  simp only [MAX_KEYS]
  simp [List.any_replicate]
  omega

/-- Canonical encoding: `unpack` accepts only the bytes `pack` produces, so
there is exactly one byte string per record (reserved/padding bytes are
zero, no trailing data). -/
theorem encode_decode {b : Bytes} {r : Record} (h : decode b = some r) : encode r = b := by
  have hl := decode_length h
  unfold RECORD_LEN at hl
  unfold decode at h
  simp only at h
  split at h; · simp at h
  split at h; · simp at h
  rename_i hd
  split at h; · simp at h
  rename_i hv
  split at h; · simp at h
  rename_i hn
  split at h; · simp at h
  rename_i hres
  split at h; · simp at h
  rename_i hpad
  split at h; · simp at h
  injection h with h; subst h
  simp only [MAX_KEYS] at hn
  generalize hk : b[9]!.toNat = n at *
  simp only [encode, List.length_map, List.length_range, MAX_KEYS]
  -- scheme ids
  have hs : ((List.range n).map fun i => readLe (slice b (80 + 2 * i) 2)).flatMap (leBytes 2) =
      slice b 80 (2 * n) := by
    rw [← chunks n (slice b 80 (2 * n)) (slice_length _ _ _ (by omega))]
    congr 1
    apply List.map_congr_left
    intro i hi
    simp only [List.mem_range] at hi
    rw [slice_slice _ _ _ _ _ (by omega)]
  have h8 : ∀ o, o + 8 ≤ 120 → leBytes 8 (readLe (slice b o 8)) = slice b o 8 := fun o ho => by
    have := leBytes_readLe (slice b o 8)
    rwa [slice_length _ _ _ (by omega)] at this
  have hdisc : DISC = slice b 0 8 := (by simpa using hd : slice b 0 8 = DISC).symm
  have hvn : [VERSION, UInt8.ofNat n] = slice b 8 2 := by
    rw [slice_two _ _ (by omega)]
    simp only [ne_eq, Decidable.not_not] at hv
    rw [hv, ← hk, UInt8.ofNat_toNat]
  have hz6 : zeros 6 = slice b 10 6 := by
    have := eq_zeros_of_any _ hres
    rw [slice_length _ _ _ (by omega)] at this
    exact this.symm
  have hzp : zeros (2 * (8 - n)) = slice b (80 + 2 * n) (16 - 2 * n) := by
    have := eq_zeros_of_any _ hpad
    rw [slice_length _ _ _ (by omega)] at this
    rw [show 2 * (8 - n) = 16 - 2 * n by omega]
    exact this.symm
  rw [hs, h8 96 (by omega), h8 104 (by omega), h8 112 (by omega), hdisc, hvn, hz6, hzp]
  rw [slice_add b 0 8 2, slice_add b 0 (8 + 2) 6, slice_add b 0 (8 + 2 + 6) 32,
    slice_add b 0 (8 + 2 + 6 + 32) 32, slice_add b 0 (8 + 2 + 6 + 32 + 32) (2 * n)]
  have e := fun (o n p m : Nat) (hp : p = o + n) => (hp ▸ slice_add b o n m :
    slice b o n ++ slice b p m = slice b o (n + m))
  rw [e 0 (8 + 2 + 6 + 32 + 32 + 2 * n) (80 + 2 * n) (16 - 2 * n) (by omega),
    e 0 (8 + 2 + 6 + 32 + 32 + 2 * n + (16 - 2 * n)) 96 8 (by omega),
    e 0 (8 + 2 + 6 + 32 + 32 + 2 * n + (16 - 2 * n) + 8) 104 8 (by omega),
    e 0 (8 + 2 + 6 + 32 + 32 + 2 * n + (16 - 2 * n) + 8 + 8) 112 8 (by omega),
    show 8 + 2 + 6 + 32 + 32 + 2 * n + (16 - 2 * n) + 8 + 8 + 8 = b.length by omega, slice_all]

/-- Decoded records are well formed. -/
theorem decode_wf {b : Bytes} {r : Record} (h : decode b = some r) : r.WF := by
  have hl := decode_length h
  unfold RECORD_LEN at hl
  unfold decode at h
  simp only at h
  split at h; · simp at h
  split at h; · simp at h
  split at h; · simp at h
  split at h; · simp at h
  split at h; · simp at h
  split at h; · simp at h
  split at h; · simp at h
  rename_i h7
  injection h with h; subst h
  have b8 : ∀ o, o + 8 ≤ 120 → readLe (slice b o 8) < 2 ^ 64 := fun o ho => by
    have := readLe_lt (slice b o 8)
    rwa [slice_length _ _ _ (by omega)] at this
  refine ⟨slice_length _ _ _ (by omega), slice_length _ _ _ (by omega), ?_, ?_,
    b8 96 (by omega), b8 104 (by omega), b8 112 (by omega)⟩
  · simpa using h7
  · intro x hx
    simp only [List.mem_map, List.mem_range] at hx
    obtain ⟨i, hi, rfl⟩ := hx
    have := readLe_lt (slice b (80 + 2 * i) 2)
    rename_i hn _ _
    simp only [MAX_KEYS] at hn
    rw [slice_length _ _ _ (by omega)] at this
    simpa using this

/-- Instruction round trip (`RegistryInstruction::unpack(pack(ix)) == ix`)
for 32-byte commitments and 16-bit scheme ids. -/
theorem unpack_pack {ix : Ix} {d : Bytes} (h : ix.pack = .ok d)
    (hc : ∀ c s, (ix = .register c s ∨ ix = .replace c s) →
      c.length = 32 ∧ ∀ x ∈ s, x < 2 ^ 16) :
    unpack d = .ok ix := by
  cases ix with
  | remove =>
    simp only [Ix.pack, Except.ok.injEq] at h
    subst h; rfl
  | register c s | replace c s =>
    obtain ⟨hcl, hs⟩ := hc c s (by simp)
    -- `Ix.pack` unfolds to the (private) `body`
    first
    | have hb : Ix.pack (.register c s) = (match validateSchemes s with
          | .error e => .error e
          | .ok () => .ok ([TAG_REGISTER] ++ c ++ [UInt8.ofNat s.length] ++ s.flatMap (leBytes 2))) := rfl
      rw [hb] at h
    | have hb : Ix.pack (.replace c s) = (match validateSchemes s with
          | .error e => .error e
          | .ok () => .ok ([TAG_REPLACE] ++ c ++ [UInt8.ofNat s.length] ++ s.flatMap (leBytes 2))) := rfl
      rw [hb] at h
    split at h; · simp at h
    rename_i hv
    simp only [Except.ok.injEq] at h
    subst h
    obtain ⟨hk0, hk8⟩ := validateSchemes_length (show validSchemes s = true by simp [validSchemes, hv]; rfl)
    unfold MAX_KEYS at hk8
    have hn : (UInt8.ofNat s.length).toNat = s.length := by simp; omega
    have hch := readLe_chunks s hs
    have hsl := flatMap_leBytes_length s
    generalize s.flatMap (leBytes 2) = sb at hch hsl ⊢
    have hrest : ∀ t : UInt8, [t] ++ c ++ [UInt8.ofNat s.length] ++ sb = t :: (c ++ UInt8.ofNat s.length :: sb) := by
      intro t; simp
    have hlen : ¬ (c ++ UInt8.ofNat s.length :: sb).length < 33 := by simp [hcl, hsl]; omega
    have htake : (c ++ UInt8.ofNat s.length :: sb).take 32 = c := List.take_left' hcl
    have h32 : (c ++ UInt8.ofNat s.length :: sb)[32]! = UInt8.ofNat s.length := by
      simp [hcl]
    have hdrop : (c ++ UInt8.ofNat s.length :: sb).drop 33 = sb := by
      simp [List.drop_append, hcl]
    unfold unpack
    rw [hrest]
    simp only [hlen, htake, h32, hdrop, hn, hsl, hch, hv, ite_false, ne_eq, not_true_eq_false]
    simp [TAG_REMOVE, TAG_REGISTER, TAG_REPLACE]

end PqRegistry
