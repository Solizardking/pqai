# bitSOL VM brand kit (cypherpunk edition)

Visuals for PQai's [bitSOL VM](../../src/bitsol_vm.py). Use them in talks, threads
and slides. Every image should end in a command people can run:

```sh
python3 src/bitsol_vm.py demo
```

| File | What it is |
|---|---|
| [`bitsol-vm-poster.pdf`](bitsol-vm-poster.pdf) | **Archived v1 sample.** Explainer poster: policy → canonical bytes → 32-byte commitment → six chains, the migration timeline and lint verdicts. Its slots (400,000,000 and 420,000,000) are past on Solana mainnet, so it is stamped as archived. Use v2 for the live clock. |
| [`design/Main.dc.html`](design/Main.dc.html) | Source of that poster (1600 px wide) |
| [`design/Cypherpunk.dc.html`](design/Cypherpunk.dc.html) | Cypherpunk poster: PGP-style policy block, one column per chain. Re-anchored to the v2 schedule (commitment `ab7d9061…bdaa`) with the live CLAWD PQ Key Registry in the Solana column |
| [`design/BrandKit.dc.html`](design/BrandKit.dc.html) | Mark, wordmarks, palette, type and voice |
| [`design/XCard.dc.html`](design/XCard.dc.html) | 1200×675 social card |
| [`bitsol-vm-v2.html`](bitsol-vm-v2.html) · [`.pdf`](bitsol-vm-v2.pdf) · [`.png`](bitsol-vm-v2.png) | **v2, mainnet-anchored.** The policy is re-scheduled after the current slot (hybrid until 500,000,000, recovery from 520,000,000; commitment `ab7d9061…bdaa`). It adds the live CLAWD PQ Key Registry and the verification receipts, including off-chain verification of all four registrable PQ schemes by pQ-verifier v0.2 and its Crust replay. Self-contained, with fonts embedded. |

The v2 files are generated. `render-bitsol-v2.py` computes every byte, commitment and lint verdict with `src/bitsol_vm.py`; only the dated mainnet observations are constants. To rebuild:

```sh
python3 docs/brand/render-bitsol-v2.py FONT_DIR docs/brand/bitsol-vm-v2.html
```

FONT_DIR holds the Fontsource woff2 files for Space Mono and JetBrains Mono. v1 sample slots 400,000,000 and 420,000,000 are already in the past on Solana mainnet. Use v2 when you mean the live clock.

The `.dc.html` files are Design canvas sources. They expect the canvas runtime
(`support.js`), which is not vendored here, so open them in a Design canvas or
export from there rather than straight from a browser.

The standalone PDF can also be generated from the repository root with
Python 3, ReportLab and DejaVu Sans Mono:

```sh
python3 docs/brand/render-bitsol-poster.py docs/brand/bitsol-vm-poster.pdf
```

The poster uses a color-only claw illustration, not chain logos. Its
example slots and lint results describe a sample policy, not live activation.

## Mark and wordmark

- Mark: `bS_` in Space Mono 700, cursor in Signal. Minimum 32 px.
- Wordmark: `bitSOL VM_`, the same face, with the cursor in Signal.
- Lock-up line: `PQai // post-quantum policy`.

## Colour

| Role | Hex | Use |
|---|---|---|
| Void | `#050607` | Ground |
| Panel | `#0B0F0E` | Cards, terminal blocks |
| Rule | `#2A3330` | Borders, dashed dividers |
| Phosphor text | `#D9E4DD` | Body text |
| Muted | `#8C9A92` | Labels, captions |
| Signal | `#00E5FF` | Brand accent; lint verdict **CLOSED** |
| Open | `#FF6B6B` | Lint verdict **OPEN** (escape hatch never closes) |
| Closes | `#FFC857` | Lint verdict **CLOSES** (escape hatch ends at a height) |

### Chain identifiers

Colour bars and names only, to tell chains apart. **No chain logos, no mixed
marks, no "official" or "partner" wording.** PQai is not affiliated with or
endorsed by any of these networks.

| Chain | `chain(id)` | Clock | Hex |
|---|---|---|---|
| Bitcoin | 1 | block height | `#F7931A` |
| Solana | 2 | slot | `#14F195` |
| Zcash | 3 | block height | `#F4B728` |
| Ethereum | 4 | block number | `#8FA4F3` |

Tempo (5) and Midnight (6) are in the VM's chain table; they have no colour
assigned yet.

## Type

- **Space Mono 700**: display, wordmark, chain names. Never below 20 px.
- **JetBrains Mono 400/600**: body, hex, terminal output, labels. 12 px floor on screen.

Both are on Google Fonts under the SIL Open Font License.

## Voice

1. Show the bytes, not the hype.
2. Say what it does NOT do, every time: the VM verifies no signature, binds no
   message and runs on no chain.
3. Proposals are proposals. Date them (see [convergence](../convergence.md)).
4. No price talk, no "quantum-proof" claims.
5. Every image ends in a command people can run.

Tagline: **Don't trust. Verify. Then lint the escape hatch.**

The cypherpunk poster quotes "Cypherpunks write code." from Eric Hughes,
*A Cypherpunk's Manifesto* (1993), with attribution.
