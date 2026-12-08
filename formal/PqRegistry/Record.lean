import PqRegistry.Scheme

/-!
# The 120-byte registry record

Mirrors `clawd-pq-key-registry-interface/src/state.rs`.

```text
off len field
  0   8 discriminator  b"CLWDPQKR"
  8   1 version        1
  9   1 key_count      1..=8
 10   6 reserved       zero
 16  32 authority
 48  32 commitment
 80  16 schemes        8 x u16 LE, zero padded after key_count
 96   8 deposit        u64 LE
104   8 registered_slot
112   8 updated_slot
```
-/

namespace PqRegistry

def RECORD_LEN : Nat := 120
def VERSION : UInt8 := 1
/-- `b"CLWDPQKR"`. -/
def DISC : Bytes := [0x43, 0x4c, 0x57, 0x44, 0x50, 0x51, 0x4b, 0x52]

/-- `RegistryRecord`. Scheme ids and integers are `Nat`; `WF` bounds them. -/
structure Record where
  authority : Bytes
  commitment : Bytes
  schemes : List Nat
  deposit : Nat
  registeredSlot : Nat
  updatedSlot : Nat
  deriving DecidableEq, Repr

/-- Well-formed records: what `RegistryRecord::pack` accepts, with Rust's
array and integer widths made explicit. -/
def Record.WF (r : Record) : Prop :=
  r.authority.length = 32 ∧ r.commitment.length = 32 ∧
  validSchemes r.schemes = true ∧ (∀ s ∈ r.schemes, s < 2 ^ 16) ∧
  r.deposit < 2 ^ 64 ∧ r.registeredSlot < 2 ^ 64 ∧ r.updatedSlot < 2 ^ 64

/-- `RegistryRecord::pack` (on a well-formed record). -/
def encode (r : Record) : Bytes :=
  DISC ++ [VERSION, UInt8.ofNat r.schemes.length] ++ zeros 6 ++
  r.authority ++ r.commitment ++
  r.schemes.flatMap (leBytes 2) ++ zeros (2 * (MAX_KEYS - r.schemes.length)) ++
  leBytes 8 r.deposit ++ leBytes 8 r.registeredSlot ++ leBytes 8 r.updatedSlot

/-- `(b.drop o).take n` -/
def slice (b : Bytes) (o n : Nat) : Bytes := (b.drop o).take n

/-- `RegistryRecord::unpack`: rejects wrong length, discriminator, version,
key count, non-zero reserved or padding bytes, invalid scheme lists. -/
def decode (b : Bytes) : Option Record :=
  if b.length ≠ RECORD_LEN then none
  else if slice b 0 8 ≠ DISC then none
  else if b[8]! ≠ VERSION then none
  else
    let n := b[9]!.toNat
    if n = 0 ∨ n > MAX_KEYS then none
    else if (slice b 10 6).any (· ≠ 0) then none
    else
      let schemes := (List.range n).map fun i => readLe (slice b (80 + 2 * i) 2)
      if (slice b (80 + 2 * n) (16 - 2 * n)).any (· ≠ 0) then none
      else if validSchemes schemes = false then none
      else some {
        authority := slice b 16 32
        commitment := slice b 48 32
        schemes
        deposit := readLe (slice b 96 8)
        registeredSlot := readLe (slice b 104 8)
        updatedSlot := readLe (slice b 112 8) }

end PqRegistry
