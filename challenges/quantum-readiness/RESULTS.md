# Quantum Readiness results, 2026-12-22

Builder **clawd** on the official [Solana Quantum Readiness Challenges](https://solana.com/quantum/readiness-challenges/) ([profile](https://solana.com/quantum/readiness-challenges/u/1nC8k9pfAe6AtRHL6N2TgydND43XTS8b19qcGDY7Bje), devnet builder key `1nC8k9pfAe6AtRHL6N2TgydND43XTS8b19qcGDY7Bje`). The official profile shows **10 of 10 challenges passed** on 2026-12-22. Machine-readable: [results-2026-12-22-v2.json](results-2026-12-22-v2.json), which supersedes [results-2026-12-22.json](results-2026-12-22.json).

Three kinds of evidence, kept apart:

- **Official pass**: shown on the builder profile.
- **Leaderboard**: the public board row, read 2026-12-22 at about 4:35 PM ET. Ranks change as others submit.
- **Devnet receipt**: the transaction fetched from public devnet RPC (`getTransaction`, confirmed). `err: null` means it succeeded.

| # | Challenge | Board metric | Board value | Rank | Devnet receipt | Receipt CU | Receipt bytes |
|-|-|-|-|-|-|-:|-:|
| 01 | Harvest Now, Decrypt Later | no board | | | `2mBUZECz…KbrvAvju` | 287 | 206 |
| 02 | First Vector | CU of the transfer | 177,702 | 6 of 7 | not retained | | |
| 03 | One-Time Vault | CU of the spend | 35,552 | 5 of 7 | program `DaAvARGs…iCzM` | | |
| 04 | Falcon Gate | CU of the transfer | 173,397 | 7 of 7 | program `EaZ137rV…HZmt` | | |
| 05 | The Heavy Key | CU of the verify | 263,787 | 6 of 7 | `4jP4CNnM…N5qwiZUa` (key setup, not the scored verify) | 1,092,603 | 1,599 |
| 06 | Quantum Swap | CU of the swap | 232,295 | 5 of 6 | `3dC1WfvV…4rf6GuVs` | 232,295 | 1,579 |
| 07 | Airlock | transaction bytes | 2,428 | 3 of 6, tied with first | `4mcQy7qs…vSkTPjZt` | 238,355 | 2,428 |
| 08 | Crypto Agility | CU of the migration | 1,158,233 | 6 of 6 | `21pbXE8L…2zeNR675` | 1,158,233 | 2,823 |
| 09 | SPHINCS+ the Hard Way | CU of the verify, normalized | 376,466 | 5 of 5 | `27KXQ7Ax…9ADLNVki` | 377,146 | 287 |
| 10 | Q-Day Audit | no board | | | `5LXmu9ne…WrH1Hb5L` | 177,790 | 1,149 |

Full signatures are in the JSON. Where a receipt and a board value are the same quantity (06, 07, 08), they match exactly. Challenge 09's board normalizes the verify; the raw transaction used 377,146 CU.

## Reproduce

No keys, funds or wallet needed; this only reads public devnet:

```sh
python3 scripts/replay_devnet_receipts.py challenges/quantum-readiness/results-2026-12-22-v2.json
```

Every receipt printed `ok` on 2026-12-22. Devnet can be reset, so a receipt that stops resolving later means the cluster pruned it, not that it never ran.

## What this is not

Devnet only, with a dedicated test key. Not a Solana Foundation result, not an audit, and not a claim that any program here should guard real funds. Ranks are a snapshot.
