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

Not yet imported: `integrations/bunker-mode`, `integrations/bunkr`,
`integrations/molt` (see README).
