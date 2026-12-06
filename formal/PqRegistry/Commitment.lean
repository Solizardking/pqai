import PqRegistry.Scheme

/-!
# Merkle commitment

Mirrors `clawd-pq-key-registry-interface/src/commitment.rs`.

```text
leaf   = SHA256("clawd-pqkr-v1:leaf" || scheme_id:u16 || pk_len:u32 || pk)
node   = SHA256("clawd-pqkr-v1:node" || left || right)
root   = binary tree over leaves sorted by scheme id; odd last node carried up
commit = SHA256("clawd-pqkr-v1:root" || authority:32 || key_count:u8 || root)
```
The on-chain program never sees keys and does not check any of this; it
stores whatever 32-byte commitment the authority sends.
-/

namespace PqRegistry

def tag (s : String) : Bytes := s.toUTF8.toList

def leafHash (scheme : Nat) (pk : Bytes) : Bytes :=
  sha256 [tag "clawd-pqkr-v1:leaf", leBytes 2 scheme, leBytes 4 pk.length, pk]

def nodeHash (l r : Bytes) : Bytes := sha256 [tag "clawd-pqkr-v1:node", l, r]

def nextLevel : List Bytes → List Bytes
  | l :: r :: t => nodeHash l r :: nextLevel t
  | t => t

/-- Root of a non-empty leaf list (fuel = number of leaves suffices). -/
def merkleRoot (leaves : List Bytes) : Bytes :=
  let rec go : Nat → List Bytes → Bytes
    | _, [] => []
    | _, [x] => x
    | 0, x :: _ => x
    | fuel + 1, l => go fuel (nextLevel l)
  go leaves.length leaves

/-- `commitment_from_root`. -/
def commitmentFromRoot (authority : Bytes) (keyCount : Nat) (root : Bytes) : Bytes :=
  sha256 [tag "clawd-pqkr-v1:root", authority, [UInt8.ofNat keyCount], root]

/-- `authority_commitment` over keys already sorted by scheme id. -/
def authorityCommitment (authority : Bytes) (keys : List (Nat × Bytes)) : Bytes :=
  commitmentFromRoot authority keys.length (merkleRoot (keys.map fun (s, pk) => leafHash s pk))

end PqRegistry
