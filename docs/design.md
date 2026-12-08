# Design

This is a **Solana account/program research design**, not a Bitcoin BIP and not
an adopted Solana upgrade. Nothing here makes an existing account quantum-safe.

## Problem

If a wallet's classical key must be retired, its owner needs a way to move to
new cryptography, keep a recovery path, and check what the program actually
enforces. The registry in this repository is a first building block: it
stores a commitment to post-quantum keys. It does not verify PQ signatures.

## Principles

1. **Explicit, versioned policies.** An authorization policy names its schemes,
   its encoding version and how many signatures it needs.
2. **Say what is required.** Distinguish a PQ-only path, a hybrid path that
   requires **both** a classical and a PQ signature, and a classical
   transition path where **either** suffices, with defined disabling rules.
3. **Recovery before retirement.** A path should not be retired until recovery
   is usable.
4. **Check the whole journey.** Valid authorization, state transition, and the
   effect on the destination account. Publish failing cases too.

## What exists

| Piece | Location | Does | Does not |
|---|---|---|---|
| Registry program | `registry/clawd-pq-key-registry-program` | Stores a 120-byte record at PDA `["pq-key-registry", authority]`; Register/Replace/Remove, authorized by the classical authority signature, with a refundable deposit | Verify PQ signatures |
| Interface crate | `registry/clawd-pq-key-registry-interface` | Wire formats, SHA-256 Merkle root over `(scheme_id, pk)` leaves, authority-bound commitment, inclusion proofs | Run on chain beyond what the program calls |
| Signatures | `signatures/` | Host-side SLH-DSA, Falcon (FN-DSA) and ML-DSA wrappers; key derivation from the Ed25519 seed | Act as an on-chain verifier |
| Lean model | `formal/` | Models the registry and its encodings | Prove anything about deployed bytes |
| Vectors | `vectors/` | Shared Rust/Python/Lean test vectors | Cover signature verification cost |

Commitment details (from `docs/POST-QUANTUM-PLAN.md`): a commitment holds up to
8 keys, at most one per scheme; it binds the authority so it cannot be replayed
under another address.

## Boundaries

- Application-level PQ authorization cannot replace Solana's native Ed25519
  transactions or validator cryptography by itself.
- A compromised program upgrade authority, or an alternate classical spending
  path, can undo the intended protection.
- SLH-DSA-128s signatures are 7,856 bytes; the plan records a 4,096-byte
  transaction limit for v1, so they do not fit. Pin the transaction format and
  cluster before drawing any runtime conclusion.
- P-521 is classical ECC, not post-quantum. SHRINCS is a draft with
  nonstandard parameters, not itself NIST-standardized.

## Open questions

Tracked as issues: policy definition (#1), PQSB comparison (#2), runtime
verification (#3), recovery (#4), open Lean goals (#5). See [roadmap](roadmap.md).
