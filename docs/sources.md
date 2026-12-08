# Sources and claim boundaries

Distinguish four kinds of statement: **proposal**, **implementation claim**,
**proof**, **observed execution**. Cite exact revisions for evolving drafts.

| Claim | Kind | Source | Status here |
|---|---|---|---|
| Phased Solana PQ path (registry by 2027-03-31; liveness work by end of 2027) | Third-party proposal | Anza, "Solana's Post-Quantum Path In the AI Era" (2026-12-03), as summarized in `docs/POST-QUANTUM-PLAN.md` | Attributed; not independently re-verified here |
| A lattice cryptanalytic result affecting Falcon/ML-DSA families | Third-party claim | Article supplied to the project, cited in `docs/POST-QUANTUM-PLAN.md` | **Attributed, not independently established here** |
| Bitcoin cryptography-upgrade design | Third-party discussion | https://delvingbitcoin.org/t/design-for-a-bitcoin-cryptography-upgrade/3338 | Inspiration only; authors are not represented as endorsing this repo |
| Agave v4.3.2 behaviour (e.g. 4,096-byte v1 transactions, Ed25519 signing sites) | Source-code reading | Agave tag `v4.3.2` per `docs/POST-QUANTUM-PLAN.md` | Re-check against the pinned tag before relying on it |
| Registry wire format, commitment, record layout | Implementation | `registry/*/src`, `vectors/pq-key-registry-v1.json` | Checked by shared vectors; not audited |
| Registry model properties | Proof (about the model) | `formal/`; six goals open | Not a proof about deployed bytes |
| PQSB results and benchmarks | Third-party research | `integrations/pqsb` @ `4fac166`; its `BENCHMARKS.md` marks [measured]/[estimate]/[paper] | Bitcoin-specific; do not reuse as Solana numbers |
| Size/speed table for Falcon, SLH-DSA, ML-DSA | Observed, one machine | `docs/POST-QUANTUM-PLAN.md` | Orientation only, not a benchmark |

Imported deployment records (e.g. a devnet/Clawd Chain program id) are
historical claims from upstream, not a PQai deployment.

When adding a source: record its date, exact version or commit, and any
unresolved question.
