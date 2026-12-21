#!/usr/bin/env python3
"""Render the bitSOL VM v2 design (docs/brand/bitsol-vm-v2.html).

Every policy byte, commitment and lint verdict below is computed by
src/bitsol_vm.py at render time. The mainnet facts in CHAIN are read-only
observations with the slot they were read at; re-check them before reuse.

    python3 docs/brand/render-bitsol-v2.py FONT_DIR docs/brand/bitsol-vm-v2.html

FONT_DIR holds the Fontsource latin woff2 files (SIL OFL 1.1):
space-mono-latin-700-normal.woff2, jetbrains-mono-latin-{400,600,700}-normal.woff2
"""
import base64, html, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "src"))
import bitsol_vm as vm  # noqa: E402

# Read-only mainnet observations (RPC, 2026-12-21). Not live data.
CHAIN = dict(
    read_slot=483_998_758,
    read_date="2026-12-21",
    program="4Qsunqiug2kSojoMWPPtnfShe7U3M3KiWmnBWPBrDkig",
    deploy_slot=483_099_821,
    elf="b0808be9a05a93c75ba270f90b47245cacabec06a1d10edfdf101de00fe7855d",
    authority="7Kzv9sd4nPDQuRYV9LohTCbrV2ecyJvsn51Cf13nbexg",
    records=0,
)
HYBRID_END, RECOVERY = 500_000_000, 520_000_000
V1_END, V1_RECOVERY = 400_000_000, 420_000_000

def policy(end, rec):
    return ("any(all(before(%d), sig(ed25519), sig(fn-dsa-512)), "
            "all(after(%d), sig(fn-dsa-512)), "
            "all(after(%d), sig(slh-dsa-sha2-128s)))" % (end, end, rec))

def facts(text):
    e = vm.parse_text(text)
    b = vm.encode(e)
    return b, vm.commitment(b).hex(), None

v2_bytes, v2_commit, _ = facts(policy(HYBRID_END, RECOVERY))
v1_bytes, v1_commit, _ = facts(policy(V1_END, V1_RECOVERY))
assert v1_commit.startswith("1f8bd56c"), "v1 sample commitment drifted"

def solana_lint(text):
    lines = vm.lint_report(vm.parse_text(text))
    out, keep = [], False
    for ln in lines:
        if ln.strip().startswith("solana"):
            keep = True; out.append(ln.strip()); continue
        if keep and ln.startswith(" "):
            out.append(ln.strip()); continue
        keep = False
    return out

NAIVE = "any(sig(ed25519), sig(fn-dsa-512))"
CROSS = ("any(all(chain(bitcoin), before(1000000), sig(secp256k1-schnorr)), "
         "all(chain(bitcoin), sig(slh-dsa-sha2-128s)), all(chain(solana), sig(fn-dsa-512)))")
naive_l = solana_lint(NAIVE)
v2_l = solana_lint(policy(HYBRID_END, RECOVERY))
cross_btc = [l.strip() for l in vm.lint_report(vm.parse_text(CROSS)) if l.strip().startswith("bitcoin")]
assert "OPEN" in naive_l[0] and "CLOSED" in v2_l[0] and "CLOSES" in cross_btc[0]

def font(dir_, name):
    return base64.b64encode((Path(dir_) / name).read_bytes()).decode()

def esc(s): return html.escape(str(s))
def n(x): return f"{x:,}"
def hexwrap(h, w=52): return "\n".join(h[i:i + w] for i in range(0, len(h), w))

# Timeline: to-scale window on Solana's slot clock.
LO, HI = 480_000_000, 525_000_000
def pct(s): return 100 * (s - LO) / (HI - LO)

