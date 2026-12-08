import PqRegistry.Record
import PqRegistry.Instruction

/-!
# Transition model of `clawd-pq-key-registry-program`

Mirrors `clawd-pq-key-registry-program/src/processor.rs` (`process`, `load`).

Abstractions (assumptions, not proved here):
* `Env.derive a` is the record PDA `find_program_address(["pq-key-registry", a], program_id)`.
  The runtime's PDA derivation (SHA-256 + off-curve check) is not modelled; the
  theorems that need it take `derive a ≠ a` (a PDA is off-curve, so it is never
  the address of an Ed25519 signer) as a hypothesis.
* `Env.rentMin` is the cluster's `Rent::minimum_balance`; `Env.slot` is `Clock::slot`.
* `State.records a` is the decoded record stored at `derive a`, `none` when that
  account is not owned by the program. The program only ever writes
  `encode r` (exactly `RECORD_LEN` bytes) there.
* System-program CPIs (`create_account`, `transfer`, `allocate`, `assign`) are
  modelled by their effect on lamports. The record PDA's data is empty and
  system-owned whenever `records a = none`.
* Lamports are `Nat`; the runtime's u64 overflow checks are not modelled.
-/

namespace PqRegistry

structure Env where
  derive : Bytes → Bytes
  rentMin : Nat → Nat
  slot : Nat

structure State where
  /-- owner ↦ record stored at `derive owner`. -/
  records : Bytes → Option Record
  /-- account address ↦ lamports. -/
  lamports : Bytes → Nat

/-- The accounts and flags an instruction arrives with. -/
structure Call where
  /-- account 0 -/
  authority : Bytes
  authoritySigned : Bool
  authorityWritable : Bool
  /-- account 1 -/
  recordAddr : Bytes
  recordWritable : Bool
  /-- account 2 is the system program (`Register` only). -/
  systemProgram : Bool

def update {β : Type} (f : Bytes → β) (k : Bytes) (v : β) : Bytes → β :=
  fun x => if x = k then v else f x

/-- Lamports after moving `amt` from `src` to `dst` (requires `src ≠ dst`). -/
def move (l : Bytes → Nat) (src dst : Bytes) (amt : Nat) : Bytes → Nat :=
  fun x => if x = src then l src - amt else if x = dst then l dst + amt else l x

/-- `load`: the record must exist (program-owned) and name the authority. -/
def load (s : State) (a : Bytes) : Except Err Record :=
  match s.records a with
  | none => .error .notRegistered
  | some r => if r.authority = a then .ok r else .error .authorityMismatch

def stepRegister (env : Env) (s : State) (c : Call) (com : Bytes) (sch : List Nat) :
    Except Err State :=
  let a := c.authority
  let p := c.recordAddr
  if c.systemProgram = false then .error .incorrectProgramId
  else if (s.records a).isSome then .error .alreadyRegistered
  else if c.authorityWritable = false then .error .invalidAccountData
  else
    let deposit := env.rentMin RECORD_LEN
    match validateSchemes sch with
    | .error e => .error e
    | .ok () =>
      let bal := s.lamports p
      -- `bal = 0`: create_account(deposit); else top up `deposit.saturating_sub(bal)`.
      let topUp := if bal = 0 then deposit else deposit - bal
      if s.lamports a < topUp then .error .insufficientDeposit
      else .ok {
        records := update s.records a (some
          { authority := a, commitment := com, schemes := sch, deposit,
            registeredSlot := env.slot, updatedSlot := env.slot })
        lamports := move s.lamports a p topUp }

def stepReplace (env : Env) (s : State) (c : Call) (com : Bytes) (sch : List Nat) :
    Except Err State :=
  match load s c.authority with
  | .error e => .error e
  | .ok r =>
    match validateSchemes sch with
    | .error e => .error e
    | .ok () =>
      let r' : Record := { r with commitment := com, schemes := sch, updatedSlot := env.slot }
      .ok { s with records := update s.records c.authority (some r') }

def stepRemove (s : State) (c : Call) : Except Err State :=
  match load s c.authority with
  | .error e => .error e
  | .ok _ =>
    if c.authorityWritable = false then .error .invalidAccountData
    else
      let a := c.authority
      let p := c.recordAddr
      .ok { records := update s.records a none
            lamports := fun x => if x = a then s.lamports a + s.lamports p
                                 else if x = p then 0 else s.lamports x }

/-- `processor::process` after `RegistryInstruction::unpack`. -/
def step (env : Env) (s : State) (c : Call) (ix : Ix) : Except Err State :=
  if c.authoritySigned = false then .error .missingAuthoritySignature
  else if c.recordAddr ≠ env.derive c.authority then .error .wrongRecordAddress
  else if c.recordWritable = false then .error .invalidAccountData
  else match ix with
    | .register com sch => stepRegister env s c com sch
    | .replace com sch => stepReplace env s c com sch
    | .remove => stepRemove s c

end PqRegistry
