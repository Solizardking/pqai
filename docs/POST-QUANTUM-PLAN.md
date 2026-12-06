# Post-quantum plan for Clawd Chain

*Written 2026-12-04. Sources: Anza, "Solana's Post-Quantum Path In the AI
Era" (Sam Kim, 2026-12-03, read in full from anza.xyz on 2026-12-04); Agave
v4.3.2 source (sparse checkout of tag `v4.3.2`, commit `a2033000`); feature
accounts and `getVersion` read from `https://rpc.clawdchain.trade` on
2026-12-04 (slot ≈ 19,385,960). Anything not backed by one of these is marked
**unknown** or **proposal**.*

## 1. Where Clawd Chain stands today

| fact | evidence |
|---|---|
| Validator is Agave 4.3.2, feature-set 3383571666 | `getVersion` → `{"feature-set":3383571666,"solana-core":"4.3.2"}` |
| Alpenglow is active from slot 0 | feature `A1pengvuM6JEcyNuTnMqepBKhwHE3N6PmUrdATGawhJS` activated at slot 0 |
| Transaction v1 (SIMD-0385, 4,096-byte transactions) is active from slot 0 | feature `txv1aq4pp281K9um3tnPgkfX8UqtFT6wcVW3hNezGLL` activated at slot 0; `message/src/versions/v1/mod.rs`: `MAX_TRANSACTION_SIZE = 4096` |
| BLS pubkeys in vote accounts are active | feature `AnAP9zPV4KL7czAPQbFhpDKV2tx7g4UGNbK9wvXwjaRo` activated at slot 0 |
| Transactions, shreds and gossip are signed with Ed25519 | `perf/src/sigverify.rs` (`verify_packet`, `ed25519_verify`), `ledger/src/sigverify_shreds.rs` (`verify_shred_cpu`), `gossip/src/crds_value.rs` (`verify`) |
| Alpenglow votes and certificates are BLS12-381 | `votor-messages/src/certificate.rs`, `consensus_message.rs` (`solana_bls_signatures::Signature`) |
| Validator QUIC/TLS identity comes from the Ed25519 keypair | `tls-utils/src/quic_client_certificate.rs` (`new_dummy_x509_certificate` from a `Keypair`) |
| One validator (`G8n4…2HHR`) | `clawd-chain-cluster` constants; a second Helsinki host is planned, not running |

Anza's post says the same four signature sites exist on Solana (transactions,
block propagation, gossip with Ed25519; votes with BLS12-381) and that both
are vulnerable to a future quantum computer. Neither Ed25519 nor BLS is
affected by Anthropic's Nov 30 lattice result; that result targets the family
Falcon and ML-DSA belong to.

## 2. Anza's phases, as published

* **Phase 1, securing assets: by 2027-03-31.** The PQ Key Registry native
  program: a wallet derives PQ keys from its existing seed, commits a 32-byte
  Merkle root of them on chain, authorized by its current signature, with a
  refundable deposit (Anza quotes about 0.0014 SOL), replaceable or removable
  at any time. If Ed25519 breaks, the chain stops accepting Ed25519 and,
  possibly after a coordinated halt, validators use the registry to map each
  Ed25519 address to its PQ keys. Funds and addresses stay put. Anza also
  plans to raise the transaction size limit beyond 4,096 bytes in that
  deployment.
* **Phase 2, securing liveness: end of 2027.** Replace the cryptography
  validators rely on: Ax (hash-based, XMSS-style) for consensus votes
  ("Quantumglow"), Falcon-512 for transactions, block propagation and gossip,
  ML-KEM key exchange authenticated with Falcon for validator connections.
  Anza ran this on a private 8-validator prototype (≈18,400 TPS simple
  transfers on 2026-12-01) and lists its limits: simple workload, small
  cluster, signatures that don't aggregate, smallest lattice parameters.

**Not published (unknown as of 2026-12-04):** the registry's program id,
account layout, instruction encoding, Merkle construction and scheme ids;
Ax's byte-level spec and parameters; the transaction format for PQ
signatures; feature-gate ids; the new size limit.

