# clawd-pq

Post-quantum cryptography for the Clawd ecosystem, in one place: a deployed
PQ key-registry program, a scheme-agile PQ signature crate, and a
hand-written Lean 4 formal model of the registry — tied together by
byte-exact conformance vectors that three independent implementations
(Rust, Python, Lean) all consume unchanged.

> **⚠ EXPERIMENTAL AND UNAUDITED. Do not protect funds with this code.**
> The registry stores **commitments** to post-quantum public keys. It does
> **not** verify post-quantum signatures, and nothing in this repository
> claims it does. No chain in this stack verifies PQ signatures today.
> The signature crate is a derivation/encoding agreement layer for
> wallets, test harnesses and the Lean client — ahead of any on-chain
> verification, not instead of it. Every claim below is scoped to what
> the artifacts in this repo actually establish, and the open items are
> listed as openly as the proved ones.

## Deployed

| Deployment | Address / URL | Status |
|---|---|---|
| PQ key registry — **Clawd Chain** | `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD` | Live since 2026-12-04. Upgrade-authority transfer to a 2-of-3 Squads multisig vault is prepared, not yet executed. |
| PQ key registry — **Solana devnet** | `42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj` | Deployed 2026-12-05 (deploy sig `4nxGDwRfxyB45d6wnKvtPYxaGkdN3q4fSWio26mWxyAe1PNZjVfhG7HN7S8JjuhXWkW45dKEAd1Mhx8eL5jgeHpe`); Register → Replace → Remove smoke test passed end-to-end on chain. Full record: [docs/DEVNET-DEPLOY.md](docs/DEVNET-DEPLOY.md). |
| Soltoshi Shield | [shield.clawdchain.trade](https://shield.clawdchain.trade) | Page live (Clawd Chain testnet, unaudited). The Shield vault — whose authority rotations register fresh WOTS+ commitments in this registry as a post-quantum recovery covenant — is built and locally tested but **not yet deployed**. See [docs/SHOWCASE.md](docs/SHOWCASE.md). |

## What's here

```
registry/     the on-chain program + its interface crate (the deployed code's source)
signatures/   clawd-pq-signatures: SLH-DSA / Falcon-512 / ML-DSA-44 from one Ed25519 seed
formal/       the Lean 4 model of the registry (Lean v4.36.0, core Lean only, no Mathlib)
vectors/      byte-exact test vectors shared by Rust, Python and Lean
scripts/      the stdlib-only Python vector checker
docs/         formal-verification map, PQ plan, integration guide, deploy record, showcase
```

## The registry

`clawd-pq-key-registry-program` gives every authority one record PDA
(seeds `[RECORD_SEED, authority]`) holding a 120-byte record: a Merkle
commitment over that authority's post-quantum public keys, the scheme ids,
and the rent deposit. Three instructions — **Register**, **Replace**,
**Remove** — and no initialize step. Remove closes the record and refunds
the account's entire balance to the owner.

The design is deliberately small, and its limit is deliberate too: the
program anchors *which PQ keys an authority has committed to*, so the
commitment exists on chain **before** it is needed. It does not inspect
the commitment's contents and does not verify PQ signatures. Source:
[`registry/`](registry/) (program + interface crates, plus the devnet
smoke-test script that ran against the deployed program).

## Signatures

`clawd-pq-signatures` is scheme-agile: one `PqSigner` trait and `verify()`
over three schemes, with every key derived from a single existing Ed25519
32-byte seed via HKDF-SHA512 (per scheme and index) — one backup restores
every scheme's keys.

| Feature | Scheme | Public key | Signature | Notes |
|---|---|---:|---:|---|
| `slh-dsa` (default) | SLH-DSA-SHA2-128s, SLH-DSA-SHAKE-128s | 32 B | 7,856 B | FIPS 205; hash-based, stateless. The signature does **not** fit a 4,096-byte Transaction v1. |
| `falcon` | Falcon-512 (via `fn-dsa` 0.4) | 897 B | 666 B | FN-DSA (FIPS 206) is not final; encodings may change. |
| `ml-dsa` | ML-DSA-44 | 1,312 B | 2,420 B | FIPS 204. |

The underlying implementations are maintained RustCrypto / Thomas Pornin
crates; neither they nor this wrapper have been audited for this use.
Details: [`signatures/`](signatures/).

## Formal model

[`formal/`](formal/) is a hand-written Lean 4 model of the deployed
registry program and its wire formats — state, calls, the `step` transition
(Register / Replace / Remove), record encoding, and the Merkle commitment.
A proof about it is a proof about the model; the definition↔Rust mapping
and the conformance harness below are what tie it to the code. It is not
a proof about the deployed bytes.

**Theorem ledger (counted from the sources in this repo): 35 theorem
statements — 29 proved, 6 open (`sorry`).**

- `PqRegistry/Theorems.lean`: 25 statements, 24 proved, 1 open.
- `PqRegistry/Serialization.lean`: 10 statements, 5 proved, 5 open.

The six open goals, by name:

1. `Theorems.step_preserves_deposit_backed` — every record's PDA holds
   ≥ its deposit, preserved across steps (needs PDA injectivity; PDAs
   never sign).
2. `Serialization.readLe_leBytes` — little-endian round trip.
3. `Serialization.decode_encode` — `unpack(pack(r)) = r` for well-formed `r`.
4. `Serialization.encode_decode` — `pack(unpack(b)) = b` (canonical encoding).
5. `Serialization.decode_wf` — decoded records are well formed.
6. `Serialization.unpack_pack` — instruction round trip.

One dependency worth knowing: the refund theorem
`remove_transfers_entire_balance` is proved **given** the `DepositBacked`
invariant — and the preservation of that invariant is open goal #1. The
full property table, the Rust↔Lean mapping, and the model's stated
assumptions (abstract PDA derivation, Rent/Clock as inputs, monotonic
clock for the `updated_slot` property) are in
[docs/FORMAL-VERIFICATION.md](docs/FORMAL-VERIFICATION.md).

**Aristotle:** an Aristotle run over these Rust crates is recorded in the
clawd-chain-sdk history (run `53cc44c7`): **0 proved / 0 refuted / 12
unresolved**. The Lean model above is hand-written; it is not an
Aristotle product, and no result is claimed from that run.

## Conformance

One vector file, three implementations, no drift:

- `vectors/pq-key-registry-v1.json` is consumed unchanged by the Rust
  tests, the stdlib Python checker, and the Lean conformance runner —
  which recomputes leaf hashes, Merkle roots, commitments (with its own
  SHA-256), record bytes and instruction data, and checks that invalid
  instruction data is rejected with the same error as Rust.
- `vectors/pq-signatures-v1.json` pins the signature crate's derivation
  and encodings.

Run them:

```sh
cargo test --workspace                                   # Rust (Lean conformance skips without lake; CLAWD_REQUIRE_LEAN=1 makes that a failure)
python3 scripts/clawd/check_vectors.py                   # Python, stdlib only
cd formal && lake build && lake exe conformance ../vectors/pq-key-registry-v1.json
cargo test -p clawd-pq-key-registry-program --test litesvm   # the program itself, in LiteSVM (needs the Solana CLI tools)
```

## Roadmap

- **Close the six `sorry`s** — the model's open goals are the next proof
  work, tracked as Clawd Lean v0.1 item C5 (the model is adopted there as
  `Clawd.PqRegistry`, conformance green).
- **Converge under Clawd Lean** — this repo's components are the PQ
  corner of the Clawd Lean stack (canonical workspace, pinned
  dependencies, unified proof pipeline).
- **Mainnet** — a separate decision, not pre-committed by anything here;
  any mainnet birth sets a hardware/multisig upgrade authority at deploy
  time.
- **On-chain PQ signature verification** — does not exist in this stack
  today. The registry-first order is deliberate: commitments anchored
  now, verification when the runtime work lands.

## Provenance

Assembled 2026-12-06 from the fleet's own work: the crates, formal
model, vectors and docs originate in `Solizardking/clawd-chain-sdk`
@ `a0c471a7` (copied with attribution; that repo remains their upstream
home), and the devnet deployment + smoke test come from the PQ registry
deployment work of 2026-12-05. Layout adjustments made for this repo —
four relative-path fixes in test files and the signatures crate's
manifest (crate locations changed), a root workspace manifest covering
the three crates, and an updated Aristotle section in
`docs/FORMAL-VERIFICATION.md` (the SDK original predates the recorded
run). No source logic was changed. No keypairs, credentials or `.env`
files are in this tree; the full tree was secret-scanned before commit.

## License

Apache-2.0 — see [LICENSE](LICENSE).
