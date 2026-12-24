# CLAWD SHRINCS Research: evidence matrix and design-study findings

**Status:** Research draft, 2026-12-24. Follow-up to `docs/SHRINCS-RESEARCH.md` (PR #37). Not an implementation, not a supported scheme, not an endorsement by any upstream party. Nothing here changes the deployed registry, any wire format or any signing path.

## 1. Evidence matrix

| Claim | Source | Status | Hard limit |
| --- | --- | --- | --- |
| BIP-363 is an open Draft v0.2.0, assigned 2026-12-15 | bitcoin/bips PR 2407, revision 19e39029f73ff8a1b096ec67798d8d9675955406 (dated 2026-12-18) | Read from the PR tree this session | PR head re-queried 2026-12-24 and unchanged; re-check before citing |
| Public key 48 B; stateful signature 548-4,615 B; stateless 5,777 B | Draft size table; sizes recomputed from the spec formulas | Matches | Sizes only. No compute or transaction-fit claim |
| Stateful size grows with leaf depth: about 548 + 16 x (leaf depth - 1) B while the index fits one byte, a little more beyond | Spec formulas (indicator, 16 B randomizer, index bytes, 2 B counter, 512 B chains, 16 B per path node) | Derived by hand, not run | Needs a computed table from the reference code |
| Security proof is work in progress; EUF-CMA only, conditional on correct state handling; message binding is weak (about 2^70 SHA-256 compressions for a malicious signer) | Draft, Security and Usage Risks sections | Stated by the authors | Do not rely on any unproven property |
| Comprehensive test vectors are still TODO and required to leave Draft | Draft, Reference Implementation section | Stated by the authors | No comprehensive upstream vectors, so a conformance study cannot start |
| Only implementation is a naive Python reference, non-constant-time, not for production | Same | Stated by the authors | No reviewed implementation was found in the draft or its PR tree; no wider search was made |
| Stateless half uses non-standard SLH-DSA parameters (d=5, h'=9, a=13, k=10, 2^40 budget) | Draft, Parameters | Matches | Not FIPS 205; stock SLH-DSA crates may not accept custom sets (unchecked) |

## 2. Design-study findings

### PQai
- No XMSS, WOTS+C or FXMSS code exists. The repo wraps the `slh-dsa` crate (128s set) and uses `sha2` for registry Merkle work.
- Any SHRINCS implementation would be new code: WOTS+C with constant-sum grinding, FXMSS, the 22-byte address scheme, and the stateless half with custom parameters. Vectors and implementation would belong in a separate research crate, not in `registry/` or `signatures/`.
- Scheme ids: ML-DSA-65 is `0x0102` in the official v1 registry. In the Clawd-format registry `0x0020` is ML-DSA-44 and `0x0030-0x003F` is reserved for stateful hash-based schemes. v1 ids belong to the upstream protocol, so a SHRINCS id there is an upstream decision. Assign none.

### Bunker Mode
- Slot keys derive from a 32-byte slot seed, which the extension derives from the BIP39 seed with HMAC-SHA256 and a key version. The recovery phrase restores the keys. For a stateful scheme that is the failure mode: a restore resets the index to zero and re-signs with used one-time keys.
- Requirements for any future adapter, all unmet today:
  1. After any seed restore the stateful path stays disabled for that key; use the stateless path or a new key version.
  2. The counter lives in durable, rollback-resistant hardware that profile copies and backups cannot reach. The current extension keeps all keys in one browser profile and does not qualify.
  3. The counter is persisted before a signature is released.
  4. No concurrent signing.
- The scheme stays disabled; the three-scheme policy and slot layout are unchanged.

### Crust (spec first, synthetic and non-signing)
Existing models cover consume-once over a seen-list and nonce advance on success. Neither is a strictly increasing index. Obligations to state before any Rust:
1. `sign(i)` is permitted only if `i = counter`, and the new counter is `i + 1`.
2. The counter is persisted before any signature is emitted. A crash between persist and emit burns an index; that is allowed.
3. A crash never lowers the counter. A restore may bring back any counter, so it permanently disables the stateful path.
4. Emitted indices strictly increase, so they are pairwise distinct (follows from 1-3).
5. Exhaustion fails closed to the stateless path or to refusal, never to reuse.

Crust's proposed `ShrincsState.lean` proves these for one abstract signer, with two negative controls that do reuse an index. It assumes a restore is detected; silent storage rollback and cloned signers are outside it. Such a proof shows policy logic only. It says nothing about hash security, the signature format or the hardware actually honoring rollback resistance.

### On-chain tiers
- **Commitment-only:** fits today's registry shape, since it stores a hash of the key. No verification on chain.
- **Staged signature plus on-chain verification:** SHA-256 syscall only. The draft's verification counts are 255-509 compressions (stateful) and 467-2,792 (stateless). Those counts assume a cached midstate, which the syscall does not give, and no compute-unit figure has been measured. The stateless signature (5,777 B) and the large stateful ones exceed even v1's 4,096 B limit, so staging is required. A small stateful signature may fit one legacy transaction (unbuilt, unchecked).
- A verifier-side leaf high-water mark can reject replays but cannot replace signer-side state.

## 3. Not done
No code was run against the reference implementation, and no compute-unit measurement was taken.
