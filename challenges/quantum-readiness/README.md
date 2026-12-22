# Solana Quantum Readiness Challenges

PQai's community research track for the [official Solana devnet challenges](https://solana.com/quantum/readiness-challenges/). This is not a Solana Foundation project or a claim of leaderboard completion.

## Progress and evidence

All ten challenge names were checked against the official listing on 2026-12-22.
Local preparation, runtime measurements, and official judge acceptance are separate evidence levels. The table below is the original preparation plan, not the current leaderboard.

**December 22 results (v2):** [RESULTS.md](RESULTS.md): 10 of 10 passed on the official profile, every board row, and seven devnet receipts replayed from public RPC.

**December 22 results (v1, superseded):** [evidence-scoped results JSON](results-2026-12-22.json) covers all ten challenge workflows with public program or transaction references where retained. Judge acceptance was observed for Challenge 1; the First Vector screenshot showed rank 6 at 15:37 ET (177,702 CU); the later judge referenced earlier passes for Challenges 3 and 7. Other results are labeled as reported local, setup, transaction, or simulation evidence, as applicable. Official acceptance and current placement are not established for every challenge. The tests below are unchanged and do not establish live results.

See [Solana CLAWD crypto-notes](https://github.com/Solizardking/crypto-notes/blob/main/notes/solana-pq-readiness-clawd.md) for the context and [Crust's SVM research profile](https://github.com/Solizardking/Crust/blob/main/docs/svm-crypto-research.md) for evidence categories.

| # | Challenge | PQai starting point | Next evidence |
|---|---|---|---|
| 01 | Harvest Now, Decrypt Later | Builder onboarding; v1 size constraints | Confirm and submit a dedicated devnet builder memo |
| 02 | First Vector | Falcon signature vectors | Official starter interoperability and devnet receipt |
| 03 | One-Time Vault | Hash-based authorization research | Official starter, local synthetic vault tests |
| 04 | Falcon Gate | Falcon reference vectors | Exact verifier format and local runtime benchmark |
| 05 | The Heavy Key | ML-DSA-44 reference vectors | Prepared-key runtime measurement |
| 06 | Quantum Swap | Separate Crust AMM quote research | Official devnet AMM integration, no real assets |
| 07 | Airlock | Bunker Mode policy research | Dedicated synthetic two-scheme multisig validation |
| 08 | Crypto Agility | PQai registry and versioned policy research | Model and local rotation invariant checks |
| 09 | SPHINCS+ the Hard Way | SLH-DSA-SHA2-128s reference vectors | Local multi-part input validation; official runtime receipt |
| 10 | Q-Day Audit | PQai's authorization policy linter | Inventory only challenge-owned synthetic authorities; review migration plan |

The exact interfaces and scoring criteria are maintained by each official challenge, not by this table. Check its current spec and starter before implementing the challenge.

## Run local preparation

From the repo root:

```sh
python3 -m unittest discover -s tests -v
python3 scripts/quantum_readiness.py
cargo test --locked --release -p clawd-pq-signatures --features all-schemes --test vectors --test v1_kat_probe
```

The Python report validates committed public test-vector shapes and hashes and
records payload size comparisons against the v1 envelope. It is not a signature
verifier, a transaction encoder, a compute benchmark, or a judge client.
The separate Rust command runs the existing signature and known-answer
tests; the repository distinguishes its Falcon encoding from upstream R3.

## Challenge 01: builder setup

Use only a fresh dedicated **devnet** file keypair. Keep secrets on the
operator's machine and out of the repository, CI and chat. Fund its public
address using the [official devnet faucet](https://faucet.solana.com/).
The official [Challenge 01 spec](https://solana.com/quantum/readiness-challenges/challenge/1)
requires a version-1 transaction with an exact join memo and the builder
as fee payer. The official starter is available on that page. Confirm the
name is free in the UI, perform signing yourself with the dedicated test
key, and submit the confirmed signature to the official judge.

Record only public judge receipts after acceptance. Do not put real
wallets, real assets or production authorities behind experimental programs.
