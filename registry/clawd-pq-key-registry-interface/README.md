# clawd-pq-key-registry-interface

**EXPERIMENTAL, unaudited.** Implemented by [`clawd-pq-key-registry-program`](../clawd-pq-key-registry-program), deployed on Clawd Chain at `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`.

Wire format for a post-quantum key registry: an Ed25519 authority commits to a
SHA-256 Merkle root over up to 8 PQ public keys (one per scheme), bound to the
authority. `Register` (pays a refundable rent-exempt deposit), `Replace`,
`Remove`. 120-byte record at PDA `["pq-key-registry", authority]`. Includes a
pure reference processor and byte-exact vectors (`../vectors/pq-key-registry-v1.json`).
See `../docs/POST-QUANTUM-PLAN.md`.
