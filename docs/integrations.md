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
| `integrations/bunker-mode` | Model of policy modes, attester quorum, timelocked recovery, receipt chain | Unit tests |
| `integrations/bunkr` | Static synthetic signing-intent page | Manual inspection only |

`python3 scripts/check_integrations.py` checks the PQSB pin and runs the tests.
