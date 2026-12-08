# Convergence: one PQ policy across Bitcoin, Solana, Zcash, Ethereum, Tempo and Midnight

*Status snapshot as of 2026-12-08. Everything about another chain below is a
**third-party proposal or report**, quoted with its kind and source, not
something this repo has verified or deployed. Re-check before relying on it.*

Every major chain is asking the same question in a different dialect: *how do the
owners of an account move from classical signatures to post-quantum ones without
losing funds, and without leaving a classical back door open?* The answers keep
converging on the same four ideas:

1. **Commit early** to post-quantum keys, before they are needed.
2. **Hybrid first**: require both a classical and a PQ signature for a while.
3. **Close the classical path** on a known schedule, and say when.
4. **Keep recovery alive** with a different PQ family, so one broken assumption
   does not strand funds.

The [bitSOL VM](../src/bitsol_vm.py) is PQai's attempt to write those four ideas
down once, as ~50 bytes of canonical policy with a 32-byte commitment, and to
*lint* any policy for the two failure modes that matter most:

| Failure mode | What the lint reports |
|---|---|
| Quantum escape hatch | Every height range in which classical keys **alone** can authorize. `OPEN … forever` means the policy is not quantum-protected at all. |
| Liveness gap | Every height range in which PQ keys **alone** cannot authorize, i.e. where losing or retiring the classical key strands the funds. |

The lint is exact (not a heuristic) because the bytecode has no `NOT`: policies
are monotone in signatures, so "every classical scheme the policy names" is the
strongest possible classical-only witness, and clocks are constant between cut
points.

```sh
python3 src/bitsol_vm.py demo
python3 src/bitsol_vm.py lint "any(sig(ed25519), sig(fn-dsa-512))"
python3 src/bitsol_vm.py lint --chain bitcoin \
  "any(all(before(1_000_000), sig(secp256k1-schnorr)), sig(slh-dsa-sha2-128s))"
```

## Where each chain stands (reported, not verified here)

