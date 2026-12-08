import PqRegistry.Bytes

/-!
# Scheme ids and errors

Mirrors `clawd-pq-key-registry-interface/src/scheme.rs` and `src/error.rs`.
-/

namespace PqRegistry

/-- Mirrors `RegistryError` plus the two `ProgramError`s the program
returns directly (`IncorrectProgramId`, `InvalidAccountData` for a
non-writable account). -/
inductive Err where
  | noKeys | tooManyKeys | duplicateScheme | schemesNotSorted | unknownScheme
  | badKeyLength | invalidInstructionData | invalidAccountData
  | alreadyRegistered | notRegistered | missingAuthoritySignature
  | authorityMismatch | wrongRecordAddress | insufficientDeposit
  | incorrectProgramId
  deriving DecidableEq, Repr

/-- Rust `ProgramError::Custom` code (`processor::error_code`); the last
one is not a custom code. -/
def Err.name : Err → String
  | .noKeys => "NoKeys" | .tooManyKeys => "TooManyKeys"
  | .duplicateScheme => "DuplicateScheme" | .schemesNotSorted => "SchemesNotSorted"
  | .unknownScheme => "UnknownScheme" | .badKeyLength => "BadKeyLength"
  | .invalidInstructionData => "InvalidInstructionData"
  | .invalidAccountData => "InvalidAccountData"
  | .alreadyRegistered => "AlreadyRegistered" | .notRegistered => "NotRegistered"
  | .missingAuthoritySignature => "MissingAuthoritySignature"
  | .authorityMismatch => "AuthorityMismatch"
  | .wrongRecordAddress => "WrongRecordAddress"
  | .insufficientDeposit => "InsufficientDeposit"
  | .incorrectProgramId => "IncorrectProgramId"

def MAX_KEYS : Nat := 8

/-- `SchemeId::public_key_len`: FN-DSA-512, SLH-DSA-SHA2-128s,
SLH-DSA-SHAKE-128s, ML-DSA-44. Everything else (Falcon-1024, XMSS, LMS, Ax,
unknown) is not registrable. -/
def publicKeyLen : Nat → Option Nat
  | 0x0001 => some 897
  | 0x0010 => some 32
  | 0x0011 => some 32
  | 0x0020 => some 1312
  | _ => none

def registrable (s : Nat) : Bool := (publicKeyLen s).isSome

/-- Adjacent-pair check in the order Rust's `windows(2)` loop reports. -/
def checkAscending : List Nat → Except Err Unit
  | a :: b :: t =>
      if a = b then .error .duplicateScheme
      else if a > b then .error .schemesNotSorted
      else checkAscending (b :: t)
  | _ => .ok ()

/-- `commitment::validate_scheme_list`, same check order. -/
def validateSchemes (l : List Nat) : Except Err Unit :=
  if l.isEmpty then .error .noKeys
  else if l.length > MAX_KEYS then .error .tooManyKeys
  else match l.find? (fun s => !registrable s) with
    | some _ => .error .unknownScheme
    | none => checkAscending l

/-- Boolean form used in well-formedness predicates. -/
def validSchemes (l : List Nat) : Bool := (validateSchemes l).isOk

end PqRegistry