def render(font_dir):
    days = (HYBRID_END - CHAIN["read_slot"]) * 0.4 / 86400
    f = {k: font(font_dir, v) for k, v in dict(
        sm7="space-mono-latin-700-normal.woff2", jb4="jetbrains-mono-latin-400-normal.woff2",
        jb6="jetbrains-mono-latin-600-normal.woff2", jb7="jetbrains-mono-latin-700-normal.woff2").items()}
    lint_rows = [
        ("OPEN", "open", NAIVE, "The naive “either” transition. Classical keys alone authorize forever."),
        ("CLOSES", "closes", "bitcoin: schnorr until block 1,000,000",
         "Classical-only path ends at block 1,000,000; after that, SLH-DSA."),
        ("CLOSED", "closed", f"v2: hybrid → FN-DSA-512 at slot {n(HYBRID_END)}",
         f"No slot lets classical keys alone authorize. Gap: PQ keys alone wait for slot {n(HYBRID_END)}."),
    ]
    rows = "".join(f'<div class="lrow"><div><code>{esc(c)}</code><p>{esc(d)}</p></div>'
                   f'<span class="pill {k}">{v}</span></div>' for v, k, c, d in lint_rows)
    marks = [
        (CHAIN["deploy_slot"], "registry deployed", "mk-reg", "top"),
        (CHAIN["read_slot"], "now (read)", "mk-now", "bot"),
        (HYBRID_END, "hybrid ends", "mk-h", "top"),
        (RECOVERY, "recovery opens", "mk-r", "bot"),
    ]
    marks_html = "".join(
        f'<div class="mk {cls} {pos}" style="left:{pct(s):.3f}%"><i></i><b>{esc(lbl)}</b><span>{n(s)}</span></div>'
        for s, lbl, cls, pos in marks)
    chains = [("Bitcoin", 1, "block height", "#F7931A"), ("Solana", 2, "slot", "#14F195"),
              ("Zcash", 3, "block height", "#F4B728"), ("Ethereum", 4, "block number", "#8FA4F3"),
              ("Tempo", 5, "block number", "#8C9A92"), ("Midnight", 6, "block number", "#8C9A92")]
    chain_html = "".join(f'<div class="ch" style="--c:{c}"><b>{nm}</b><span>chain({i}) · {clk}</span></div>'
                         for nm, i, clk, c in chains)
    pol_pretty = (f"any(\n  all(before({HYBRID_END:_}),\n      sig(ed25519), sig(fn-dsa-512)),\n"
                  f"  all(after({HYBRID_END:_}),\n      sig(fn-dsa-512)),\n"
                  f"  all(after({RECOVERY:_}),\n      sig(slh-dsa-sha2-128s)))")
    return f"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<title>PQai · bitSOL VM · v2 (mainnet-anchored)</title>
