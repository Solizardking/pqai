# Upstream PQ registry #67 compatibility upgrade — proposed, not implemented

Source: [upstream PR #67](https://github.com/solana-program/pq-key-registry/pull/67), merged 2026-12-22 01:53:53 UTC (Dec 21 ET) at `c9fedb9979a0d928b78c2cc9db03fadb90734958`. The old port remains pinned to `a1fb25a`. Preserve the old historical receipts and deployment identities; the version label alone is not sufficient to infer compatibility.

## Readiness gates

1. Import the official Apache-2.0 interface and existing vetted implementation as a pinned dependency or separately attributed source. Record source hashes, license and toolchain. Do not hand-roll cryptography or reuse legacy lock-oriented instruction construction with the new program.
2. Review the new registry account layout and supported version in the official reference. Use explicitly versioned decoders and reject ambiguous/unsupported data. Keep the distinct deployed Clawd registry format and program IDs separate. No migration or rewriting existing accounts.
3. Adopt the official key-set and lifecycle authorization interfaces. Document that Update and Close require the registered ML-DSA-44 authorization as specified by upstream, and that a historical receipt does not verify this revised implementation. Use upstream standard libraries and public conformance fixtures only.
4. Align Rust program/client types, Python compatibility layer where present, fixtures, documentation, and downstream consumers (Crust gate, Bunker Mode) against the same pinned reference. Until the new code is independently reviewed, do not enable new-version transaction construction or expose signing through agents.
5. Rebuild on a clean local environment; run official benign known-answer/conformance suites and ordinary supported synthetic lifecycle fixtures; record exact artifact/IDL hashes and limitations. Match reference results for documented supported inputs; separately report verification budget and size. Require independent review and successful CI before any compatibility claim.
6. Keep all deployment, signing, fund movement, key rotation and production upgrades outside this task. Existing mainnet/devnet artifacts remain unchanged; owner decides on release and deployment after independent review.

## Current result

The pinned upstream merge tree's `interface/src/state.rs` is the authoritative reference: 74 bytes, not the 82 described in the earlier PR narrative. The older pinned port has 114 bytes; both share version byte 1. This PR adds a read-only metadata classifier that requires an explicit recognized reference pin and checks only version and length. Rust 1.100.1 standalone metadata tests passed (3/3). No account decoder, transaction builder, lifecycle authorization implementation, full-crate test, migration, or deployment claim. Existing legacy behavior and program bytes remain unchanged.
