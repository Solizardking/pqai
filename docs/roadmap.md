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

- Resolve the Cargo workspace: `registry/clawd-pq-key-registry-program` dev-depends
  on `litesvm`, whose Solana crate versions conflict with the workspace pins, and
  there is no `Cargo.lock`. The signatures crate builds on its own.
- Grow the `molt`, `bunker-mode` and `bunkr` scaffolds (see issues #3 and #4).

## Not planned here

Auditing, custody, a wallet product, or claims of quantum safety.
