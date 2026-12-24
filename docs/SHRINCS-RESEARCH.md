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

Measure future comparisons under equal workload and equivalent assurance scope. Never treat smaller signatures alone as security or performance superiority.

## Project boundaries
**PQai:** maintain an independent standards and conformance record. The registry records commitments, not signature validity. Do not assign a production scheme identifier, alter existing v1 wire formats, or register a research key as supported.

**Crust:** use abstract, synthetic policy examples and explicit assumptions. Separate proof of policy logic, data-format conformance, signature validity, runtime results and cryptographic security. A source or model proof does not establish signature security.

**Bunker Mode:** review requirements for durable signer state and recovery. The existing prototype relies partly on classical attesters and does not provide fully enforced post-quantum custody. Keep all existing keys and approvals unchanged; do not add a fourth production signing slot or enable real-fund operations. Its current license is separate from PQai's.

## Proposed independent review
1. Verify the pinned specification and license, including draft status and documented size range.
2. Compare interoperability and resource constraints with standardized ML-DSA and SLH-DSA, explicitly distinguishing estimated from measured results.
3. Document the engineering assurance requirements for stateful signer storage, recovery, and independent cryptographic review. The draft requires rollback-resistant signer state; ordinary chain storage alone does not meet that requirement.
4. Identify the minimum scope of a future offline conformance study. Published public vectors and established reviewed implementations only; no original cryptography, key reuse experiments, signing, live transactions, or deployed verifier changes.
5. Produce a dated evidence matrix with source revisions, reviewer attribution, status and hard limits.

## Release gates
Do not enable a signing or verification adapter, custody feature, scheme registration or production deployment based on this document. Future work requires an independently reviewed stable specification, suitable implementations and explicit owner approval. This research does not claim Solana Foundation, Bitcoin developers, or SHRINCS authors endorse the project.

## References
- [BIP 363](https://github.com/bitcoin/bips/pull/2407)
- [FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)
- [FIPS 205](https://csrc.nist.gov/pubs/fips/205/final)
- [Crust](https://github.com/Solizardking/Crust)
- [Bunker Mode](https://github.com/Solizardking/bunker-mode)

Original documentation only. No third-party source code or cryptographic implementation copied.
