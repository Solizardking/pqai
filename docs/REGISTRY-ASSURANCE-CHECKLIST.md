# PQ registry assurance and compatibility checklist
**Status: independent review draft, 2026-12-24.** No deployment or existing key changes. Main reviewed revision: 4b21567b00151d40d66ba5a6076554f692f14fe7.

## Keep the existing registry stable
The current CLAWD-format registry records PQ public-key commitments. Classical authority controls record changes; registering a commitment does not establish signature validity, PQ authorization, custody safety or consensus protection. The separate official Solana PQ Registry v1 compatibility implementation is experimental and not deployed according to the current README.

## Evidence inventory

| Evidence | Reported outcome | Acceptance / limitation |
| --- | --- | --- |
| [PQai #36](https://github.com/Solizardking/pqai/pull/36), [Crust #296 acceptance](https://github.com/Solizardking/Crust/issues/296#issuecomment-8035738089) | 16/16 differential tests and 3/3 existing LiteSVM tests; 46 matching / 26 differing reported observations | Accepted contribution, not full runtime/model parity. Review and classify differences privately before claiming broader assurance. |
| [PQai #35](https://github.com/Solizardking/pqai/pull/35), [Crust #297 acceptance](https://github.com/Solizardking/Crust/issues/297#issuecomment-8035737686) | 67 kernel-checked theorems and 1,198 Lean/Python conformance checks | Scoped bitSOL policy lint evidence, not signature or registry authorization proof. |
| [Crust #295](https://github.com/Solizardking/Crust/issues/295#issuecomment-8019283010) | Independent review of theorem statements submitted | Maintainer review pending. No acceptance yet. |
| [Crust #298](https://github.com/Solizardking/Crust/issues/298#issuecomment-8035730989) | Maintainer reports reproducing Lean build, test suites and devnet artifact | One clarification requested before formal bounty acceptance. No independent mainnet rebuild claim from this submission. |

These are records of contributor and maintainer reports; no fresh code execution or on-chain verification was conducted for this note.

## Compatibility inventory
Refer to the pinned [PQ-REGISTRY-V1-COMPAT.md](https://github.com/Solizardking/pqai/blob/4b21567b00151d40d66ba5a6076554f692f14fe7/docs/PQ-REGISTRY-V1-COMPAT.md). The namespaces and account layouts differ. The legacy interface lists ML-DSA-44 0x0020, SLH-DSA-SHA2/SHAKE-128s 0x0010/0x0011, and reserved XMSS/LMS entries. Official v1 documents distinct groups for ML-DSA, round-3 Falcon, and SLH-DSA. Treat these as separate versioned formats, never interchange keys or claim that reserved IDs are supported.

## Review gates
- [ ] Record exactly which registry deployment, source revision, build toolchain, artifact digest and network each evidence item refers to.
- [ ] Complete #295 statement-level reviewer disposition, including assumptions, checked scope, and limitations.
- [ ] Obtain #298 correction and explicit maintainer acceptance; separate devnet evidence from mainnet artifact provenance.
- [ ] Classify scoped differences from #296 with a maintainer and independently review any resulting corrections. Do not publish actionable security details.
- [ ] Obtain a fresh independent benign clean-room build and comparison against existing committed receipts, documenting host differences without live transactions.
- [ ] Verify the current compatibility matrix against the pinned official v1 specification and clearly distinguish implemented, reserved, and unsupported schemes.
- [ ] Record an independent reviewer sign-off before upgrading public assurance claims.

## SHRINCS
See [separate research PR #37](https://github.com/Solizardking/pqai/pull/37). BIP 363 is a draft with unfinished security analysis; no new scheme identifier, registry mutation, signer integration or key migration is authorized by this review. Continue to use established standardized schemes for evaluated research and keep production behavior unchanged.

No code, test execution, keys, signatures, deployment or payment is included in this documentation PR.
