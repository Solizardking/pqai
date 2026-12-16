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
| Registry model properties | Proof (about the model) | `formal/`; no `sorry`; six named goals pass the axiom audit | Not a proof about deployed bytes |
| PQSB results and benchmarks | Third-party research | `integrations/pqsb` @ `4fac166`; its `BENCHMARKS.md` marks [measured]/[estimate]/[paper] | Bitcoin-specific; do not reuse as Solana numbers |
| BIP-360 (P2MR, formerly P2QRH) merged as a draft BIP; not activated | Third-party proposal | bitcoindev list; secondary news (2026) — see `docs/convergence.md` | Attributed; check the bips repo for current status |
| BIP-360 implementation on BTQ "Bitcoin Quantum" testnet | Third-party implementation claim | The Quantum Insider, 2026-03-20 | Separate network, not Bitcoin; not reproduced here |
| EIP-8052 (Falcon precompile), EIP-8051 (ML-DSA precompile) | Third-party draft proposals | eips.ethereum.org | Drafts; no fork schedule found as of 2026-12-08 |
| ZIP 2005 Orchard Quantum Recoverability | Third-party draft consensus proposal | Zcash ZIP drafts; Ironwood docs | Does not make Orchard PQ-secure by itself |
| Tempo configurable accounts / "Bunker Mode Keys" | Secondhand report of an announcement | KuCoin flash summary, Dec 2026 | **Unconfirmed**; primary Tempo docs not checked |
| Midnight lattice-based proving plan | Reported remarks | Decrypt, Feb 2026 | **Not established**; native signature scheme not checked |
| bitSOL VM encoding, commitment and lint | Implementation | `src/bitsol_vm.py`, `vectors/bitsol-vm-v1.json` | Tested against brute force; not audited; runs on no chain |
| Size/speed table for Falcon, SLH-DSA, ML-DSA | Observed, one machine | `docs/POST-QUANTUM-PLAN.md` | Orientation only, not a benchmark |

Imported deployment records (e.g. a devnet/Clawd Chain program id) are
historical claims from upstream, not a PQai deployment.

When adding a source: record its date, exact version or commit, and any
unresolved question.
