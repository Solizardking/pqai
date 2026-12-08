# Roadmap

Direction, not a schedule or a promise. Dates from external parties are theirs;
see [sources](sources.md).

| Track | Outcome | Issue |
|---|---|---|
| Protocol design | A reviewed note defining PQ-only, hybrid (both required) and transition (either) policies, disabling rules and negative cases | #1 |
| PQSB comparison | A sourced table of what transfers from Bitcoin introspection research and what does not | #2 |
| Runtime verification | A reproducible report of a Falcon verifier's behaviour and measured cost on a pinned runtime | #3 |
| Wallet recovery | A recovery-flow spec and negative tests against the registry | #4 |
| Lean proofs | The six open `sorry` goals closed, or shown to need changed statements | #5 |

## Near-term housekeeping

- Import the integration modules named in the README (`molt`, `bunker-mode`,
  `bunkr`) once their licenses and pinned revisions are confirmed; `bunkr` has
  no license file at the recorded revision.
- Add the legacy transaction wire-budget tool and tests that CONTRIBUTING.md
  describes (`src/pqai_budget.py`).

## Not planned here

Auditing, custody, a wallet product, or claims of quantum safety.