## 3. What ships in this SDK now

| piece | crate | status |
|---|---|---|
| Scheme-agile signer trait + verify for SLH-DSA-SHA2-128s / SHAKE-128s (default), Falcon-512 (`falcon`), ML-DSA-44 (`ml-dsa`) | `clawd-pq-signatures` | experimental, unaudited; wraps RustCrypto `slh-dsa` 0.2.0 / `ml-dsa` 0.1.2 and `fn-dsa` 0.4.0 |
| Key derivation from the existing Ed25519 seed (HKDF-SHA512, per scheme and index) | `clawd-pq-signatures::derive` | proposal; vectors in `vectors/pq-signatures-v1.json` |
| Registry wire format: SHA-256 Merkle root over `(scheme_id, pk)` leaves, authority-bound commitment, inclusion proofs, `Register` / `Replace` / `Remove`, 120-byte record at PDA `["pq-key-registry", authority]`, reference processor | `clawd-pq-key-registry-interface` | deployed on Clawd Chain as `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD` (see §5a); vectors in `vectors/pq-key-registry-v1.json` (placeholder id `C1awdPQKeyRegistry1111111111111111111111111` retired) |
| On-chain registry program (SBF, upgradeable, no validator fork); LiteSVM tests | `clawd-pq-key-registry-program` | **live on Clawd Chain**, experimental, unaudited |
| Cluster constants and CLAWD units | `clawd-chain-cluster` | stable |

Measured sizes and rough speed on this box (one Intel Xeon vCPU, release
build, `cargo run --release -p clawd-pq-signatures --features all-schemes
--example measure`; orientation only, not a benchmark):

| scheme | pk B | sig B | keygen | sign | verify |
|---|---|---|---|---|---|
| Falcon-512 (`fn-dsa`) | 897 | 666 | 2.3 ms | 0.4 ms | 11 µs |
| SLH-DSA-SHA2-128s | 32 | 7,856 | 21 ms | 166 ms | 156 µs |
| SLH-DSA-SHAKE-128s | 32 | 7,856 | 100 ms | 761 ms | 701 µs |
| ML-DSA-44 | 1,312 | 2,420 | 0.2 ms | 0.2 ms | 109 µs |

Design decisions and why:

* **Hash-based first.** SLH-DSA is the default feature because its security
  rests only on hash functions, which matters after the lattice result. The
  catch is size: a 7,856-byte SLH-DSA-128s signature does **not** fit a
  4,096-byte v1 transaction. Falcon-512 (666 B) and ML-DSA-44 (2,420 B) do.
  Stateful hash-based schemes (XMSS/LMS, and Ax for consensus) are smaller
  but a signer that reuses a one-time index is broken; their ids are
  reserved (`0x0030`, `0x0031`, `0x0040`), not implemented.
* **Register several families at once.** A commitment may hold up to 8 keys,
  at most one per scheme, so a wallet can commit to Falcon *and* SLH-DSA and
  not bet on one family, which is what Anza describes.
* **Commitment binds the authority.** `commit = SHA256(tag ‖ authority ‖
  key_count ‖ root)`, so a commitment can't be replayed under another
  address and a proof must match the tree shape.
* **Derivation from the Ed25519 seed.** Anza derives from the seed phrase.
  This SDK derives from the 32-byte Ed25519 seed (the secret half of a Solana
  keypair file), so it works for wallets that only hold a keypair. A quantum
  attacker who solves the discrete log learns the Ed25519 *scalar*, which is
  `clamp(SHA-512(seed)[0..32])`; getting from that to the seed needs a
  SHA-512 preimage, so the PQ keys stay hidden under the same hash
  assumption. Falcon keygen from a seed is not standardized: a future
  `fn-dsa` release may derive a different key from the same seed (the
  vectors catch this). SLH-DSA and ML-DSA use the FIPS `*_internal` keygen
  from seed and are stable.
* **Deposit.** The record is 120 bytes, so the rent-exempt deposit under
  default rent is 1,726,080 lamports (0.00173 CLAWD). Anza's ≈0.0014 SOL
  implies a smaller record; the layout can shrink (drop slots and the
  discriminator) once Anza's format is known. The program must read the
  Rent sysvar, not hard-code this.

