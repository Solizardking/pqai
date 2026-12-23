# Solana PQai

**Help build and test a path toward post-quantum authorization for Solana applications.**

What happens when a wallet needs new cryptography? How do its owners move safely,
keep a recovery path, and check what the program actually enforces? This is an open
working repo for answering those questions with code, shared vectors, and reproducible tests.

**Start here:** [contribution guide](CONTRIBUTING.md) · [five contribution tracks](https://github.com/Solizardking/pqai/issues) · [design](docs/design.md) · [cross-chain convergence](docs/convergence.md) · [poster + brand kit](docs/brand/)

[![checks](https://github.com/Solizardking/pqai/actions/workflows/ci.yml/badge.svg)](https://github.com/Solizardking/pqai/actions/workflows/ci.yml)

## Solana Quantum Readiness Challenges

Follow the [challenge track](challenges/quantum-readiness/README.md) and run the offline preparation report with `python3 scripts/quantum_readiness.py`. Local checks are not official challenge passes.

## Is your wallet's quantum migration leaving a back door open?

Bitcoin, Solana, Zcash, Ethereum, Tempo and Midnight are all converging on the same
plan: commit to PQ keys early, run hybrid for a while, close the classical path on a
schedule, keep a recovery key. The **bitSOL VM** writes that plan down once, as one
canonical ~50-byte policy with one 32-byte commitment, and **lints it for escape
hatches** on every chain. No dependencies, ten seconds:

```sh
python3 src/bitsol_vm.py demo
```

```text
== naive 'either' transition (common first attempt)
   policy:     any(sig(ed25519), sig(fn-dsa-512))
   solana    escape hatch OPEN    classical keys alone authorize from slot 0 onward (forever)

== hybrid until slot 400,000,000, then PQ-only, SLH-DSA recovery after 420,000,000
   solana    escape hatch CLOSED  no height lets classical keys alone authorize
               liveness gap: PQ keys alone cannot authorize slot 0 up to 400,000,000

== cross-chain: Bitcoin keeps Schnorr until block 1,000,000; Solana is PQ-only now
   bitcoin   escape hatch CLOSES  classical-only path ends at block height 1,000,000
   solana    escape hatch CLOSED  no height lets classical keys alone authorize
```

Lint your own: `python3 src/bitsol_vm.py lint "any(all(before(1000), sig(ed25519)), sig(ml-dsa-44))"`.
The lint is exact, not heuristic, and the [vectors](vectors/bitsol-vm-v1.json) pin
the wire format. It is a **reference interpreter**: it verifies no signature and
runs on no chain. Where each chain stands and how a commitment could be anchored
there: [convergence](docs/convergence.md).

## What you can use today

We adapted [solana-os-pq](https://github.com/Solizardking/solana-os-pq) as the code
foundation and preserved its Git history, Apache-2.0 license, registry, signature
library, Lean model and test vectors. Existing crate names and wire formats remain
unchanged so that renaming the project doesn't silently change anyone's keys.

| Component | Role in PQai | Important boundary |
|---|---|---|
| [`registry/`](registry/) | Solana-compatible program and interface for PQ key commitments | Stores commitments; does **not** check PQ signatures. Mutations use classical authority signatures. |
| [`registry/clawd-pq-registry-v1-compat`](registry/clawd-pq-registry-v1-compat) + [`registry/clawd-pq-registry-v1-program`](registry/clawd-pq-registry-v1-program) | Client and on-chain program for the official [Solana PQ Key Registry v1](https://github.com/solana-program/pq-key-registry) format | Byte-compatible with the official crates and program; experimental, unaudited, **not deployed**. Separate from the Clawd-format program above. |
| [`signatures/`](signatures/) | Host-side SLH-DSA, Falcon/FN-DSA and ML-DSA wrappers | A host verifier is not an on-chain verifier. Exact schemes and encodings matter. |
| [`formal/`](formal/) + [`vectors/`](vectors/) | Lean registry model and common Rust/Python/Lean vectors | The six inherited goals have proof bodies; the [named axiom audit](docs/validation.md#named-lean-axiom-audit) checks their dependencies. Model proofs are not proofs of deployed bytes. |
| [`src/bitsol_vm.py`](src/bitsol_vm.py) + [`vectors/bitsol-vm-v1.json`](vectors/bitsol-vm-v1.json) | bitSOL VM: canonical cross-chain PQ policy bytecode, commitment, evaluator and exact escape-hatch/liveness lint | Takes already-verified schemes as input; verifies no signature, binds no message, runs on no chain. |
| [`bitsol-vm/`](bitsol-vm/) | Rust twin of the bitSOL VM: `no_std`, no heap, depth/node-bounded validator, commitment and evaluator, tested against the same vectors as the Python | Reference code. Not deployed to any chain, no signature verification, unaudited. |
| [`integrations/pqsb`](integrations/pqsb) | Pinned [PQSB](https://github.com/Solizardking/PQSB) research and Bitcoin implementation | Bitcoin introspection/signing-work research, not a completed Solana port. |
| [`integrations/bunker-mode`](integrations/bunker-mode) | Original PQai model of vault policy modes, attester quorum, timelocked recovery and receipts | On-chain approval trusts an Ed25519 attester quorum; it does **not** verify PQ signatures. |
| [`integrations/bunkr`](integrations/bunkr) | Original synthetic signing-intent reference page | Classical multisig UX, not PQ protection. Not the upstream bunkr; no code copied. |
| [`integrations/molt`](integrations/molt) | Original pure-Python FN-DSA-512 verifier, checked against the repo vector and `fn-dsa` 0.4.0 intermediates | Verification only, draft profile, variable-time. No production or on-chain security claim. |

`integrations/pqsb` is a pinned Git submodule. `molt`, `bunker-mode` and `bunkr` are
original PQai scaffolds, not copies of any upstream project. None are wired together
into one wallet. [Integration status and exact revisions](docs/integrations.md).

The original requested sources are also available at [`upstream/molt`](upstream/molt),
[`upstream/bunker-mode`](upstream/bunker-mode) and [`upstream/bunkr`](upstream/bunkr),
pinned independently from the local implementations. Clone with submodules and run
`python3 scripts/check_upstream_pins.py` to check the source pins. Their own license
terms and trust boundaries are recorded in [the integration guide](docs/integrations.md).



## Solana PQ Key Registry v1 compatibility

PQai now speaks the official [Solana PQ Key Registry v1](https://github.com/solana-program/pq-key-registry) format alongside its own Clawd format:

- **Client** ([`registry/clawd-pq-registry-v1-compat`](registry/clawd-pq-registry-v1-compat), plus the dependency-free Python port [`src/pq_registry_v1.py`](src/pq_registry_v1.py)): seeded key derivation for all 11 v1 scheme IDs, the height-5 Merkle tree, wallet-bound roots and proofs, key files, update locks, PDA, 114-byte account and `Create`/`Update`/`Close` instructions. It passes all 18 NIST ACVP keyGen vectors and 200 round-3 Falcon-512 key pairs, and matches the official crates byte for byte.
- **On-chain program** ([`registry/clawd-pq-registry-v1-program`](registry/clawd-pq-registry-v1-program)): adapted from the official Apache-2.0 program. Its instructions, account, PDA and error codes 0-9 match the spec, with prefund-style `Create`, the update lock, and the NotTopLevel, ZeroRoot, ZeroLock and LockReused checks. 22 Mollusk tests pass, including the ported official tests and an end-to-end run against the official cross-implementation vectors. `cargo build-sbf` produces a 10,160-byte program.
- **Migration:** legacy Clawd Falcon keys do not reproduce v1 keys, so a v1 wallet derives v1 keys and registers a new root. See the [31-row compatibility matrix](docs/PQ-REGISTRY-V1-COMPAT.md).

```sh
cargo test --manifest-path registry/clawd-pq-registry-v1-compat/Cargo.toml
cargo test --manifest-path registry/clawd-pq-registry-v1-program/Cargo.toml
python3 -m unittest tests/test_pq_registry_v1.py
```

> The v1 program is experimental and unaudited, and it has no deployment or program ID yet. It has only been tested in Mollusk, and it needs a cluster with `create_account_allow_prefund` enabled.

## Run something in two minutes

You need Git and Python 3.10+ for these dependency-free checks:

```sh
git clone --recurse-submodules https://github.com/Solizardking/pqai.git
cd pqai
python3 scripts/clawd/check_vectors.py
python3 -m unittest discover -s tests -v
python3 src/pqai_budget.py
python3 src/bitsol_vm.py demo
python3 scripts/check_integrations.py
```

The budget tool estimates **legacy** Solana transaction bytes. It helps ask whether
an authorization can fit; it does not verify signatures or measure compute. Its
example sizes are attributed draft inputs, not new cryptographic benchmarks.
Current documentation distinguishes legacy/v0 and v1 limits; pin the format,
client and cluster before drawing a runtime conclusion.

For Rust and Lean contributors:

```sh
cargo test --workspace --all-features --release --locked --lib
cargo test -p clawd-pq-signatures --all-features --release --locked --test vectors
cd formal
lake build
lake exe conformance ../vectors/pq-key-registry-v1.json
```

[Full validation commands and limitations](docs/validation.md).

## The design we're exploring

Inspired by the [Bitcoin cryptography-upgrade discussion](https://delvingbitcoin.org/t/design-for-a-bitcoin-cryptography-upgrade/3338):

1. Commit to explicit, versioned authorization policies.
2. Explore a PQ-only path, a hybrid path requiring both signatures, and optional
   classical transition paths with clearly defined disabling rules.
3. Make recovery usable before a path needs to be retired.
4. Check the whole journey: valid authorization, state transition, and the actual
   destination-account effect. Publish the failing cases too.

This is a **Solana account/program research design**, not a Bitcoin BIP or an
adopted Solana upgrade. **P-521 is classical ECC, not post-quantum. SHRINCS is a
draft with nonstandard parameters, not itself a NIST-standardized algorithm.**
The supplied article's claimed cryptanalytic breakthrough is attributed, not
independently established here. [Sources and claim boundaries](docs/sources.md).

Application-level PQ authorization also cannot replace Solana's native Ed25519
transactions or validator cryptography by itself. A compromised program upgrade
authority or an alternate classical spending path can undo the intended protection.

## Everyone can contribute

| Your interest | A useful first contribution |
|---|---|
| New to crypto | Improve one explanation or reproduce a pinned source/result. |
| Solana / Rust | Add a negative authorization test or measure a pinned runtime path. |
| Cryptography | Review assumptions, parameters, signing state, and hybrid semantics. |
| Lean / verification | Close an explicit open goal or strengthen the code/model correspondence. |
| Wallets / design | Make recovery, signing intent and actual trust boundaries understandable. |
| AI tooling | Help generate reproducible tests and reviewable explanations; disclose assistance. |

The five contribution tracks are [policy design (#1)](https://github.com/Solizardking/pqai/issues/1),
[PQSB comparison (#2)](https://github.com/Solizardking/pqai/issues/2),
[Molt/runtime checks (#3)](https://github.com/Solizardking/pqai/issues/3),
[wallet recovery (#4)](https://github.com/Solizardking/pqai/issues/4), and
[Lean proofs (#5)](https://github.com/Solizardking/pqai/issues/5).

Pick one of the [five open tracks](https://github.com/Solizardking/pqai/issues),
comment with a small task, then submit a focused PR. No invitation is needed to
open an issue or PR. AI can assist contributors; it is not a source of cryptographic
truth and never needs your wallet seed. [How to contribute](CONTRIBUTING.md).

## Status and provenance

Research software; experimental and unaudited. The imported upstream deployment
records are historical claims, not a PQai deployment. This project has not deployed
a new program or made an existing Solana account quantum-safe.

Root code and original documentation: **Apache-2.0**. Included source modules retain
their own licenses and exclusions. See [LICENSE](LICENSE), [NOTICE](NOTICE),
[upstream README](docs/UPSTREAM-README.md), [integration licenses](docs/integrations.md),
and [governance](GOVERNANCE.md). The Bitcoin proposal's authors and referenced
projects are not represented as endorsing or collaborating on this adaptation.
