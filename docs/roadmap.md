# Roadmap

Direction, not a schedule or a promise. Dates from external parties are theirs;
see [sources](sources.md).

| Track | Outcome | Issue |
|---|---|---|
| Protocol design | A reviewed note defining PQ-only, hybrid (both required) and transition (either) policies, disabling rules and negative cases | #1 |
| PQSB comparison | A sourced table of what transfers from Bitcoin introspection research and what does not | #2 |
| Runtime verification | A reproducible report of a Falcon verifier's behaviour and measured cost on a pinned runtime | #3 |
| Wallet recovery | A recovery-flow spec and negative tests against the registry | #4 |
| Cross-chain policy | bitSOL VM: a reviewed v1 encoding, a Lean model of `evaluate` and the lint, and one chain prototype that verifies PQ signatures then evaluates the policy | new |
| Lean proofs | CI evidence for the six previously open goals; review assumptions and Rust/model correspondence | #5 |

## Near-term housekeeping

- Run the LiteSVM integration tests in CI (needs `cargo-build-sbf`) and the Lean build.
- Grow the `molt`, `bunker-mode` and `bunkr` scaffolds (see issues #3 and #4).

## Not planned here

Auditing, custody, a wallet product, or claims of quantum safety.
