# Integrating the PQ key registry

*For wallet, dapp and verifier developers. The registry is experimental and
unaudited; do not protect funds with it. Design and rationale:
[POST-QUANTUM-PLAN.md](POST-QUANTUM-PLAN.md), especially §5a.*

## What it is — and is not

The registry stores **one commitment per Ed25519 authority**: a 32-byte
SHA-256 Merkle commitment over the authority's post-quantum (PQ) public
keys. It never sees the keys and it **does not verify PQ signatures on
chain**. Authorization for every write is the authority's ordinary
Ed25519 transaction signature. The registry is useful to a verifier that
checks, off chain (today) or via a future precompile / Anza Phase-1
deployment, that a presented PQ key was committed by the authority —
ideally from a record written before Ed25519 is at risk.

## Deployment status (read this first)

| | |
|---|---|
| Program id | `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD` (`PROGRAM_ID` in `clawd-pq-key-registry-interface`) |
| Live on | **Clawd Chain only** — deployed 2026-12-04 as an upgradeable BPF (loader v3) program, slot 19,392,805; see POST-QUANTUM-PLAN.md §5a for the deployment tx and ProgramData account |
| Live on Solana devnet | `42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj`, a test deployment since 2026-12-05. See [DEVNET-DEPLOY.md](DEVNET-DEPLOY.md) and the [raw receipts](../receipts/devnet/). CI rebuilds it from the deployed source and gets the same bytes. It is not the separate Solana v1 program in `registry/clawd-pq-registry-v1-program`, which has never been deployed |
| Retired placeholder | `C1awdPQKeyRegistry1111111111111111111111111` was never deployed; do not use it |

The devnet program is for tests only. A mainnet deployment is a separate decision
(program ID and upgrade authority). Nothing in this document
implies the Clawd Chain program id controls an account on any Solana
cluster. The wire formats below are cluster-agnostic: they are the
formats a Solana deployment would use unchanged.

Known deployment caveat: the Clawd Chain deployment's upgrade authority
is a hot test wallet (POST-QUANTUM-PLAN.md §5a). Until it moves to a
hardware key / multisig or the program is made immutable, the program
code — and therefore every record's meaning — can be replaced by that
key's holder.

## Accounts

One record account per authority, a PDA:

```text
seeds = ["pq-key-registry", authority_pubkey]   program = PROGRAM_ID
```

Rust: `clawd_pq_key_registry_interface::find_record_address(&authority)`.
TypeScript (Solana Kit):

```ts
const [record] = await getProgramDerivedAddress({
  programAddress: PROGRAM_ID,
  seeds: [getUtf8Encoder().encode("pq-key-registry"), authority.bytes],
});
```

(`@solana/web3.js`: `PublicKey.findProgramAddressSync([Buffer.from("pq-key-registry"), authority.toBuffer()], programId)`.)

### Record layout — fixed 120 bytes

| off | len | field |
|---:|---:|---|
| 0 | 8 | discriminator `CLWDPQKR` |
| 8 | 1 | version `1` |
| 9 | 1 | key_count `1..=8` |
| 10 | 6 | reserved, zero |
| 16 | 32 | authority (Ed25519 pubkey) |
| 48 | 32 | commitment (see below) |
| 80 | 16 | scheme ids, `8 × u16` LE, ascending, zero-padded after key_count |
| 96 | 8 | deposit_lamports (u64 LE) |
| 104 | 8 | registered_slot (u64 LE) |
| 112 | 8 | updated_slot (u64 LE) |

