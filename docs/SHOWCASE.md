# Showcase — our deployed PQ pieces

*Adapted from the fleet's PQ comparison record (2026-12-05). Every entry
carries its own ceiling; nothing here is stated beyond what the linked
artifact establishes.*

- **PQ Key Registry — Clawd Chain.** `ArWFpGyeMPSno5dVwcYoHoCuSR2qA8RMHn845AADPWvD`
  — a commitments-only registry: every authority can anchor a Merkle
  commitment to its post-quantum public keys (Falcon-512, SLH-DSA,
  ML-DSA) on chain today, before they're needed. Live since 2026-12-04;
  SDK + integration guide at clawdchain.trade/sdk.
- **PQ Key Registry — Solana devnet.** `42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj`
  — the same program deployed to Solana devnet (deploy sig
  `4nxGDwRfxyB45d6wnKvtPYxaGkdN3q4fSWio26mWxyAe1PNZjVfhG7HN7S8JjuhXWkW45dKEAd1Mhx8eL5jgeHpe`),
  with Register → Replace → Remove exercised end-to-end on chain
  (record: [DEVNET-DEPLOY.md](DEVNET-DEPLOY.md)).
- **clawd-pq-signatures (Rust crate).** Working sign/verify for
  SLH-DSA-SHA2-128s, SLH-DSA-SHAKE-128s, Falcon-512 and ML-DSA-44, with
  all keys derived from one Ed25519 seed — one backup restores every
  scheme. Experimental and unaudited, labelled as such in the crate
  itself.
- **Lean 4 model of the registry.** A hand-written Lean model of the
  deployed registry program, with no `sorry` left (the six once-open
  goals are proved and pass a named axiom audit), plus a three-way conformance
  harness (Rust / Python / Lean over one vector file). An Aristotle run
  over the Rust crates is recorded at 0 proved / 12 unresolved; a
  separate host-build proof effort over the registry properties P1–P12
  is recorded in the project records as fully proved under four stated
  assumptions (A1–A4) — a host-build result, not a deployed-bytes one.
- **Soltoshi Shield — shield.clawdchain.trade.** The page is live
  (testnet, unaudited) serving the private-$CLAWD note pool. The
  Soltoshi vault itself — a permanent-address wallet whose authority
  rotates underneath, each rotation registering a fresh WOTS+ commitment
  in the PQ registry as a post-quantum recovery covenant — is built and
  passing 10/10 local tests but **not yet deployed**; its program id is
  still a placeholder. The design and the registry it anchors to are
  public; the vault is not live, and is not presented as live.