| Chain | Native authorization today | Post-quantum direction | Kind | Source |
|---|---|---|---|---|
| **Bitcoin** | secp256k1 ECDSA / BIP-340 Schnorr | BIP-360 (output type renamed from P2QRH to P2MR) reported merged into the BIPs repo as a draft in 2026; **not activated, no activation path**. A separate network (BTQ "Bitcoin Quantum" testnet) reports an implementation. Script still cannot verify a PQ signature on mainnet. | Proposal; third-party implementation claim | [bitcoindev BIP-360 thread](https://groups.google.com/g/bitcoindev/c/3JWQwnMUetg), [Quantum Insider on BTQ testnet](https://thequantuminsider.com/2026/03/20/btq-technologies-implements-bip-360-quantum-resistant-bitcoin-transactions-testnet/), [delving design](https://delvingbitcoin.org/t/design-for-a-bitcoin-cryptography-upgrade/3338), [PQSB](https://github.com/Solizardking/PQSB) |
| **Solana** | Ed25519 | Anza's phased path (registry first, liveness work later), as summarized in [`POST-QUANTUM-PLAN.md`](POST-QUANTUM-PLAN.md). This repo's registry stores PQ key commitments; it does not verify PQ signatures. | Proposal; implementation (registry) | [sources](sources.md) |
| **Zcash** | RedPallas (Orchard), RedJubjub (Sapling), secp256k1 (transparent) | ZIP 2005 "Orchard Quantum Recoverability": a draft that changes note construction from v6 transactions so funds can later move into a PQ recovery protocol. It does **not** make Orchard spends PQ-secure by itself. Public timelines (quantum-recoverable wallets, full PQ in 12–18 months) come from a May 2026 conference talk, unconfirmed here. | Draft consensus proposal; stated roadmap | [ZIP 2005](https://zcash-zips-qedit.netlify.app/zip-2005), [Ironwood docs](https://zcash.github.io/ironwood/concepts/quantum-recoverability.html), [CoinDesk 2026-05-08](https://www.coindesk.com/tech/2026/05/08/zcash-to-roll-out-quantum-recoverable-wallets-within-a-month-go-quantum-proof-by-2027) |
| **Ethereum** | secp256k1 ECDSA (EOAs); arbitrary logic in smart accounts | EIP-8052 (Falcon-512 verification precompile) and EIP-8051 (ML-DSA) are drafts; not scheduled for a fork as far as found. A PQ transaction-signature breakout group exists. Smart accounts can already run any policy if a verifier is affordable. | Draft proposals | [EIP-8052](https://eips.ethereum.org/EIPS/eip-8052), [EIP-8051](https://eips.ethereum.org/EIPS/eip-8051), [PQTS breakout](https://ethereum-magicians.org/t/post-quantum-transaction-signature-pqts-breakout-room-kickoff-call/27554) |
| **Tempo** | EVM-compatible payments chain (Stripe / Paradigm) with native transaction types | A **secondhand** December 2026 report says Tempo is decoupling accounts from pre-quantum signatures via configurable accounts, with a "Bunker Mode Keys" proposal to register PQ keys in advance. Not confirmed from Tempo's own docs here. | Report of an announcement | [KuCoin flash summary](https://www.kucoin.com/news/flash/tempo-to-decouple-accounts-from-pre-quantum-signatures-via-configurable-accounts), [Paradigm launch post](https://www.paradigm.xyz/2025/09/tempo-payments-first-blockchain) |
| **Midnight** | Cardano partner chain with ZK (PlonK / Halo 2 family) proving | Reported plan (Feb 2026 remarks) to move proving to a lattice-based system and to prioritise cryptographic agility. Native signature scheme and PQ timeline **not established here**. | Reported roadmap | [Decrypt](https://decrypt.co/353161) |

Name collision worth knowing: PQai's [`integrations/bunker-mode`](../integrations/bunker-mode)
is an original model written before, and independently of, the reported Tempo
"Bunker Mode Keys" proposal. Neither project is represented as endorsing the other.

## How the same policy *could* be anchored on each chain

These are **design sketches**, not code in this repo. "Commitment" means
`SHA-256("bitsol-vm/policy/v1" || policy_bytes)`.

| Chain | Where the 32-byte commitment could live | Who would evaluate the policy | Blocking gap today |
|---|---|---|---|
| Bitcoin | A P2MR / taproot-style leaf, or an off-chain covenant record | Nobody on mainnet: script cannot verify PQ signatures or read a clock this way | BIP-360 not active; no PQ opcode |
| Solana | Next to a registry record (`["pq-key-registry", authority]`) | A program that verifies PQ signatures (issue #3) and then runs the VM | On-chain PQ verification cost; transaction size (see `pqai_budget.py`) |
| Zcash | The future recovery protocol's spend statement | A future PQ proof system | ZIP 2005 defines the note change, not the recovery protocol |
| Ethereum | Smart-account storage (ERC-4337 / EIP-7702 style) | `validateUserOp`, using EIP-8051/8052 precompiles if adopted, else a contract verifier | Precompiles are drafts; verifier gas |
| Tempo | Reported configurable-account key slots | The chain's account logic, if the reported design ships | Unconfirmed design |
| Midnight | A contract's public state | A circuit that checks the policy | PQ proving not shipped |

The interesting property is the **same commitment everywhere**: an owner can
publish one 32-byte value, and any auditor on any chain can lint the policy behind
it for escape hatches without trusting a chain-specific explainer.

## Boundaries

- The VM verifies no signature; the witness is "schemes the caller already verified".
- It binds no message, nonce, chain-replay domain or amount. A host that forgets
  to bind the message to `CHAIN(..)` and the account inherits replay risk.
- A classical path *outside* the policy (fee payer, upgrade authority, native
  Ed25519 transaction signature, a bridge) is invisible to the lint.
- `CHAIN` ids and the 0x8000 classical scheme range are PQai conventions, not
  registered anywhere else.
- Heights are each chain's own clock. A cross-chain policy that compares heights
  across chains is comparing different clocks.
