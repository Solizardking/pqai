# Integrations

Separate works with their own licenses. Inclusion is not an endorsement,
relicensing, audit, or claim of runtime integration.

| Path | Source | Pinned revision | License |
|---|---|---|---|
| `integrations/pqsb` | https://github.com/Solizardking/PQSB | `4fac166eaac22ac97fdf49d3242f35451c57f1d9` | MIT for the implementation and both Lean formalizations. **Excluded (unlicensed):** `Paper/introspection-pqsb.{tex,pdf}`, `Paper/references.bib`, `pqai-btc-everything/implementation-app/explorer/`, `.../qsb2/scan.py`, `.../qsb2/rpc.py`. See its `LICENSE`. |

PQSB is Bitcoin introspection/signing-work research, used here as a reference
and test resource. It is not a Solana port. Do not copy excluded files.

Update a pin with `git -C integrations/pqsb checkout <rev>` and commit the new
gitlink together with this table.

## Original PQai scaffolds (Apache-2.0)

Written for this repository. They are **not** copies or forks of any upstream
project with a similar name and carry no third-party license.

| Path | What it is | Checked by |
|---|---|---|
| `integrations/molt` | Pure-Python FN-DSA-512 verifier from the `fn-dsa` 0.4.0 source | Accepts `vectors/pq-signatures-v1.json`; matches Rust intermediates; negative tests |
| `integrations/falcon-round3` | Pure-Python Falcon-512 round-3 verifier, kept apart from the draft format | Three official known answers; each verifier rejects the other's vectors |
| `integrations/boundary` | Read-only, human-approved, test-key rules for Bunker Mode and Clawd Wallet (not connected yet) | Unit tests |
| `integrations/bunker-mode` | Model of policy modes, attester quorum, timelocked recovery, receipt chain | Unit tests |
| `integrations/bunkr` | Static synthetic signing-intent page | Manual inspection only |

`python3 scripts/check_integrations.py` checks the PQSB pin and runs the tests.

## Original upstream repositories

The local Python/UI implementations above are preserved. The original repositories
requested for this collaboration are included separately as pinned Git submodules:

| Path | Source | Pinned revision | Role and license boundary |
|---|---|---|---|
| `upstream/bunkr` | https://github.com/Solizardking/bunkr | `6a1c4a64f1c6712c7585bdf748b78748a841bb34` | Classical Squads browser UI reference. No license file was found at this pin; clarify permission before copying or relicensing code. |
| `upstream/bunker-mode` | https://github.com/Solizardking/bunker-mode | `6c862e9e2e8c85d4fa98d93ec8070e35621ae007` | Rust vault/state-machine and receipt research. Apache-2.0 with its own NOTICE. |
| `upstream/molt` | https://github.com/Solizardking/molt | `d311ec65f67bf5638bfb04d02d0a6478aa499a5e` | From-spec Rust Falcon verification profiles. Manifests declare Apache-2.0; license text was absent at this pin. |

`upstream/lock.json` records these pins and the existing PQSB pin in one place.
Run `git submodule update --init --recursive` after pulling, then
`python3 scripts/check_upstream_pins.py` to check their URLs, indexed Git links,
checked-out revisions, and the preserved foundation ancestry. Updates must change
both the Git link and lock file in a reviewed commit. No submodule is silently
compiled into the root wallet or registry.

Important source-specific limits:

- **bunkr** is a classical multisig interface. Its reported Clawd Chain deployment
  status was not probed during this work. Wallet connection does not establish PQ
  verification or protection against compromise of an alternate authority.
- **bunker-mode** checks PQ signatures on the host. Its on-chain vault trusts
  classical Ed25519 attesters; a colluding or forged quorum can authorize invalid
  PQ witnesses. Watcher receipts permit detection rather than automatic prevention.
- **Molt** has explicit historical Round 3 and SDK Falcon profiles. Key generation
  and signing are gated/unimplemented. Its host tests and Lean acceptance lemmas do
  not establish Rust correspondence or successful on-chain verification.
- **PQSB** remains a Bitcoin-specific research reference with the license
  exclusions described above. Its security targets and benchmarks are not Solana
  measurements.

These source snapshots complement the original PQai implementations; they do not
represent a completed interoperable signing pipeline. Contributors can compare
them through [track 3](https://github.com/Solizardking/pqai/issues/3) and prototype
recovery through [track 4](https://github.com/Solizardking/pqai/issues/4).
