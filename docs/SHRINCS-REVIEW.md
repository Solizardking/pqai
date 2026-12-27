# SHRINCS notes: independent review (PQ-02)

**Status:** independent review, 2026-12-24. For [Crust #339](https://github.com/Solizardking/Crust/issues/339), slot PQ-02. This is a source and arithmetic check. It is not a cryptographic review or an audit, and no upstream author has endorsed it.

**Result:** every size and count the notes quote from the draft is correct. Four statements are wrong, five are imprecise, and the state requirements miss six points. The one to fix first is F1: two places say the counter must be saved before a signature is *released*. The draft requires it before the signature is *computed*.

## What was checked

| Source | Pinned at | SHA-256 (LF line endings) |
| --- | --- | --- |
| BIP 363 v0.2.0, `bip-0363.md` | SHRINCS/bips `19e39029` | `23cbc91d65e6e42c0313cf5f304dd85a869c4a985e6213a3f74c7eb6984e5e1b` |
| Reference code, `bip-0363/impl/shrincs.py` | same | `cd481acc116bab3ada824498389e76735ca4a8f0beccfa7ee0fb8ab22228778a` |
| State guide, `bip-0363/docs/state.md` | same | `d06abc0f17f6ff53b45d482ba86ab5730907bacb6b995faa9999543d9f81964e` |
| `SHRINCS-EVIDENCE-MATRIX.md` ("matrix") | pqai `35b60b9e` | `ee45e4c1dc5bdf749beb5b3faaca8351ba4c19cae7fd7cdae1d6bd4dcbe857f2` |
| `SHRINCS-RESEARCH.md` ("research note") | pqai `35b60b9e` | `a1806e6838dfc47423f09f14c13de0ed1ff694e6099ccf4533a667d333ad29a1` |
| `SHRINCS-STATE-REQUIREMENTS.md` ("requirements") | bunker-mode `328bbf67` | `67da585d9f23db2b2ffef8087cb5b510f2a6e9b177ed7892c9d276a1f7b9f165` |
| `ShrincsState.lean` | Crust `9582b20b` | `8b9f12854dd3edc02a8173e7429692ae59c3493693d59c956daffd15d1f19b75` |

`BIP:n` below means line n of `bip-0363.md` at that pin. `src/shrincs_sizes.py` (pqai #39, still a draft) was not used.

Kinds of evidence, kept apart:

- **Proof:** only the theorems in `ShrincsState.lean`, about its abstract model. This review adds none.
- **Exhaustive check:** the leaf positions of two small trees (5 and 16 counters).
- **Samples:** 12 stateful signatures at chosen depths and one stateless signature, all for one 32-byte message.
- **Calculation:** the remaining sizes and counts, from formulas.

## Findings

### Wrong

**F1. Saving before release is too late.** Matrix lines 29 and 36 say the counter is persisted "before a signature is released" and "before any signature is emitted". The draft says to increment it in persistent storage "*before* computing an FXMSS signature" (BIP:3035). The state guide gives the reason: a signature that was computed but never released can still leak locally. Requirement S2 already has the right order. (NIST SP 800-208, section 8.1, only asks for this before a signature is exported. The draft is stricter.)
*Fix:* say "before a signature is computed" in both places.

**F2. A verifier cannot keep a "highest index" mark as described.** Requirements line 45 suggests recording "the highest one-time index" and rejecting lower ones. Matrix line 46 has the same idea in short form, a "leaf high-water mark". A signature carries the leaf height and leaf index, not the signer's counter. In an unbalanced tree of depth 4, counters 0 to 4 give these leaf indices (measured):

| Counter | 0 | 1 | 2 | 3 | 4 |
| --- | --- | --- | --- | --- | --- |
| Leaf depth | 1 | 2 | 3 | 4 | 4 |
| Leaf index | 1 | 1 | 1 | 1 | **0** |

The rule would reject the valid last signature and would not catch a replay among the first four. The public key does not reveal the tree shape, so a verifier cannot convert the position into a counter: depth 4, index 0 is counter 4 in this tree and counter 0 in a balanced tree of depth 4 (measured).
*Fix:* record the used `(leaf height, leaf index)` pairs and reject a repeat. As the notes say, this still does not replace signer state.

**F3. "Only implementation is a naive Python reference" is not what the authors state.** Matrix line 14 marks this "Stated by the authors". The draft describes its own reference code that way (BIP:3432) and does not say it is the only one. A search on 2026-12-24 found others. None of them was run or reviewed here:

| Repository | What its README says |
| --- | --- |
| [AppliedPQC/shrincs-rs](https://github.com/AppliedPQC/shrincs-rs) | Full Rust implementation at an upstream commit of 2026-12-18, no audit |
| [21Fruits/shrincs-c](https://github.com/21Fruits/shrincs-c) | Full C implementation, follows an earlier commit of the draft (`4a01ad5`), not reviewed |
| [phoebeorf/shrincs-go](https://github.com/phoebeorf/shrincs-go) | Go, verification only |
| [bitcoin-hashstone/shrincs-native](https://github.com/bitcoin-hashstone/shrincs-native) | Native verifier, unaudited |
| [SHRINCS/libshrincs](https://github.com/SHRINCS/libshrincs) | WOTS+C part only, with machine-checked proofs |
| [BlockstreamResearch/shrincs-cpp](https://github.com/BlockstreamResearch/shrincs-cpp) | C++, follows a separate Blockstream specification, not production-ready |

*Fix:* "The draft ships only a naive Python reference. Other public code exists, some of it partial or for another version of the scheme. None of it was reviewed here."

**F4. A first conformance study can start now.** Matrix line 13 says it cannot, because comprehensive vectors are missing. Research note line 40 has the same block. It is true that the draft still lists them as TODO (BIP:3434). But:

- The reference code is the normative source (BIP:3432) and exists "to generate test vectors" (BIP:3438).
- [devdavidejesus/shrincs-test-vectors](https://github.com/devdavidejesus/shrincs-test-vectors) publishes 756 cases for exactly this pin, `19e39029`. They come from a separate implementation. Its README says they are checked daily against the reference code and against C++, C and Go verifiers. Grok ran them for this review in its own sandbox, at `2430ef31` against the pinned reference code. We checked the file hashes it reported, but did not repeat the run:

  | Run | Result |
  | --- | --- |
  | Main set | 719 of 719 checks pass |
  | Large set, verification only | 27 of 27 checks pass, 10 key generation and signing checks skipped |
  | Negative control: one wrong leaf index in the reference code | fails as it should, 703 of 719 |

These are third-party vectors, not upstream ones, so this is a start and not a complete conformance result.
*Fix:* "No comprehensive upstream vectors yet. A first study can use the reference code and the public third-party vectors, labelled as such." If waiting is a project decision, the notes should say so.

### Imprecise

**F5. The width of the index field follows the leaf depth, not the index.** Matrix line 11 gives 548 + 16 × (depth − 1) "while the index fits one byte". In an unbalanced tree the index at depth 9 is still 1, but the field is already 2 bytes, so the signature is 677 bytes, not 676. The exact size is 531 + ceil(min(depth, 32) / 8) + 16 × depth. This was measured at 12 depths. The research note words it correctly.

**F6. The one-time rule covers the context too.** Requirements lines 9 and 29 speak of a different *message*. The draft forbids signing different `(message, ctx)` pairs with one counter (BIP:3214). The same message under two contexts is also reuse. S3 is safer without the condition: a burned index is never used again, not even for the same message. NIST SP 800-208 (section 8.1, footnote 9) warns that repeating the same signature with one key is open to fault attacks.

**F7. "The draft requires rollback-resistant signer state" is too strong.** Research note line 39. The draft says signers are "highly encouraged" to use it (BIP:3039). The state guide says wallets "must" when there is only one storage site. Keeping it as a PqAI requirement is sensible, but it is stricter than the draft.

**F8. The cached-midstate remark is right, but the cited counts do not state it.** Matrix line 45 says the published counts assume a cached midstate. The draft pads `pk_seed` for that cache (BIP:506) and recommends using it (BIP:1259), but its verification table (BIP:113–116) does not say the counts assume it. We confirmed it by counting: 255–509 only comes out if the first block, the padded `pk_seed`, is not counted. Without that cache the work nearly doubles:

| Verification, SHA-256 compressions | Published (cached) | Not cached |
| --- | --- | --- |
| Stateful | 255–509 | 498–1,006 |
| Stateless | 467–2,792 | 883–5,533 |

The right-hand column is the relevant one for a syscall without midstate support. These are compressions, not compute units. All counts assume a 32-byte message and an empty context (BIP:106). The signer controls where in the stateless range a signature falls (BIP:119), so a verifier must budget for the maximum.

**F9. Two comments in `ShrincsState.lean` say more than the theorems.** `persisted_before_release` is described as "persist, then sign", but the model has no event for computing a signature. It therefore cannot tell apart the two orders in F1. `exhausted_refuses` covers `reserve` only. The model does reach `next = cap` before the last signature is released, but its counter is an unbounded number. The fixed-width problem in M1 cannot appear in it.

### Missing from the state requirements

- **M1. Record exhaustion before the last signature.** If the counter cannot go one higher, exhaustion must be saved *before* signing with the last value (BIP:3036). S5 gives no order. Example: a one-byte counter at 255 has no 256, so a crash after signing leaves 255 looking unused. Acceptance test 5 has no crash during the last signature, so it would miss this.
- **M2. Faults on the stateless path.** Where hardware faults are a concern, countermeasures are a MUST (BIP:3406). Verifying the signature before release does not detect such a fault (BIP:3404). This matters because the stateless path is the recovery path.
- **M3. A counter pushed upwards.** S1 only covers lowering and cloning. The draft forbids any other change (BIP:3038). Raising it does not cause reuse, but it skips one-time keys, makes the next unbalanced-tree signature larger, or forces the stateless path.
- **M4. Pruned hypertrees.** A signer that uses hypertree pruning must use the same pruning when it regenerates the key (BIP:417). This belongs in R1 (restore from seed) and S7 (regenerate and compare).
- **M5. The tree structure is untrusted input.** It must come from a trusted source or be validated (BIP:3085, 3208). A forged depth can make key generation or signing too expensive to finish. This matters for S7, because the import check itself runs key generation.
- **M6. Keys without a stateless path.** The draft allows disabling the stateless component. Such a key cannot sign at all once its state is lost (BIP:3002), so R1 has no fallback. The requirements should exclude these keys.

## Confirmed

- Draft status, v0.2.0, assigned 2026-12-15, licence CC0-1.0 OR MIT. The head of bitcoin/bips PR 2407 was still `19e39029` on 2026-12-24.
- Public key 48 B, stateful signature 548–4,615 B, stateless signature 5,777 B: calculated from the parameters and measured with the reference code.
- Verification counts 255–509 (stateful): calculated for both ends and measured. 467–2,792 (stateless): calculated. One measured signature took 1,577, inside that range and consistent with the formula for its chain steps.
- Stateless parameters d=5, h'=9, a=13, k=10, budget 2^40. EUF-CMA only, proof in progress, message binding about 2^70.
- "A small stateful signature may fit one legacy transaction": signature plus public key stay within 1,232 bytes up to leaf depth 40. The rest of the transaction needs space too, so the real limit is lower.
- Scheme IDs in the matrix match the pqai code and its v1 compatibility table.
- Requirements S2, S4, S6 and R3 match the draft. S7 matches apart from M4 and M5, R1 apart from M4 and M6.
- The 4,096-byte v1 limit in the matrix is the current one. [SIMD-0742](https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0742-increase-txv1-size-limit.md) (status Draft) proposes 8,192 bytes. If it is activated, "staging is required" needs another look.
- `ShrincsState.lean` compiles on Lean 4.36.0. Its theorems use only `propext` and `Quot.sound`, with no `sorry`. They hold for one abstract signer whose restores are always detected, as the matrix says.

## Comparison

P = published, C = calculated, M = measured here.

| | SHRINCS (BIP 363 draft) | ML-DSA-44 | SLH-DSA-SHA2-128s | Source |
| --- | --- | --- | --- | --- |
| Public key | 48 B (P, M) | 1,312 B (P) | 32 B (P) | BIP:87; 204 Table 2; 205 Table 2 |
| Secret key | 82 B, plus the counter (P) | 2,560 B, or a 32 B seed (P) | 64 B (C, 4n) | BIP:3077; 204 Table 2, p. 16; 205 p. 9 |
| Signature | 548–4,615 B stateful, 5,777 B stateless (P, C, M) | 2,420 B (P) | 7,856 B (P, C) | BIP:88–89; 204 Table 2; 205 Table 2 |
| NIST category | targets 1 (P) | 2 (P) | 1 (P) | BIP:24; 204 p. 15; 205 Table 2 |
| Status | Draft BIP, not a NIST standard (P) | FIPS 204, final, 2024-08-13 (P) | FIPS 205, final, 2024-08-13 (P) | BIP:11–13; FIPS covers |
| Signer state | Counter for the stateful path, none for the stateless path (P) | None in the algorithm interface (our reading; FIPS 204 has no explicit statement) | None (P) | BIP:58, 65; 205 p. 7 |
| Signatures per key | Stateful: 256 for an unbalanced tree of depth 255, up to 2^32 balanced. Stateless: 2^40 (P) | No limit stated | 2^64 (P) | BIP:67, 140, 363–364; 205 p. 43 |
| Recovery from a seed | Stateless signatures only (P) | Same key, full use (P) | Same key, full use, if the private key or its seeds are kept (P) | BIP:311, 3042; 204 pp. 12, 22; 205 p. 9 |

204 = FIPS 204, 205 = FIPS 205.

The numbers are not like for like:

- 548 bytes needs safe signer state. After a restore the figure is 5,777 bytes, which is more than twice ML-DSA-44.
- ML-DSA-44 targets a higher category than the other two.
- A smaller signing budget gives smaller signatures: 2^40 against 2^64. NIST's draft [SP 800-230](https://csrc.nist.gov/pubs/sp/800/230/ipd) (April 2026) goes to 2^24, with 3,856-byte signatures in category 1 (P, Table 1).
- The SHRINCS draft claims EUF-CMA only (BIP:183–184). FIPS 204 describes ML-DSA as designed for the stronger SUF-CMA (p. 9).

NIST lists potential corrections for FIPS 204 (last updated 2026-07-31). None changes the values above.

## What a wallet or hardware signer would have to show

Before anyone relies on its stateful path:

1. The new counter, or the exhaustion record, is durable **before** the secret key is used. Show a trace, not only a description.
2. Losing power at any point never brings back a smaller counter.
3. A failed write produces no stateful signature.
4. For the last counter, exhaustion is saved first. The exhaustion value cannot be confused with a real counter.
5. An old backup, a cloned device or a restored image cannot sign statefully.
6. After a seed restore only the stateless path works, and those signatures verify. A device that prunes regenerates with the same pruning.
7. Missing or unreadable state is not treated as counter 0.
8. A counter changed from outside, up or down, is detected and never used. Only an authenticated counter counts. The counter cannot be exported or reached by other software.
9. Signing is never concurrent, and two simultaneous requests never see the same counter.
10. An imported secret key equals the key-generation output for its seed and tree structure, and a stored key is protected against changes (BIP:2991–2993).
11. If several storage sites are used, all are updated before signing, and an authenticated exhaustion record beats every counter.
12. Where hardware faults are a concern, stateless signing has fault countermeasures, and the counter storage resists fault injection.

A proof about a model, including `ShrincsState.lean`, shows none of these for a real device.

## Reproduce

Needs git, Python 3.10+ and [elan](https://github.com/leanprover/elan). Run from the pqai repository root. Fixed demo seed, no real keys. Last run with Python 3.12.3 and Lean 4.36.0 on Ubuntu (WSL2).

```sh
P=$PWD; W=$(mktemp -d); cd "$W"
get() { git init -q "$1" && git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3" && git -C "$1" checkout -q FETCH_HEAD; }
get bips SHRINCS/bips 19e39029f73ff8a1b096ec67798d8d9675955406
get pqai Solizardking/pqai 35b60b9e524e06b27a2f38c90e108c3ad4d39299
get bunker Solizardking/bunker-mode 328bbf6778292c19633c835ad1e6259cd4a9ff53
get crust Solizardking/Crust 9582b20b601ef917eee1964c1d6b2b353d72ed35
sha256sum bips/bip-0363.md bips/bip-0363/impl/shrincs.py bips/bip-0363/docs/state.md \
  pqai/docs/SHRINCS-*.md bunker/docs/SHRINCS-*.md crust/ShrincsState.lean
python3 "$P/scripts/shrincs_review.py" bips/bip-0363/impl/shrincs.py | tee out.txt
sha256sum "$P/scripts/shrincs_review.py" out.txt
lean +leanprover/lean4:v4.36.0 crust/ShrincsState.lean
```

Expected hashes of the script and its output:

```
27a3d70a51af8ad17c4936dacc428714af607b62ee8fb0432ccf95ab04707174  shrincs_review.py
18cc68db7c173a026e68aeac77b476d5321c698818d54cd058a59393196bb5a6  out.txt
```

The public vectors in F4 (about 4 minutes, third-party code), from the same temporary folder:

```sh
get vec devdavidejesus/shrincs-test-vectors 2430ef319aecb67211caac2cc8f5a2e4304ba8fc
python3 -I vec/tests.py bips/bip-0363/impl/shrincs.py -q
python3 -I vec/tests.py bips/bip-0363/impl/shrincs.py --large --verify-only -q
```

The script calculates sizes and counts from formulas written for this review, then compares them with signatures made by the reference code. The formulas do not use the reference code. Both rely on the parameters in the draft. One extra check applies the stateless formula to the FIPS 205 128s parameters and gets 7,856 B.

## Limits

- No signature implementation was written, and no compute units were measured.
- The other implementations in F3 were found and their READMEs read, nothing more. The list may be incomplete.
- The security analysis linked from the draft was not reviewed.
- Not checked: the matrix's summary of Crust's existing models (line 34), how the browser extension stores its keys, and whether stock SLH-DSA crates accept custom parameters.

## AI disclosure

Claude (Anthropic) wrote the script and this report. Grok (xAI) reviewed the notes separately, collected the comparison figures, reviewed the script and drafts of this report, and ran the public test vectors (F4). Claude then checked every finding against the pinned sources. The vector run was not repeated.
