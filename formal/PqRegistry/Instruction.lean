import PqRegistry.Scheme

/-!
# Instruction data

Mirrors `clawd-pq-key-registry-interface/src/instruction.rs`.

```text
Register / Replace = tag:u8 || commitment:32 || key_count:u8 || key_count * scheme_id:u16
Remove             = tag:u8       (tags: 0 Register, 1 Replace, 2 Remove)
```
-/

namespace PqRegistry

inductive Ix where
  | register (commitment : Bytes) (schemes : List Nat)
  | replace (commitment : Bytes) (schemes : List Nat)
  | remove
  deriving DecidableEq, Repr

def TAG_REGISTER : UInt8 := 0
def TAG_REPLACE : UInt8 := 1
def TAG_REMOVE : UInt8 := 2

private def body (tag : UInt8) (c : Bytes) (s : List Nat) : Except Err Bytes :=
  match validateSchemes s with
  | .error e => .error e
  | .ok () => .ok ([tag] ++ c ++ [UInt8.ofNat s.length] ++ s.flatMap (leBytes 2))

/-- `RegistryInstruction::pack`. -/
def Ix.pack : Ix → Except Err Bytes
  | .register c s => body TAG_REGISTER c s
  | .replace c s => body TAG_REPLACE c s
  | .remove => .ok [TAG_REMOVE]

/-- `RegistryInstruction::unpack`: rejects trailing bytes, unknown tags,
short data, and invalid scheme lists (with the scheme-list error). -/
def unpack (d : Bytes) : Except Err Ix :=
  match d with
  | [] => .error .invalidInstructionData
  | tag :: rest =>
    if tag = TAG_REMOVE then
      if rest.isEmpty then .ok .remove else .error .invalidInstructionData
    else if tag = TAG_REGISTER ∨ tag = TAG_REPLACE then
      if rest.length < 33 then .error .invalidInstructionData
      else
        let c := rest.take 32
        let n := (rest[32]!).toNat
        let ids := rest.drop 33
        if ids.length ≠ 2 * n then .error .invalidInstructionData
        else
          let s := (List.range n).map fun i => readLe ((ids.drop (2 * i)).take 2)
          match validateSchemes s with
          | .error e => .error e
          | .ok () => .ok (if tag = TAG_REGISTER then .register c s else .replace c s)
    else .error .invalidInstructionData

end PqRegistry