<meta name="viewport" content="width=1600">
<style>
@font-face{{font-family:SM;font-weight:700;src:url(data:font/woff2;base64,{f['sm7']}) format('woff2')}}
@font-face{{font-family:JB;font-weight:400;src:url(data:font/woff2;base64,{f['jb4']}) format('woff2')}}
@font-face{{font-family:JB;font-weight:600;src:url(data:font/woff2;base64,{f['jb6']}) format('woff2')}}
@font-face{{font-family:JB;font-weight:700;src:url(data:font/woff2;base64,{f['jb7']}) format('woff2')}}
:root{{--void:#050607;--panel:#0B0F0E;--rule:#2A3330;--fg:#D9E4DD;--mute:#8C9A92;--sig:#00E5FF;--open:#FF6B6B;--closes:#FFC857;--sol:#14F195}}
*{{box-sizing:border-box;margin:0;padding:0}}
@page{{size:1600px 2000px;margin:0}}
body{{background:var(--void);color:var(--fg);font:400 15px/1.5 JB,monospace;width:1600px;padding:56px 64px}}
h1,h2,.disp{{font-family:SM,JB,monospace;font-weight:700;letter-spacing:-.01em}}
code,pre{{font-family:JB,monospace}}
.top{{display:flex;justify-content:space-between;color:var(--mute);font-size:13px;border-bottom:1px dashed var(--rule);padding-bottom:14px}}
.top b{{color:var(--sig)}}
.hero{{display:grid;grid-template-columns:1fr 480px;gap:40px;margin:34px 0 26px}}
.kick{{color:var(--sig);letter-spacing:.14em;font-size:13px}}
h1{{font-size:56px;line-height:1.08;margin:12px 0 14px;color:#F2F7F4}}
h1 em{{font-style:normal;color:var(--sig)}}
.lede{{color:var(--mute);font-size:17px;max-width:900px}}
.term{{background:var(--panel);border:1px solid var(--rule);border-radius:12px;padding:18px 20px;font-size:14px;align-self:start}}
.term .p{{color:var(--sig)}} .term .m{{color:var(--mute)}}
.steps{{display:flex;gap:10px;flex-wrap:wrap;margin-bottom:26px}}
.step{{border:1px solid var(--rule);border-radius:999px;padding:6px 14px;font-size:13px;color:var(--mute)}}
.step.live{{border-color:var(--sol);color:var(--sol)}}
.step.live::after{{content:" · LIVE ON MAINNET";font-weight:700}}
.grid4{{display:grid;grid-template-columns:repeat(4,1fr);gap:16px;margin-bottom:16px}}
.card{{background:var(--panel);border:1px solid var(--rule);border-radius:12px;padding:20px 22px}}
.card h2{{font-size:20px;margin-bottom:12px;color:#F2F7F4}}
.tag{{color:var(--sig);font-size:12px;letter-spacing:.12em;font-weight:700;margin-bottom:6px}}
.card p,.card li{{color:var(--mute);font-size:13.5px}}
pre{{font-size:13px;color:var(--fg);white-space:pre-wrap;word-break:break-all}}
.hash{{color:var(--sig);font-size:14px;word-break:break-all;margin:8px 0}}
.was{{color:var(--mute);font-size:12px;margin-top:10px;border-top:1px dashed var(--rule);padding-top:8px}}
.chs{{display:grid;grid-template-columns:1fr 1fr;gap:8px}}
.ch{{border-left:3px solid var(--c);background:#0f1413;padding:6px 10px;border-radius:4px}}
.ch b{{font-family:SM;color:var(--c);font-size:14px;display:block}} .ch span{{color:var(--mute);font-size:11.5px}}
.wide{{display:grid;grid-template-columns:1.35fr 1fr;gap:16px;margin-bottom:16px}}
.tl{{position:relative;height:200px;margin:18px 6px 8px}}
.bar{{position:absolute;top:84px;height:40px;border-radius:6px;display:flex;align-items:center;padding:0 12px;font-weight:600;font-size:13px;white-space:nowrap;overflow:hidden}}
.b1{{border:2px solid var(--closes);color:#F2F7F4;background:#15140c}}
.b2{{background:var(--sol);color:#03130c}}
.b3{{top:130px;height:30px;border:1.5px dashed var(--sol);color:var(--sol);background:transparent}}
.axis{{position:absolute;top:126px;left:0;right:0;border-top:1px solid var(--rule)}}
.mk{{position:absolute;top:0;width:0}}
.mk i{{position:absolute;left:-1px;top:62px;height:104px;border-left:2px solid var(--mute)}}
.mk b,.mk span{{position:absolute;white-space:nowrap;transform:translateX(-50%);font-size:12px}}
.mk.top b{{top:22px}} .mk.top span{{top:40px;color:var(--mute)}}
.mk.bot b{{top:172px}} .mk.bot span{{top:188px;color:var(--mute)}}
.mk-reg i{{border-color:var(--sol)}} .mk-reg b{{color:var(--sol)}}
.mk-now i{{border-color:var(--sig);border-left-style:dashed}} .mk-now b{{color:var(--sig)}}
.mk-h b{{color:var(--closes)}} .mk-r b{{color:var(--sol)}}
.legend{{display:flex;gap:18px;margin-top:22px;font-size:13px;color:var(--mute)}}
.legend .pill{{margin-right:8px}}
.pill{{font-weight:700;font-size:12px;padding:3px 9px;border-radius:5px;color:#050607;white-space:nowrap;align-self:start}}
.open{{background:var(--open)}} .closes{{background:var(--closes)}} .closed{{background:var(--sig)}} .gap{{background:transparent;color:var(--closes);border:1px solid var(--closes)}}
.lrow{{display:flex;justify-content:space-between;gap:16px;padding:12px 0;border-bottom:1px solid var(--rule)}}
.lrow:last-of-type{{border-bottom:0}}
.lrow code{{font-size:13.5px;color:#F2F7F4}} .lrow p{{color:var(--mute);font-size:13px;margin-top:3px}}
.ops{{margin-top:12px;display:flex;gap:6px;flex-wrap:wrap;font-size:11.5px;color:var(--mute)}}
.ops span{{background:#141a19;border-radius:4px;padding:2px 7px;color:var(--fg)}}
table{{width:100%;border-collapse:collapse;font-size:13px}}
td{{padding:7px 0;border-bottom:1px solid var(--rule);vertical-align:top}}
td:first-child{{color:var(--mute);width:150px}} td code{{word-break:break-all;color:var(--fg)}}
.bnd{{margin-top:12px;color:var(--closes);font-size:13px}}
.proof li{{list-style:none;padding:7px 0;border-bottom:1px solid var(--rule);display:flex;gap:12px}}
.proof li b{{color:var(--sig);min-width:86px;font-weight:700}}
.foot{{margin-top:24px;border-top:1px dashed var(--rule);padding-top:14px;display:flex;justify-content:space-between;gap:30px;color:var(--mute);font-size:12px}}
.foot .cmd{{color:var(--fg);white-space:nowrap}}
</style></head><body>
<div class="top"><span><b>■</b> PQai // bitSOL VM // policy/v1 · design v2</span><span>commit 0x{v2_commit[:8]}…{v2_commit[-10:]}</span><span>anchored to Solana mainnet slot {n(CHAIN['read_slot'])} · {CHAIN['read_date']}</span></div>

<div class="hero"><div>
<div class="kick">&gt; POST-QUANTUM AUTHORIZATION, ONE BYTECODE</div>
<h1>One post-quantum policy.<br>One 32-byte commitment. <em>Now on mainnet’s clock.</em></h1>
<p class="lede">v1’s sample switched at slot 400,000,000. Mainnet passed it long ago, so the sample is already PQ-only today. v2 re-anchors the schedule after the current slot, and step 1 (commit to PQ keys) now has a live mainnet registry behind it.</p>
</div>
<div class="term"><div><span class="p">$</span> python3 src/bitsol_vm.py demo</div><div class="m">any(sig(ed25519), sig(fn-dsa-512)) …… <span style="color:var(--open)">OPEN forever</span></div><div class="m">bitcoin: schnorr until 1,000,000 …… <span style="color:var(--closes)">CLOSES</span></div><div class="m">hybrid → fn-dsa-512 → slh-dsa …… <span style="color:var(--sig)">CLOSED</span></div><br><div><span class="p">$</span> python3 src/bitsol_vm.py lint "&lt;v2 policy&gt;"</div><div class="m">solana escape hatch <span style="color:var(--sig)">CLOSED</span> · gap until {n(HYBRID_END)}</div></div>
</div>

<div class="steps"><span class="step live">1 · Commit to PQ keys early</span><span class="step">2 · Hybrid first</span><span class="step">3 · Close the classical path on a schedule</span><span class="step">4 · Keep a recovery key alive</span></div>

<div class="grid4">
<div class="card"><div class="tag">01 / INPUT</div><h2>Write the policy</h2><pre>{esc(pol_pretty)}</pre></div>
<div class="card"><div class="tag">02 / ENCODE</div><h2>Canonical bytes</h2><pre>{hexwrap(v2_bytes.hex(), 36)}</pre><p style="margin-top:10px">{len(v2_bytes)} bytes. Exactly one encoding per policy; unknown opcodes, bad counts and trailing bytes are rejected. Depth ≤ 16 · nodes ≤ 64 · heights u64 LE.</p></div>
<div class="card"><div class="tag">03 / COMMIT</div><h2>32-byte commitment</h2><pre>SHA-256("bitsol-vm/policy/v1" ‖ bytes)</pre><div class="hash">{v2_commit}</div><p>A commitment is not enforcement. Publish it, then anyone can lint the policy behind it.</p><div class="was">v1 sample (slots 400M/420M): {v1_commit[:16]}…</div></div>
<div class="card"><div class="tag">04 / EVERY CHAIN</div><h2>Same meaning, six clocks</h2><div class="chs">{chain_html}</div></div>
</div>

<div class="wide">
<div class="card"><div class="tag">THE MIGRATION, TO SCALE</div><h2>Solana slots {n(LO)} → {n(HI)}</h2>
<div class="tl"><div class="axis"></div>
<div class="bar b1" style="left:0;width:{pct(HYBRID_END):.3f}%;padding-left:calc({pct(CHAIN['read_slot']):.3f}% + 14px)">Hybrid: Ed25519 AND FN-DSA-512</div>
<div class="bar b2" style="left:{pct(HYBRID_END):.3f}%;right:0">FN-DSA-512 only</div>
<div class="bar b3" style="left:{pct(RECOVERY):.3f}%;right:0">+ SLH-DSA</div>
{marks_html}</div>
<div class="legend"><span><span class="pill closed">CLOSED</span>No slot lets classical keys alone authorize.</span><span><span class="pill gap">GAP</span>Ed25519 still required until {n(HYBRID_END)}: ~{days:.0f} days from the read slot at 400 ms/slot (estimate).</span></div>
</div>
<div class="card"><div class="tag">LINT: IS A BACK DOOR LEFT OPEN?</div>{rows}
<div class="ops"><span>SIG</span><span>ALL</span><span>ANY</span><span>THRESHOLD</span><span>BEFORE</span><span>AFTER</span><span>CHAIN</span> No NOT, so the lint is exact.</div></div>
</div>

<div class="wide">
<div class="card"><div class="tag">STEP 1, LIVE · CLAWD PQ KEY REGISTRY ON SOLANA MAINNET</div><h2>Where the PQ keys get committed</h2>
<table>
<tr><td>Program</td><td><code>{CHAIN['program']}</code></td></tr>
<tr><td>Deployed</td><td>slot {n(CHAIN['deploy_slot'])} (finalized)</td></tr>
<tr><td>On-chain ELF</td><td><code>sha256 {CHAIN['elf']}</code></td></tr>
<tr><td>Upgrade authority</td><td><code>{CHAIN['authority']}</code> · Squads v4 vault, 1-of-1 at deploy</td></tr>
<tr><td>Records</td><td>{CHAIN['records']} registered as of slot {n(CHAIN['read_slot'])}</td></tr>
<tr><td>Schemes</td><td>FN-DSA-512 0x0001 · SLH-DSA-SHA2 0x0010 · SLH-DSA-SHAKE 0x0011 · ML-DSA-44 0x0020. Both of this policy’s PQ schemes are registrable. ML-DSA-65 (0x0021) is on main, not deployed.</td></tr>
</table>
<p class="bnd">Stores a 32-byte commitment to PQ public keys, authorized by the classical key. It verifies no PQ signature. It is not this policy’s commitment: one commits to keys, the other to rules.</p></div>
<div class="card"><div class="tag">RECEIPTS · {CHAIN['read_date']}</div><h2>What has been checked</h2>
<ul class="proof">
<li><b>67 / 67</b><span>Lean theorems about the registry model, no <code>sorry</code>, standard axioms only (<code>formal/check-all-axioms.sh</code>)</span></li>
<li><b>12 / 12</b><span>registry interface tests at the deployed commit, including Rust ↔ Lean conformance</span></li>
<li><b>4 / 4</b><span>Rust vector records accepted by the TypeScript registry inspector in solana-pq-sdk-stack (35 / 35 tests)</span></li>
<li><b>4 / 4</b><span>registrable schemes verified off-chain by pQ-verifier v0.2, including an FN-DSA-512 AND SLH-DSA quorum, this policy’s pair; Crust replays its 11 shared vectors and fails closed where it has no provider (both in draft review)</span></li>
<li><b>ELF = build</b><span>the on-chain bytes match the runbook build; no reproducible <code>solana-verify</code> build yet</span></li>
<li><b>unaudited</b><span>audit and formal-verification request open; no independent review yet</span></li>
</ul></div>
</div>

<div class="foot"><span>Reference interpreter: verifies no signature, binds no message, runs on no chain. Unaudited research. Chain names and colours identify networks only; PQai is not affiliated with or endorsed by any of them. Other chains’ PQ plans are third-party proposals (dated in docs/convergence.md). Slot timing is an estimate. Fonts: Space Mono, JetBrains Mono (SIL OFL 1.1).</span><span class="cmd">$ python3 src/bitsol_vm.py demo · github.com/Solizardking/pqai</span></div>
</body></html>
"""

if __name__ == "__main__":
    Path(sys.argv[2]).write_text(render(sys.argv[1]))
    print("wrote", sys.argv[2], "commitment", v2_commit)
