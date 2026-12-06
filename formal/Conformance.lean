import PqRegistry
import Lean.Data.Json

/-!
# Conformance runner

`lake exe conformance <vectors/pq-key-registry-v1.json>` runs every vector
case through the Lean model (SHA-256 commitment, record encode/decode,
instruction pack/unpack, invalid-data rejection), prints the values the
model computed as JSON on stdout, and exits 1 if any differs from the file.
`clawd-pq-key-registry-interface/tests/lean_conformance.rs` compares that
output with what the Rust code computes.
-/

open PqRegistry Lean

def getStr (j : Json) (k : String) : Except String String := j.getObjValAs? String k
def getNat (j : Json) (k : String) : Except String Nat := j.getObjValAs? Nat k
def hexE (s : String) : Except String Bytes :=
  match ofHex s with
  | some b => .ok b
  | none => .error s!"bad hex {s}"

def ixData (ix : Ix) : String :=
  match ix.pack with
  | .ok d => toHex d
  | .error e => s!"error:{e.name}"

def unpackStr (d : Bytes) : String :=
  match unpack d with
  | .ok (.register c s) => s!"register:{toHex c}:{s}"
  | .ok (.replace c s) => s!"replace:{toHex c}:{s}"
  | .ok .remove => "remove"
  | .error e => s!"error:{e.name}"

def okIs (e : Except Err Ix) (ix : Ix) : Bool :=
  match e with
  | .ok x => decide (x = ix)
  | .error _ => false

structure Out where
  json : Json
  fails : List String

def runCase (c : Json) : Except String Out := do
  let name ← getStr c "name"
  let auth ← hexE (← getStr c "authority_hex")
  let keysJ ← c.getObjValAs? (Array Json) "keys"
  let keys ← keysJ.toList.mapM fun k => do
    pure ((← getNat k "scheme_id"), (← hexE (← getStr k "public_key_hex")))
  let leaves := keys.map fun (s, pk) => leafHash s pk
  let root := merkleRoot leaves
  let commit := commitmentFromRoot auth keys.length root
  let schemes := keys.map (·.1)
  let recJ ← c.getObjVal? "record"
  let recBytes ← hexE (← getStr recJ "bytes_hex")
  let expected : Record := {
    authority := auth, commitment := commit, schemes
    deposit := ← getNat recJ "deposit_lamports"
    registeredSlot := ← getNat recJ "registered_slot"
    updatedSlot := ← getNat recJ "updated_slot" }
  let decoded := decode recBytes
  let reg := ixData (.register commit schemes)
  let rep := ixData (.replace commit schemes)
  let rem := ixData .remove
  let leavesHex := leaves.map toHex
  let mut fails : List String := []
  let chk (ok : Bool) (what : String) (fs : List String) :=
    if ok then fs else s!"{name}: {what}" :: fs
  let expLeaves ← (← c.getObjValAs? (Array String) "leaf_hashes_hex").toList.mapM pure
  fails := chk (leavesHex == expLeaves) "leaf hashes" fails
  fails := chk (toHex root == (← getStr c "merkle_root_hex")) "merkle root" fails
  fails := chk (toHex commit == (← getStr c "commitment_hex")) "commitment" fails
  fails := chk (decoded == some expected) "record decode" fails
  fails := chk (toHex (encode expected) == toHex recBytes) "record encode" fails
  fails := chk (reg == (← getStr c "register_data_hex")) "register data" fails
  fails := chk (rep == (← getStr c "replace_data_hex")) "replace data" fails
  fails := chk (rem == (← getStr c "remove_data_hex")) "remove data" fails
  let regBytes ← hexE (← getStr c "register_data_hex")
  let repBytes ← hexE (← getStr c "replace_data_hex")
  fails := chk (okIs (unpack regBytes) (.register commit schemes)) "register unpack" fails
  fails := chk (okIs (unpack repBytes) (.replace commit schemes)) "replace unpack" fails
  fails := chk (okIs (unpack [2]) .remove) "remove unpack" fails
  return {
    json := Json.mkObj [
      ("name", name),
      ("leaf_hashes_hex", toJson leavesHex),
      ("merkle_root_hex", toHex root),
      ("commitment_hex", toHex commit),
      ("record_encode_hex", toHex (encode expected)),
      ("record_decodes", toJson (decoded == some expected)),
      ("register_data_hex", reg),
      ("replace_data_hex", rep),
      ("remove_data_hex", rem),
      ("register_unpack", unpackStr regBytes),
      ("replace_unpack", unpackStr repBytes)]
    fails }

def run (path : String) : ExceptT String IO UInt32 := do
  let txt ← IO.FS.readFile path
  let j ← liftExcept (Json.parse txt)
  let cases ← liftExcept (j.getObjValAs? (Array Json) "cases")
  let mut outs : Array Json := #[]
  let mut fails : List String := []
  for c in cases do
    let o ← liftExcept (runCase c)
    outs := outs.push o.json
    fails := fails ++ o.fails
  let inv ← liftExcept (j.getObjValAs? (Array Json) "invalid_instruction_data_hex")
  let mut invOut : Array Json := #[]
  for v in inv do
    let h ← liftExcept (getStr v "hex")
    let d ← liftExcept (hexE h)
    let r := unpackStr d
    if !r.startsWith "error:" then fails := fails ++ [s!"invalid data {h} accepted"]
    invOut := invOut.push (Json.mkObj [("hex", h), ("unpack", r)])
  let recLen ← liftExcept (getNat j "record_len")
  if recLen != RECORD_LEN then fails := fails ++ ["record_len"]
  IO.println (Json.mkObj [("cases", Json.arr outs), ("invalid", Json.arr invOut),
    ("record_len", toJson RECORD_LEN), ("failures", toJson fails)]).pretty
  for f in fails do IO.eprintln s!"MISMATCH {f}"
  return if fails.isEmpty then 0 else 1
where
  liftExcept {α} (e : Except String α) : ExceptT String IO α := ExceptT.mk (pure e)

def main (args : List String) : IO UInt32 := do
  let path := args.headD "../vectors/pq-key-registry-v1.json"
  match ← (run path).run with
  | .ok code => return code
  | .error e => IO.eprintln s!"error: {e}"; return 2