Decoding is strict: wrong length, discriminator, version, non-zero
reserved/padding bytes, or an invalid scheme list are all rejected.
Rust: `RegistryRecord::unpack(&account.data)`. The account's lamport
balance is the rent-exempt minimum for 120 bytes at registration
(1,726,080 lamports under the default Rent sysvar — always read the
cluster's Rent sysvar, do not hard-code it) and can later exceed the
stored deposit if anyone sends the account lamports.

## Instructions

Data: `Register`/`Replace` = `tag:u8 ‖ commitment:32 ‖ key_count:u8 ‖
key_count × scheme_id:u16 LE`; `Remove` = `tag:u8` only. Trailing bytes
and unknown tags are rejected.

| tag | instruction | accounts |
|---:|---|---|
| 0 | Register | 0 authority (signer, writable, pays deposit) · 1 record PDA (writable) · 2 system program |
| 1 | Replace | 0 authority (signer) · 1 record PDA (writable) |
| 2 | Remove | 0 authority (signer, writable, receives refund) · 1 record PDA (writable) |

Semantics:

* **Register** creates the record and stores `deposit_lamports` = the
  rent-exempt minimum. If the PDA was pre-funded (anyone can send it
  lamports before it exists), the authority only pays the shortfall;
  the program tops up, allocates and assigns it. Fails with
  `AlreadyRegistered` if the record account is program-owned or
  non-empty.
* **Replace** overwrites commitment + scheme list and bumps
  `updated_slot`; `authority`, `deposit_lamports` and `registered_slot`
  are preserved; no lamports move.
* **Remove** closes the record and refunds the record account's
  **entire balance** to the authority — the stored deposit plus any
  extra lamports it received. Afterwards the authority may register
  again.
* Extra accounts beyond those listed are ignored by the program.

Errors surface as `ProgramError::Custom(n)` with `n` from
`clawd_pq_key_registry_program::processor::error_code` (0 `NoKeys` …
13 `InsufficientDeposit`; the full mapping is in that function and in
`clawd-pq-key-registry-interface`'s `RegistryError`).

Rust builders (they derive the PDA and set `PROGRAM_ID` for you):
`instruction::register(authority, commitment, schemes)`,
`instruction::replace(...)`, `instruction::remove(authority)`.

TypeScript instruction data for Register (Replace is identical with
tag `1`; Remove is `[2]`):

```ts
function registerData(commitment: Uint8Array, schemes: number[]): Uint8Array {
  const data = new Uint8Array(34 + 2 * schemes.length);
  data[0] = 0; // tag: Register
  data.set(commitment, 1);
  data[33] = schemes.length;
  schemes.forEach((s, i) => {
    data[34 + 2 * i] = s & 0xff;
    data[35 + 2 * i] = s >> 8;
  });
  return data;
}
```

## Schemes

Registrable scheme ids (u16): `0x0001` FN-DSA-512 / Falcon-512
(pk 897 B), `0x0010` SLH-DSA-SHA2-128s (pk 32 B), `0x0011`
SLH-DSA-SHAKE-128s (pk 32 B), `0x0020` ML-DSA-44 (pk 1,312 B).
A commitment covers 1–8 keys, at most one per scheme, in strictly
ascending scheme-id order. FN-DSA-1024 (`0x0002`), XMSS (`0x0030`),
LMS (`0x0031`) and Anza Ax (`0x0040`) are reserved and rejected.

## The commitment

```text
leaf   = SHA256("clawd-pqkr-v1:leaf" ‖ scheme_id:u16 LE ‖ pk_len:u32 LE ‖ pk)
node   = SHA256("clawd-pqkr-v1:node" ‖ left ‖ right)
root   = Merkle root over leaves in ascending scheme order; a level with
         an odd count carries its last node up unchanged (never duplicated)
commit = SHA256("clawd-pqkr-v1:root" ‖ authority:32 ‖ key_count:u8 ‖ root)
```

`commit` is what Register/Replace store. Rust:
`authority_commitment(&authority_bytes, &keys)` in
`clawd-pq-key-registry-interface`. Byte-exact vectors for other
languages are in `vectors/pq-key-registry-v1.json` (with a checker in
`scripts/clawd/check_vectors.py`).

## End-to-end flow (wallet / dapp)

1. **Derive PQ keys** from the wallet's existing 32-byte Ed25519 seed —
   `clawd-pq-signatures` (`PqKeypair::derive(seed, scheme, index)`,
   HKDF-SHA512 per scheme/index). One seed backup restores every scheme.
2. **Compute the commitment** over the chosen keys (above).
3. **Register**: build `instruction::register(...)`, put it in a
   transaction signed by the authority's Ed25519 key, submit via the
   cluster RPC. Cost ≈ the 120-byte rent-exempt deposit (refundable).
4. **Read back**: fetch the record PDA account, `RegistryRecord::unpack`
   it, and check `authority`, `commitment` and `schemes` match what you
   sent.
5. **Rotate** with `Replace` (new key set → new commitment) whenever a
   scheme is added/dropped or a key is compromised; **Remove** to close
   the record and reclaim the full balance.
6. **Runnable Rust walk-through** of steps 2–5 (offline, no signing):
   `cargo run -p clawd-pq-key-registry-interface --example client_flow`.
   A live end-to-end smoke script against Clawd Chain is
   `scripts/clawd/pq_registry_smoke.py`.

## Verifying a key off chain

A verifier who is presented with a PQ public key and needs to know the
authority committed to it:

1. Fetch the record PDA for the claimed authority; unpack it.
2. Rebuild or receive an inclusion proof for the key
   (`commitment::inclusion_proof` on the prover side; wire format in
   `commitment.rs`).
3. Check `verify_inclusion(&authority, &record.commitment, &key, &proof)`.
   It recomputes the leaf, folds the proof (whose shape is canonically
   checked), and compares the authority-bound commitment.
4. Only then verify the PQ signature itself with the scheme's verifier
   (e.g. `clawd_pq_signatures::verify`). Step 3 binds the key to the
   authority; step 4 binds the message to the key. Neither alone is
   sufficient.

## Open decisions (not implementer choices)

* **Solana deployment**: whether/where to deploy, under which program
  id, and with what upgrade authority. Until then, Solana-side code is
  integration-ready but has no live program to talk to.
* **Upgrade-authority hardening** for the existing Clawd Chain
  deployment (hardware key / multisig / immutable).
* **Anza's official registry format** is unpublished as of 2026-12-04;
  if it differs, expect a migration / re-registration (see
  POST-QUANTUM-PLAN.md §5).
