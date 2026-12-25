# SHRINCS on Solana: independent feasibility research

**Status:** Research draft only, December 24, 2026. Not an implementation or supported authorization scheme.

## Upstream provenance
- [BIP 363 PR 2407](https://github.com/bitcoin/bips/pull/2407), open; draft v0.2.0, assigned 2026-12-15.
- [Pinned specification](https://github.com/SHRINCS/bips/blob/19e39029f73ff8a1b096ec67798d8d9675955406/bip-0363.md) at revision 19e39029f73ff8a1b096ec67798d8d9675955406, CC0-1.0 OR MIT.
- The draft targets NIST category 1 using SHA-256. This is a target, not NIST certification. Its security proof is explicitly work in progress. The stateless component uses non-standard SLH-DSA parameters; it must not be identified as a FIPS 205 standardized scheme.

## Published size observations
These are excerpted facts, not execution measurements. Sizes do not establish Solana transaction compatibility or actual compute costs.

| Draft quantity | Bytes |
| --- | ---: |
| Public key | 48 |
| Stateful signature | 548–4615 |
| Stateless signature | 5777 |

Stateful size depends on how deep the signing leaf sits in the tree. 548 bytes is the shallowest leaf only, and each further level adds 16 bytes, plus a wider index field at some depths.

Measure future comparisons under equal workload and equivalent assurance scope. Never treat smaller signatures alone as security or performance superiority.

## Stated limits of the draft
- The only security property claimed is EUF-CMA, provided the signer manages state as specified.
- Message binding is weak. A malicious signer can make one signature valid for two messages with about 2^70 SHA-256 compressions. Do not use a signature as proof of a single choice.
- Comprehensive test vectors are still TODO, and the draft needs them to advance from Draft.
- The reference implementation is Python, not constant-time and not for production.

## Checked against the pinned draft (December 24, 2026)

This covers step 1 of the review below. It was an AI-assisted source check, not an independent cryptographic review, so the independent review stays open.

- The pinned file has SHA-256 `23cbc91d65e6e42c0313cf5f304dd85a869c4a985e6213a3f74c7eb6984e5e1b`. Its header gives status Draft, version 0.2.0, assigned 2026-12-15 and license CC0-1.0 OR MIT. It calls its security proof work in progress and its stateless parameter set non-standard, as stated above.
- All four published sizes follow from the draft's own parameters. `python3 src/shrincs_sizes.py` recomputes them without implementing the scheme, and `tests/test_shrincs_sizes.py` checks them.

### What the sizes mean for Solana

| Signature | Bytes | Within the 1,232-byte packet | Within the 4,096-byte v1 transaction |
| --- | ---: | --- | --- |
| Smallest stateful | 548 | Yes | Yes |
| Largest stateful | 4615 | No | No |
| Stateless | 5777 | No | No |

These compare the signature alone. Counting only the 48-byte public key as well, a stateful signature fits up to leaf depth 40 in a packet and 219 in a v1 transaction. Accounts, the blockhash and the Ed25519 fee-payer signature lower both figures.

**The recovery path is the one that does not fit.** The draft says an implementation MUST refuse stateful signing when its counter is lost, corrupted or uncertain, and that a key restored from its seed signs with the stateless component. On Solana that 5,777-byte signature cannot travel in a single transaction of either size. A design that budgets only for the small stateful signature therefore has no single-transaction recovery. Splitting the signature across transactions would need its own protocol and resource review, and is not proposed here.

## Project boundaries
**PQai:** maintain an independent standards and conformance record. The registry records commitments, not signature validity. Do not assign a production scheme identifier, alter existing v1 wire formats, or register a research key as supported.

**Crust:** use abstract, synthetic policy examples and explicit assumptions. Separate proof of policy logic, data-format conformance, signature validity, runtime results and cryptographic security. A source or model proof does not establish signature security.

**Bunker Mode:** review requirements for durable signer state and recovery. The existing prototype relies partly on classical attesters and does not provide fully enforced post-quantum custody. Keep all existing keys and approvals unchanged; do not add a fourth production signing slot or enable real-fund operations. Its current license is separate from PQai's.

## Proposed independent review
1. Verify the pinned specification and license, including draft status and documented size range.
2. Compare interoperability and resource constraints with standardized ML-DSA and SLH-DSA, explicitly distinguishing estimated from measured results.
3. Document the engineering assurance requirements for stateful signer storage, recovery, and independent cryptographic review. The draft requires rollback-resistant signer state; ordinary chain storage alone does not meet that requirement.
4. Identify the minimum scope of a future offline conformance study. The study itself is blocked until comprehensive upstream vectors are published. Published public vectors and established reviewed implementations only; no original cryptography, key reuse experiments, signing, live transactions, or deployed verifier changes.
5. Produce a dated evidence matrix with source revisions, reviewer attribution, status and hard limits. First version: [SHRINCS-EVIDENCE-MATRIX.md](SHRINCS-EVIDENCE-MATRIX.md).

## Release gates
Do not enable a signing or verification adapter, custody feature, scheme registration or production deployment based on this document. Future work requires an independently reviewed stable specification, suitable implementations and explicit owner approval. This research does not claim Solana Foundation, Bitcoin developers, or SHRINCS authors endorse the project.

## References
- [BIP 363](https://github.com/bitcoin/bips/pull/2407)
- [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)
- [FIPS 205](https://csrc.nist.gov/pubs/fips/205/final)
- [Crust](https://github.com/Solizardking/Crust)
- [Bunker Mode](https://github.com/Solizardking/bunker-mode)

Original documentation only. No third-party source code or cryptographic implementation copied.


## Repository capability inventory (December 24)
- PQai [signature wrapper](https://github.com/Solizardking/pqai/blob/4b21567b00151d40d66ba5a6076554f692f14fe7/signatures/README.md) uses maintained SLH-DSA-SHA2/SHAKE-128s, FN-DSA draft and ML-DSA-44 libraries. This establishes existing standardized hash-based wrappers, not FXMSS or SHRINCS support. [Scheme registry](https://github.com/Solizardking/pqai/blob/4b21567b00151d40d66ba5a6076554f692f14fe7/registry/clawd-pq-key-registry-interface/src/scheme.rs) reserves XMSS/LMS; they are not implemented or registrable. A research-only source and evidence directory can hold the pinned profile and references to public vectors. Do not implement new primitives here.
- The [official-v1 compatibility matrix](https://github.com/Solizardking/pqai/blob/4b21567b00151d40d66ba5a6076554f692f14fe7/docs/PQ-REGISTRY-V1-COMPAT.md) describes a different scheme namespace from the CLAWD legacy interface. The latter defines ML-DSA-44 as 0x0020; it does not currently define ML-DSA-65 at 0x0021. Official v1 uses 0x0101–0x0103 for ML-DSA. Do not allocate an ID based on a reserved range or assume cross-format interoperability. Use a draft-version text label in research metadata only.
- Bunker Mode's fixed three-slot design and existing derivation do not establish safe stateful backup/restore. Review rollback resistance, durable state custody, recovery behavior and independent device guarantees; an old backup must not silently restore signing eligibility. Keep the research mode disabled and do not modify seed derivation or the vault policy.
- Crust's intended specification-first work should establish clearly scoped abstract lifecycle properties with a kernel-checked checker where supported, using fictional event records rather than signature generation. Verification claims need pinned toolchains, explicit assumptions, separate fixtures and independent statement review. No proof is asserted by this document.
- A commitment-only registry record is distinct from actual authorization. A future verification tier would require separate protocol and resource review; do not describe it as implemented or silently adapt the current registry. Compare signature byte lengths and the applicable transaction format separately from measured end-to-end cost. Reference the network-specific size-limit documentation rather than assuming the legacy 1,232-byte limit applies universally.

### Acceptance boundary
The research owner may accept a dated compatibility inventory, a standards review and a scoped abstract model/evidence report. No new scheme ID, production registration, transaction staging or cryptographic implementation is part of this milestone.
