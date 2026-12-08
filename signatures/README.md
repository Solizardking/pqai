# clawd-pq-signatures

**EXPERIMENTAL, UNAUDITED. Do not protect funds with these keys.**

`PqSigner` trait and `verify()` over SLH-DSA-SHA2/SHAKE-128s (default feature
`slh-dsa`), Falcon-512 (`falcon`, via `fn-dsa`; FN-DSA is not final) and
ML-DSA-44 (`ml-dsa`). Keys derive from an existing Ed25519 32-byte seed with
HKDF-SHA512 per scheme and index. Vectors: `../vectors/pq-signatures-v1.json`.
Timing: `cargo run --release --features all-schemes --example measure`.
