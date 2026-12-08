# clawd-pq-key-registry-program

**EXPERIMENTAL, unaudited.** On-chain implementation of
[`clawd-pq-key-registry-interface`](../clawd-pq-key-registry-interface),
deployed on Clawd Chain as an ordinary upgradeable program (no validator
fork) at `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`.

It **only stores and commits keys**: one 120-byte record per Ed25519
authority holding a SHA-256 commitment to the authority's PQ public keys and
their scheme ids. It does **not** verify post-quantum signatures on chain.
`Register` / `Replace` / `Remove` all require the authority's Ed25519
signature; `Remove` closes the record and refunds its lamports.

```sh
cargo-build-sbf --manifest-path clawd-pq-key-registry-program/Cargo.toml
cargo test -p clawd-pq-key-registry-program   # LiteSVM, part of cargo test --workspace
```

Deployment details, limits, upgrade and rollback: `../docs/POST-QUANTUM-PLAN.md` §5a.
Integrating from a wallet, dapp or verifier: [`../docs/PQ-KEY-REGISTRY-INTEGRATION.md`](../docs/PQ-KEY-REGISTRY-INTEGRATION.md).
Properties for formal verification: [`SPEC.md`](SPEC.md); Lean 4 model: `../formal/`.