**This SDK does not make anything quantum-safe today.** No validator code
verifies these signatures. The registry program on Clawd Chain (§5a) only
stores commitments; it does not verify PQ signatures.

## 4. What needs a validator fork and feature gates

Clawd Chain runs stock Agave 4.3.2. Each item below means patching Agave
(a Clawd fork), adding a feature gate in `feature-set/src/lib.rs`, and
activating it on the cluster. The file paths are where the relevant code
lives in v4.3.2; the patches themselves are not written.

| # | change | Agave area (v4.3.2) | gate | depends on |
|---|---|---|---|---|
| A | **PQ Key Registry builtin** implementing `clawd-pq-key-registry-interface` (or Anza's format once published) | new program under `programs/`, registered in `builtins/src/lib.rs` (`BUILTINS`); program id baked in | new `clawd_pq_key_registry` feature | none. Could ship first as an SBF program with no fork at all |
| B | **PQ verify precompile** (signature in instruction data, like the Ed25519 / secp256r1 programs in this SDK) for Falcon-512 and ML-DSA-44, letting programs require a PQ signature checked against a registry commitment + inclusion proof | precompile verification path next to the existing Ed25519 program; instruction layout in this repo modelled on `ed25519-program/` | new feature | A for the commitment check |
| C | **Raise the transaction size limit** (needed for SLH-DSA in a transaction) | `message/src/versions/v1` (this repo) and packet / QUIC stream limits in `streamer/src/`, sanitization in `perf/src/sigverify.rs` | new feature | follow Anza's March value; **unknown** |
| D | **PQ transaction signatures** (Falcon-512 in the signature slot, address unchanged, key looked up via the registry) | `perf/src/sigverify.rs` (`verify_packet`), `core/src/sigverify.rs` / `sigverify_stage.rs`, transaction view/sanitization, fee accounting for larger signatures | new feature | A, C, and Anza's wire format (**unknown**) |
| E | **PQ shred signing** (Falcon-512 over the Merkle root of each FEC set) | `ledger/src/shred/merkle.rs`, `ledger/src/sigverify_shreds.rs` (`verify_shred_cpu`), `turbine/src/broadcast_stage.rs` | new feature; shred version change likely | Anza spec (**unknown**) |
| F | **PQ gossip signatures** | `gossip/src/crds_value.rs` (`verify`, `signable_data`), ping/pong | new feature | Anza spec (**unknown**) |
| G | **PQ validator connections** (ML-KEM + Falcon auth) | `tls-utils/src/`, `streamer/src/quic.rs`, `streamer/src/nonblocking/quic.rs` | likely none on chain; a node-software upgrade | rustls/quinn PQ support |
| H | **Ax consensus votes** replacing BLS12-381 | `votor/src/`, `votor-messages/src/` (certificates), vote account BLS key management in `programs/vote/src/vote_processor.rs` | new feature | Ax spec (**unknown**) |

## 5. Ordering for Clawd Chain

1. **Now (SDK only).** This repo: freeze the vector formats with the Lean
   client, get review of the derivation and commitment construction.
2. **Registry as an SBF program (no fork). DONE 2026-12-04, see §5a.** Implement
   `clawd-pq-key-registry-interface` as an ordinary on-chain program,
   test it on a local `solana-test-validator`, then deploy to Clawd Chain
   with a real keypair-based program id. This gives wallets something to
   register against before any validator change, and it is reversible.
3. **Track Anza's registry.** When Anza publishes the native program's
   format (target 2027-03-31), adopt it, migrate commitments (each owner
   re-registers; the SDK can produce both formats), and retire the Clawd
   program. If Anza's Agave release ships it behind a feature gate, Clawd
   Chain activates that gate instead of maintaining item A in a fork.
4. **PQ verify precompile (B)** on a fork, behind a gate, for apps that want
   PQ-authorized actions before the protocol switches.
5. **Phase 2 items (C–H)** only by following Anza releases. Re-implementing
   them in a private fork of a single-validator chain would diverge from
   upstream for little security gain; the safest path for a small chain is
   to stay on stock Agave and activate Anza's gates when they land.

## 5a. Registry program on Clawd Chain (deployed 2026-12-04)

| | |
|---|---|
| Program id | `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD` |
| Loader | BPF upgradeable loader (v3); ProgramData `7vte2Y9NpvKUjP52zgQG5M7vr2rwtRUEib3JfLAyBidk` |
| Upgrade authority | `4Q7P4iFSFFWcryjhN94Dua7HYsumxrav1Ewv5kmTxgr6` (bot hot test wallet) |
| Deployed | slot 19,392,805, tx `bcMk8FSTdS6tvXgA3DDeBvJnMfA9HRTSvEqJ15sAgcsaA2uRhUXtruCT7FQU18h3hvqfLbFq9GDCRhGwd5T7YtB` |
| Source | `clawd-pq-key-registry-program` (native Rust, ~75 KB `.so`) |
| Record | 120 bytes at PDA `["pq-key-registry", authority]`, deposit = rent-exempt minimum (1,726,080 lamports today) |

What it does: `Register` creates the record (authority signs and pays the
deposit; a pre-funded PDA is topped up, allocated and assigned instead),
`Replace` overwrites commitment + scheme list (authority signs), `Remove`
closes the record and refunds all its lamports to the authority. Errors are
`Custom(n)` with `n` from `clawd_pq_key_registry_program::processor::error_code`.

**Limits.** It only stores and commits keys:

* It does **not verify any PQ signature on chain** and cannot check that the
  commitment is a well-formed Merkle root over real keys (it never sees the
  keys). Authorization is the classical Ed25519 transaction signature, so a
  quantum attacker who can forge Ed25519 can also replace a record. The
  registry is only useful once something (off chain now, a precompile or
  Anza's Phase 1 later) checks PQ signatures against these commitments
  *and* freezes records registered before Q-day.
* One record per Ed25519 authority. Up to 8 scheme ids; reserved schemes
  (XMSS, LMS, Ax) are rejected.
* The upgrade authority is a hot test wallet; anyone holding it can change
  the program. Move it to a hardware key or a multisig, or make it immutable
  (`solana program set-upgrade-authority <id> --final`), before relying on it.
* Experimental and unaudited. Testnet chain, no value.

**Tests.** `clawd-pq-key-registry-program/tests/litesvm.rs` runs the built
`.so` in LiteSVM (happy path checked against the interface's reference
processor; unsigned authority, wrong-PDA, forged-record, double register,
replace/remove before register, bad data, wrong system program, pre-funded
PDA). It is part of `cargo test --workspace` (toolchain 1.97.1); a formal
Lean 4 model is in `formal/` (`docs/FORMAL-VERIFICATION.md`):

```sh
cargo-build-sbf --manifest-path clawd-pq-key-registry-program/Cargo.toml
cargo test -p clawd-pq-key-registry-program
python3 scripts/clawd/pq_registry_smoke.py <keypair.json>   # live end-to-end, ~15,000 lamports
```

Live smoke on 2026-12-04 (bot wallet, record `5jK2XeVftWVpyGrdGxNmvk2P7zWTim3Pf3EtTNdMYgJR`):
register `4MwZ1zRh8AgUnqLHWT2bPpr66Z6zD4LHk3horPrd2Js19zg7W5wnQHoGerg7BoZtcVRsXMP3PJ1xFUBBtEfxgvCF`,
replace `5Pi6zfdzDhrUBxh6fo6cqgSvwTYqzuk5jQm6VHKuFNEGwGLaY4hwPdRg36ZzTczP4dD9pHVsdD4nhcbqqaKMiGHe`,
remove `4wEuQx9mB7Hp8sfPMivCiXTA7EtkgqibnFVJSHQWKZyfYujYMYL5iAYHzcKx2j5qJp8focrKiyCgAEuGrqpwzEvC`.

**Upgrade** (upgrade-authority keypair required):

```sh
cargo-build-sbf --manifest-path clawd-pq-key-registry-program/Cargo.toml
solana -u https://rpc.clawdchain.trade program deploy \
  target/deploy/clawd_pq_key_registry_program.so \
  --program-id ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD --upgrade-authority <authority.json> --use-rpc
```

**Rollback.**

* To a previous build: redeploy the older `.so` with the command above
  (`solana program dump ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD old.so` first if you want a copy of the current one).
* To remove it entirely: `solana -u https://rpc.clawdchain.trade program close ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD --bypass-warning`
  with the upgrade authority. This refunds the ProgramData rent (~0.525 CLAWD)
  but **the program id can never be reused** and any open records become
  orphaned (their rent stays locked), so ask owners to `Remove` first.
* Nothing in the validator, genesis or feature set depends on the program,
  so neither step needs a restart.

## 6. Risks

* **Unaudited code.** The PQ crates and this SDK's wrappers have not been
  audited. FN-DSA (FIPS 206) is not final; `fn-dsa` says its encodings may
  change.
* **Format divergence.** Clawd's registry format is a proposal written before
  Anza's format was published. Expect to migrate.
* **Lattice risk.** Anthropic's Nov 30 result scales better than prior
  attacks; Anza still calls Falcon/ML-DSA secure at current parameters but
  recommends the strongest settings an application can support. Registering
  an SLH-DSA key alongside any lattice key hedges this.
* **Size and bandwidth.** SLH-DSA signatures don't fit v1 transactions;
  Falcon is ≈10× Ed25519 per signature; hash-based votes don't aggregate, so
  vote traffic grows with validator count (Anza notes 8 validators can't show
  this).
* **Single validator.** Today any fork or gate activation is one operator's
  decision and one machine's outage. Feature activation needs stake-weighted
  support once there are more validators.
* **Key handling.** Derived PQ keys are as secret as the Ed25519 seed. The
  SDK redacts them in `Debug` and zeroizes on drop where the underlying
  crates do, but it is not a wallet.
* **Live chain safety.** None of the steps above should be tried on the
  live validator before a local test validator run and a second validator to
  fall back on.

## 7. How a second validator fits

* It joins through gossip at `95.216.154.157:8000` with shred version 1106
  and the same genesis (`clawd-chain-cluster` constants).
* Any feature gate (A–H) must be supported by **both** validators' software
  before activation; activating a gate that one node doesn't know forks it
  off. Upgrade both nodes, then activate.
* With two validators, Alpenglow certificates are produced from both nodes'
  BLS votes today; under Ax (H) each vote is a separate hash-based signature,
  so certificate size grows linearly with validators.
* A second node is also the safe way to rehearse a forked build: run the
  fork on the second node with the gate inactive, confirm it follows the
  chain, then plan activation.

## 8. How the Lean client fits

The Lean client (`lean-solana-client`, pure Lean 4 compiled by `lsc`) already
has SHA-256, SHA-512 and Ed25519, byte-exact gossip (v1) and vote-transaction
encoding with vectors checked against independent Python constructions, and
a TPU/QUIC client (P0–P2 done, P3 gossip v1, P5 slice 1).

* **Registry vectors need only SHA-256** (`vectors/pq-key-registry-v1.json`):
  the Lean client can build and verify commitments and inclusion proofs and
  encode registry instructions now.
* **Key derivation needs HMAC-SHA512** on top of its SHA-512
  (`vectors/pq-signatures-v1.json` includes `derived_seed_hex`).
* **Verifying PQ signatures** would need SLH-DSA (SHA-256-based, the most
  natural next primitive given SHA-NI support) or Falcon in Lean. Not started.
* **Gossip.** The Lean gossip client's live runbook needs a host with a
  public IPv4 that can receive unsolicited UDP. Clawd Chain's entrypoint is
  now public (`95.216.154.157:8000`, shred version 1106), so the Lean client
  can attempt its four capture milestones against Clawd Chain instead of
  mainnet, once it runs on a host that meets that requirement.

## 9. Not done here

No validator code and no feature gate. The only on-chain change is the
ordinary registry program in §5a (deployed with a normal transaction; the
validator, ledger and host were not touched).
