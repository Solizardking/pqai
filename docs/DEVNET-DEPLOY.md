# PQ Key Registry — Solana DEVNET deployment record

*Status: **DEPLOYED 2026-12-05**, devnet only. The final outcome is [below](#deployed--2026-12-05-final-outcome);
the sections before it are the log from before the deploy.*

**Checked 2026-12-22: the deployed bytes can be rebuilt from source.** On x86-64 Linux,
`clawd-chain-sdk` at `331d7abcd7bf9e1d4a69c72bf61da0ef373bb1d5`, built with `cargo-build-sbf`
4.1.0 (Agave 4.2.2), platform-tools v1.54 and `--arch v3`, gives the same 77,896 bytes as
the devnet account: SHA-256 `b8630c65d17731e4bb15538622cb9f4341b1db394600738be261fdc92c58518c`.

```sh
python3 scripts/ci_tools.py solana-devnet-registry
python3 scripts/reproduce_devnet_registry.py
```

Building the copy in this repository gives different bytes (78,280), because the build
paths and the Solana crates around the same source are different.

## What was ordered

Dev order "deploy it" (main chat, 2026-12-05 ~05:43 EST) in reply to
PQ-DECISIONS-BRIEF.md, whose Decision-1 recommendation was devnet-first.

## Program ID decision

The brief's preferred path — reuse the Clawd Chain program keypair for
`ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD` — is **not available**:
a scan of 4,936 keypair-shaped JSON files across `~/workspace` and
`~/.config` found no keypair whose public key matches it (the Clawd
Chain deployment was evidently made from another machine). Per the
brief's fallback, one fresh program keypair was generated:

| item | value |
|---|---|
| **Devnet program ID** | `42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj` |
| Program keypair | `~/workspace/pq-decisions/keys/pq-registry-program-devnet.json` (0600; contents never printed or committed) |
| Note | This ID is devnet-only. It need not be the mainnet ID (brief Decision 1); mainnet remains a separate decision. |

## Deployer

| item | value |
|---|---|
| Deployer address | `ELCkXT1GtrfE5X9MJ92kCibMcyFQoLzFC1e12PQyBM1u` |
| Deployer keypair | `~/workspace/pq-decisions/keys/pq-registry-deployer-devnet.json` (0600) |
| Upgrade authority at deploy | the deployer itself (born-hardened per the brief: `--upgrade-authority` = deployer in the deploy command) |
| Funding landed | **1.000000000 SOL** — one successful Helius devnet faucet airdrop, sig `3GBk4qjTU3r4f2wms7VhD9XFea6GQRWTQddbUPj23vGeRE2n8C4fqHqNggEGpks1UFbyWJwH45ji7c6pA7Phw6tR` |
| Balance verified | 1,000,000,000 lamports @ devnet slot 529,741,119 (2026-12-05 ~12:20 UTC); program account confirmed absent at the same read |

## Build

| item | value |
|---|---|
| Source | `~/workspace/clawd-chain-sdk-work`, branch `pq-registry-solana-integration` @ **331d7abcd** (PR #1 tip at build time; PR #1 did not change `processor.rs`) |
| Toolchain | solana-cli 4.2.2, cargo-build-sbf 4.1.0, platform-tools v1.54 (already installed at `~/.local/share/solana/bin` — no install needed) |
| Command | `cargo-build-sbf --manifest-path clawd-pq-key-registry-program/Cargo.toml` — exit 0 |
| Artifact | `~/workspace/clawd-chain-sdk-work/target/deploy/clawd_pq_key_registry_program.so`, **84,624 bytes** (larger than the Clawd Chain build's 75,272 B — different platform-tools vintage) |

## Cost math for this build (deterministic, from the ELF size)

- ProgramData: space 84,624 + 45 = 84,669 B → rent (84,669 + 128) × 6,960 = **590,187,120 lamports (0.59019 SOL)**, locked
- Program account: 36 B → **1,141,440 lamports (0.00114 SOL)**, locked
- Deploy buffer: 84,661 B → **590,131,440 lamports (0.59013 SOL)**, temporary (refunded when the buffer closes after deploy)
- Write/deploy fees ≈ 0.00025 SOL
- **Peak deployer balance required ≈ 1.182 SOL; on hand 1.000 SOL → shortfall ≈ 0.182 SOL**

## Blocker (verbatim classes)

1. Public devnet faucet (`solana airdrop` against
   https://api.devnet.solana.com): every request that reached it
   returned *"airdrop request failed. This can happen when the rate
   limit is reached."* — the faucet cap is per-IP and this VM's shared
   egress IP is saturated. Many other attempts never reached it:
   *"error sending request for url (https://api.devnet.solana.com/)"*.
2. Helius devnet faucet (the endpoint that landed the first 1 SOL):
   after that one success, every further `requestAirdrop` returned
   **HTTP 500 Internal Server Error** across ~35 attempts over ~85
   minutes (two retry loops, 2026-12-05 10:57–12:17 UTC), interleaved
   with proxy-tunnel timeouts from the ongoing VM egress stall wave.
3. Alternate endpoints derived from the stored Alchemy key and the
   direct Helius mainnet key (devnet hosts, keys never printed):
   transport timeouts only.
4. A single bounded deploy probe was attempted with the 1.0 SOL on
   hand; it aborted on transport before spending anything
   (`Error: AccountNotFound: pubkey=42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj: error sending request for url (https://api.devnet.solana.com/)`).
   Post-probe reads confirm: deployer still holds exactly
   1,000,000,000 lamports, no buffer was created, no program account
   exists. **Nothing was spent.**

## Resume path (when a faucet window opens or egress clears)

```sh
export PATH="$HOME/.local/share/solana/bin:$PATH"
# 1. top the deployer up to >= 1.25 SOL by any working devnet faucet, e.g.
solana airdrop 1 ELCkXT1GtrfE5X9MJ92kCibMcyFQoLzFC1e12PQyBM1u \
  --url https://api.devnet.solana.com \
  --keypair ~/workspace/pq-decisions/keys/pq-registry-deployer-devnet.json
# 2. deploy (upgrade authority = deployer, born hardened)
cd ~/workspace/clawd-chain-sdk-work
solana program deploy target/deploy/clawd_pq_key_registry_program.so \
  --program-id ~/workspace/pq-decisions/keys/pq-registry-program-devnet.json \
  --upgrade-authority ~/workspace/pq-decisions/keys/pq-registry-deployer-devnet.json \
  --keypair ~/workspace/pq-decisions/keys/pq-registry-deployer-devnet.json \
  --url https://api.devnet.solana.com --use-rpc
# 3. verify: program account executable; ProgramData size 84,669 B;
#    upgrade authority == ELCkXT1GtrfE5X9MJ92kCibMcyFQoLzFC1e12PQyBM1u
# 4. smoke test: the repo's scripts/clawd/pq_registry_smoke.py asserts the
#    Clawd Chain genesis hash, so use an adapted copy (genesis assert removed,
#    PROGRAM_ID = 42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj, devnet RPC)
#    with the deployer keypair — Register/Replace/Remove, ends refunded.
```

## Follow-ups (unchanged from the brief)

- Mainnet deployment remains a **separate decision** (deferred in the
  brief until a Solana-side consumer appears or Anza publishes its
  registry format, target 2027-03-31). Nothing here pre-commits it.
- Any future mainnet birth should set a hardware/multisig upgrade
  authority at deploy time, not a hot key.
- Clawd Chain upgrade-authority hardening is untouched by this work
  and still awaits its own signed decision.
- There is no initialize instruction in this program (Register /
  Replace / Remove only), so no post-deploy init step exists beyond
  the optional smoke test above.

## Deploy attempt — 2026-12-05 (interim: buffer landed, deploy rejected on sBPF version)

Funding cleared: deployer topped up to **6.0 SOL** (verified by RPC read,
slot 529,742,223). The `solana program deploy` CLI path proved unusable in
the ongoing egress stall (preflight transport aborts), so the deploy was
executed with a hand-rolled Python writer
(`~/workspace/pq-decisions/deploy_devnet.py`) using the classic bincode
loader wire formats, verified against the loader/interface crate sources:

- **Buffer landed**: `5b7xMVaRv3bz3rU6St2xZSWwGUgbEghLWgGHXDossWrs`
  (keypair `keys/pq-registry-buffer-devnet.json`), 84,661 B, loader-owned,
  590,131,440 lamports. All 95 write chunks confirmed (fresh-blockhash txs,
  then durable-nonce txs via nonce account
  `J8U8gxNcMjYJDCiiYRF4wBYzS7pY6JVqjJjUULJEWDfi`, finally 4 parallel nonce
  writers). Final read-back: **buffer byte-identical to the 84,624 B ELF**.
- **Deploy REJECTED at simulation** by the upgradeable loader:
  `InstructionError [2, InvalidAccountData]` with log line *"Detected
  sbpf_version required by the executable which are not enabled"*. The
  staged build is an **sBPF V0** build (`cargo-build-sbf` default
  `--arch v0`); devnet evidently does not enable V0 deployment — the same
  restriction the Squads work established for Clawd Chain
  (`disable_sbpf_v0_v1_v2_deployment`; only V3+ deploys). No deploy
  transaction landed, no program account was created, and the rejection
  cost no fees (preflight).
- Next step: rebuild the same source with `--arch v3`, rewrite the buffer
  for the new ELF (fresh buffer account if the size differs), and deploy.
  The rebuild first has to re-download dependency sources — the local
  cargo registry cache was gutted by the recurring EDQUOT cleanups after
  the 10:50 EST build — through the same egress stall; cargo HTTP
  low-speed limits were relaxed in `~/.cargo/config.toml` and the build
  runs in a retry loop.

## DEPLOYED — 2026-12-05 (final outcome)

**The PQ key registry program is live on Solana devnet.**

| item | value |
|---|---|
| Program ID | `42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj` |
| Deploy signature | `4nxGDwRfxyB45d6wnKvtPYxaGkdN3q4fSWio26mWxyAe1PNZjVfhG7HN7S8JjuhXWkW45dKEAd1Mhx8eL5jgeHpe` (confirmed, err: null; deploy slot 529,860,867) |
| ProgramData | `3CHkY5kTqyK3xnKcrE2tUsSGsf7h1yPMkLvk2Su7ehBT` — 77,941 B (45 B metadata + 77,896 B ELF), 201,027,675 lamports |
| Upgrade authority | `ELCkXT1GtrfE5X9MJ92kCibMcyFQoLzFC1e12PQyBM1u` (the deployer — verified by RPC read-back, `authority_matches_deployer: true`) |
| Program account | exists, `executable: true`, owner = upgradeable loader, 1,141,440 lamports |
| Deployer balance after everything | **5,200,903,725 lamports (5.200903725 SOL)** @ slot 529,861,949 |

### What actually shipped

The deployed ELF is a **fresh `--arch v3` build (77,896 B)** of the same
source (branch `pq-registry-solana-integration` @ 331d7abcd, via the
PR #1 merge on main), built with `cargo-build-sbf --arch v3`
(platform-tools v1.54, log in `build-v3.log`). The originally staged V0
build (84,624 B) is **not deployable on devnet** — the loader rejected it
at simulation with *"Detected sbpf_version required by the executable
which are not enabled"* (see the interim section above). The v3 buffer
was `FVFGmDpk7UXLBNpQ7uZ78V6ETYKbZMUiCkr6Qd5fNHNE`; all 87 chunks were
written via the 4-nonce parallel writer and read back byte-identical
before the deploy instruction ran. The deploy drained and closed that
buffer automatically.

Note on ProgramData funding: 201,027,675 lamports is exactly the
loader-computed minimum balance under **this cluster's rent sysvar**
((77,941 + 128) × 2,575) — devnet rent here is cheaper than mainnet's
6,960 lamports/byte; the deployer was refunded the buffer overfunding
(+341,125,445 lamports net in the deploy tx, arithmetic verified against
the transaction's balance deltas). ProgramData is rent-exempt on this
cluster as deployed.

### Smoke test — PASSED (end-to-end, on the deployed program)

Adapted script `pq_registry_smoke_devnet.py` (genesis assert removed,
devnet program ID), run with the deployer keypair:

- **Register** — sig `3zwWqbZEqgeu84ZBdRfZg3iwSCMAbGogjmqD7M6kohEcUDoxhxtQsFh4X5srHUWfnAwtYFK9hif8LYGodzW6rghe`;
  record PDA `23goRbVCnzaRcFaFYCUen7s8VtMT1o8ZGmKDrWncMXjf`, deposit
  638,600 lamports, schemes [16] (SLH-DSA-SHA2-128S), slot 529,861,444.
- **Replace** — sig `3NohUeYkrk53DoHxTPhNfozNwo1c7eiKkm6ebDuM8NDZ8LhignwWQEon5yAUKZV3usUXP6H9HrQVWeg3WyAg9w85`;
  schemes [1, 16], commitment rotated, `updated_slot` advanced to
  529,861,616, deposit unchanged.
- **Remove** — sig `ePnZB5uqaKZMKGuRZqQJUQhfH5q6RNLdMtzc1dHU5QB6UW6xtsX3HBJFSpgznJW8N3yGcoYdbW7LZsEAEvZrqSK`;
  record closed (account absent on read-back), deposit refunded.
  Net smoke cost: 15,000 lamports (3 transaction fees).

### Leftovers

- The orphaned V0 buffer `5b7xMVaRv3bz3rU6St2xZSWwGUgbEghLWgGHXDossWrs`
  still holds **590,131,440 lamports** of devnet SOL. It can be reclaimed
  at any time by closing the buffer with the deployer authority; not done
  in this run.
- Four durable-nonce accounts (`keys/pq-registry-nonce{,2,3,4}-devnet.json`)
  remain, each holding its 80-byte rent (1,358,400 lamports at mainnet
  rates as funded) — reusable for future upgrades of this program.
- Follow-ups unchanged: mainnet remains a separate decision; the
  upgrade authority is the deployer hot key on devnet by design (the
  brief's born-hardened option for a test deployment).

*Rails held throughout: devnet only, deployer funds only, no other
wallet or cluster touched.*
