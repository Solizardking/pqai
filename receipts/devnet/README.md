# Devnet receipts

Raw answers from Solana's public devnet RPC about the registry test deployment and
the ten readiness challenges, so anyone can check them without trusting our summary.

- `targets.json`: what was asked for
- `raw/`: each response exactly as received, compressed with gzip
- `index.json`: the facts read from those bytes

```sh
python3 scripts/devnet_receipts.py
```

**What they show.** Each transaction was signed by the listed keys, and the RPC
reported that it succeeded, with the compute units and size given. For each program,
the RPC returned the deployed bytes, and `index.json` has their SHA-256.

**What they do not show.** They do not prove that the cluster included a transaction.
They say nothing about challenge judging or rank, and nothing about security. Programs
can still be changed by their upgrade authority, so an account receipt is only a
snapshot. `authorization` is `false`: no receipt permits any action.
