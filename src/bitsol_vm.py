#!/usr/bin/env python3
"""bitSOL VM: one post-quantum authorization policy, committed once, read by any chain.

A PQai research REFERENCE INTERPRETER, not on-chain code, not a wallet, unaudited.

The bitSOL VM gives a deterministic meaning to a small bytecode that describes
WHO may authorize a spend and WHEN. Bitcoin, Solana, Zcash, Ethereum, Tempo and
Midnight have different native signature schemes and different clocks. The same
policy bytes and the same 32-byte commitment can describe a migration on all of them:

    "hybrid (Ed25519 AND Falcon-512) until slot N, then Falcon-512 only,
     with an SLH-DSA recovery key that unlocks after slot M"

What it does:
  * parse/serialize a canonical policy encoding (trailing bytes, bad counts and
    unknown opcodes are rejected; every policy has exactly one encoding);
  * compute a domain-separated SHA-256 commitment over those bytes;
  * evaluate a policy against a witness of ALREADY-VERIFIED schemes and a chain
    context (chain id, height);
  * statically LINT a policy: find every height interval in which classical
    signatures alone can authorize (a quantum escape hatch) and every interval
    in which post-quantum signatures alone cannot (a liveness gap if the
    classical key is lost or must be retired).

What it does NOT do:
  * verify any signature. The witness says which schemes the caller verified;
    see integrations/molt for a verifier and signatures/ for host wrappers;
  * bind a message, nonce or replay domain. That is the hosting program's job;
  * run on any chain. The chain lowering notes in docs/convergence.md are
    illustrative designs, not deployments;
  * make any account quantum-safe. A classical path outside this policy (for
    example a native Ed25519 fee payer, or an upgrade authority) is invisible
    to it.

Encoding (v1):
  policy  = MAGIC "BSVM" | version u8 (=1) | expr
  expr    = 0x01 SIG       scheme u16le
          | 0x02 ALL       n u8 (1..16) expr*n
          | 0x03 ANY       n u8 (1..16) expr*n
          | 0x04 THRESHOLD k u8 n u8 (1<=k<=n<=16) expr*n
          | 0x05 BEFORE    height u64le          (true iff ctx.height <  h)
          | 0x06 AFTER     height u64le          (true iff ctx.height >= h)
          | 0x07 CHAIN     chain u8              (true iff ctx.chain == c)
  limits  : nesting depth <= 16, node count <= 64.
  commit  = SHA-256(b"bitsol-vm/policy/v1" || policy)

There is deliberately no NOT: policies are monotone in signatures, so giving a
witness more verified schemes can never revoke an authorization. That is what
makes the static lint exact rather than heuristic.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import struct
from dataclasses import dataclass
from typing import Dict, FrozenSet, Iterable, List, Optional, Sequence, Tuple, Union

MAGIC = b"BSVM"
VERSION = 1
DOMAIN = b"bitsol-vm/policy/v1"
MAX_DEPTH = 16
MAX_NODES = 64
MAX_CHILDREN = 16
U64_MAX = (1 << 64) - 1

OP_SIG, OP_ALL, OP_ANY, OP_THRESHOLD, OP_BEFORE, OP_AFTER, OP_CHAIN = range(1, 8)

# --- scheme ids --------------------------------------------------------------
# Post-quantum ids are the registry ids (registry/.../src/scheme.rs), so a
# policy can name exactly the keys a registry commitment holds. Classical ids
# live in 0x8000.. so the class of any id is visible from its top bit.
CLASSICAL_BIT = 0x8000
SCHEMES: Dict[int, str] = {
    0x0001: "fn-dsa-512",
    0x0002: "fn-dsa-1024",
    0x0010: "slh-dsa-sha2-128s",
    0x0011: "slh-dsa-shake-128s",
    0x0020: "ml-dsa-44",
    0x0030: "xmss",
    0x0031: "lms",
    0x8001: "ed25519",
    0x8002: "secp256k1-ecdsa",
    0x8003: "secp256k1-schnorr",
    0x8004: "p256-ecdsa",
    0x8005: "redpallas",
    0x8006: "redjubjub",
}
SCHEME_IDS = {v: k for k, v in SCHEMES.items()}


def is_classical(scheme: int) -> bool:
    return bool(scheme & CLASSICAL_BIT)


# --- chain ids ----------------------------------------------------------------
# The "height" each chain is evaluated against is that chain's own clock.
CHAINS: Dict[int, Tuple[str, str]] = {
    1: ("bitcoin", "block height"),
    2: ("solana", "slot"),
    3: ("zcash", "block height"),
    4: ("ethereum", "block number"),
    5: ("tempo", "block number"),
    6: ("midnight", "block number"),
}
CHAIN_IDS = {v[0]: k for k, v in CHAINS.items()}


class PolicyError(ValueError):
    pass


# --- AST ----------------------------------------------------------------------
@dataclass(frozen=True)
class Sig:
    scheme: int


@dataclass(frozen=True)
class All:
    children: Tuple["Expr", ...]


@dataclass(frozen=True)
class Any_:
    children: Tuple["Expr", ...]


@dataclass(frozen=True)
class Threshold:
    k: int
    children: Tuple["Expr", ...]


@dataclass(frozen=True)
class Before:
    height: int


@dataclass(frozen=True)
class After:
    height: int


@dataclass(frozen=True)
class Chain:
    chain: int


Expr = Union[Sig, All, Any_, Threshold, Before, After, Chain]


# --- encoding -----------------------------------------------------------------
def _check_children(children: Sequence[Expr]) -> None:
    if not 1 <= len(children) <= MAX_CHILDREN:
        raise PolicyError("child count %d outside 1..%d" % (len(children), MAX_CHILDREN))


def _encode(e: Expr, out: bytearray) -> None:
    if isinstance(e, Sig):
        if not 0 <= e.scheme <= 0xFFFF:
            raise PolicyError("scheme id out of range")
        out += bytes([OP_SIG]) + struct.pack("<H", e.scheme)
    elif isinstance(e, (All, Any_)):
        _check_children(e.children)
        out += bytes([OP_ALL if isinstance(e, All) else OP_ANY, len(e.children)])
        for c in e.children:
            _encode(c, out)
    elif isinstance(e, Threshold):
        _check_children(e.children)
        if not 1 <= e.k <= len(e.children):
            raise PolicyError("threshold k=%d outside 1..n" % e.k)
        out += bytes([OP_THRESHOLD, e.k, len(e.children)])
        for c in e.children:
            _encode(c, out)
    elif isinstance(e, (Before, After)):
        if not 0 <= e.height <= U64_MAX:
            raise PolicyError("height out of range")
        out += bytes([OP_BEFORE if isinstance(e, Before) else OP_AFTER])
        out += struct.pack("<Q", e.height)
    elif isinstance(e, Chain):
        if not 0 <= e.chain <= 0xFF:
            raise PolicyError("chain id out of range")
        out += bytes([OP_CHAIN, e.chain])
    else:
        raise PolicyError("not an expression: %r" % (e,))


def encode(e: Expr) -> bytes:
    _limits(e)
    out = bytearray(MAGIC + bytes([VERSION]))
    _encode(e, out)
    return bytes(out)


def _limits(e: Expr) -> None:
    nodes = 0

    def walk(x: Expr, depth: int) -> None:
        nonlocal nodes
        nodes += 1
        if depth > MAX_DEPTH:
            raise PolicyError("nesting deeper than %d" % MAX_DEPTH)
        if nodes > MAX_NODES:
            raise PolicyError("more than %d nodes" % MAX_NODES)
        for c in getattr(x, "children", ()):
            walk(c, depth + 1)

    walk(e, 1)


def decode(data: bytes) -> Expr:
    if data[:4] != MAGIC:
        raise PolicyError("bad magic")
    if len(data) < 5 or data[4] != VERSION:
        raise PolicyError("unsupported version")
    pos = 5
    nodes = 0

    def need(n: int) -> bytes:
        nonlocal pos
        if pos + n > len(data):
            raise PolicyError("truncated policy")
        b = data[pos:pos + n]
        pos += n
        return b

    def expr(depth: int) -> Expr:
        nonlocal nodes
        nodes += 1
        if depth > MAX_DEPTH:
            raise PolicyError("nesting deeper than %d" % MAX_DEPTH)
        if nodes > MAX_NODES:
            raise PolicyError("more than %d nodes" % MAX_NODES)
        op = need(1)[0]
        if op == OP_SIG:
            return Sig(struct.unpack("<H", need(2))[0])
        if op in (OP_ALL, OP_ANY):
            n = need(1)[0]
            if not 1 <= n <= MAX_CHILDREN:
                raise PolicyError("child count %d outside 1..%d" % (n, MAX_CHILDREN))
            kids = tuple(expr(depth + 1) for _ in range(n))
            return All(kids) if op == OP_ALL else Any_(kids)
        if op == OP_THRESHOLD:
            k, n = need(2)
            if not 1 <= n <= MAX_CHILDREN or not 1 <= k <= n:
                raise PolicyError("bad threshold %d-of-%d" % (k, n))
            return Threshold(k, tuple(expr(depth + 1) for _ in range(n)))
        if op == OP_BEFORE:
            return Before(struct.unpack("<Q", need(8))[0])
        if op == OP_AFTER:
            return After(struct.unpack("<Q", need(8))[0])
        if op == OP_CHAIN:
            return Chain(need(1)[0])
        raise PolicyError("unknown opcode 0x%02x" % op)

    e = expr(1)
    if pos != len(data):
        raise PolicyError("trailing bytes")
    return e


def commitment(policy: bytes) -> bytes:
    """Domain-separated SHA-256 of canonical policy bytes. Decodes first so a
    non-canonical blob can never acquire a commitment."""
    if encode(decode(policy)) != policy:
        raise PolicyError("non-canonical encoding")
    return hashlib.sha256(DOMAIN + policy).digest()


# --- evaluation ---------------------------------------------------------------
@dataclass(frozen=True)
class Context:
    chain: int
    height: int


def evaluate(e: Expr, verified: Iterable[int], ctx: Context) -> bool:
    """True iff the policy authorizes, given the set of scheme ids whose
    signatures the CALLER has already verified over the bound message."""
    v = frozenset(verified)

    def ev(x: Expr) -> bool:
        if isinstance(x, Sig):
            return x.scheme in v
        if isinstance(x, All):
            return all(ev(c) for c in x.children)
        if isinstance(x, Any_):
            return any(ev(c) for c in x.children)
        if isinstance(x, Threshold):
            return sum(1 for c in x.children if ev(c)) >= x.k
        if isinstance(x, Before):
            return ctx.height < x.height
        if isinstance(x, After):
            return ctx.height >= x.height
        if isinstance(x, Chain):
            return ctx.chain == x.chain
        raise PolicyError("not an expression: %r" % (x,))

    return ev(e)


# --- static lint --------------------------------------------------------------
def _walk(e: Expr):
    yield e
    for c in getattr(e, "children", ()):
        yield from _walk(c)


def _schemes(e: Expr) -> FrozenSet[int]:
    return frozenset(x.scheme for x in _walk(e) if isinstance(x, Sig))


def _intervals(e: Expr) -> List[Tuple[int, Optional[int]]]:
    """Height intervals [lo, hi) on which every BEFORE/AFTER is constant."""
    cuts = sorted({0} | {x.height for x in _walk(e) if isinstance(x, (Before, After))})
    out = []
    for i, lo in enumerate(cuts):
        hi = cuts[i + 1] if i + 1 < len(cuts) else None
        out.append((lo, hi))
    return out


def _merge(spans: List[Tuple[int, Optional[int]]]) -> List[Tuple[int, Optional[int]]]:
    merged: List[Tuple[int, Optional[int]]] = []
    for lo, hi in spans:
        if merged and merged[-1][1] == lo:
            merged[-1] = (merged[-1][0], hi)
        else:
            merged.append((lo, hi))
    return merged


@dataclass(frozen=True)
class ChainFinding:
    chain: int
    classical_only: List[Tuple[int, Optional[int]]]   # escape hatch open here
    pq_unreachable: List[Tuple[int, Optional[int]]]   # PQ keys alone can't move funds
    no_pq_named: bool


def lint(e: Expr, chains: Optional[Sequence[int]] = None) -> List[ChainFinding]:
    """Exact, because the policy is monotone in signatures: the strongest
    classical-only witness is "every classical scheme the policy names", and
    likewise for PQ. Clocks are constant between consecutive cut points."""
    named = _schemes(e)
    classical = frozenset(s for s in named if is_classical(s))
    pq = named - classical
    chains = list(chains) if chains is not None else sorted(CHAINS)
    findings = []
    for ch in chains:
        open_, stuck = [], []
        for lo, hi in _intervals(e):
            ctx = Context(ch, lo)
            if evaluate(e, classical, ctx):
                open_.append((lo, hi))
            if not evaluate(e, pq, ctx):
                stuck.append((lo, hi))
        findings.append(ChainFinding(ch, _merge(open_), _merge(stuck), not pq))
    return findings


def _span(lo: int, hi: Optional[int], unit: str) -> str:
    if hi is None:
        return "from %s %s onward (forever)" % (unit, f"{lo:,}")
    return "%s %s up to %s" % (unit, f"{lo:,}", f"{hi:,}")


def lint_report(e: Expr, chains: Optional[Sequence[int]] = None) -> List[str]:
    lines = []
    for f in lint(e, chains):
        name, unit = CHAINS.get(f.chain, ("chain-%d" % f.chain, "height"))
        if not f.classical_only:
            status = "CLOSED  no height lets classical keys alone authorize"
        elif f.classical_only[-1][1] is None:
            status = "OPEN    classical keys alone authorize " + _span(*f.classical_only[-1], unit)
        else:
            status = "CLOSES  classical-only path ends at %s %s" % (
                unit, f"{f.classical_only[-1][1]:,}")
        lines.append("%-9s escape hatch %s" % (name, status))
        if f.no_pq_named:
            lines.append("%-9s   note: policy names no post-quantum scheme" % "")
        for lo, hi in f.pq_unreachable:
            lines.append("%-9s   liveness gap: PQ keys alone cannot authorize %s"
                         % ("", _span(lo, hi, unit)))
    return lines


# --- text form ----------------------------------------------------------------
def to_text(e: Expr) -> str:
    if isinstance(e, Sig):
        return "sig(%s)" % SCHEMES.get(e.scheme, "0x%04x" % e.scheme)
    if isinstance(e, All):
        return "all(%s)" % ", ".join(map(to_text, e.children))
    if isinstance(e, Any_):
        return "any(%s)" % ", ".join(map(to_text, e.children))
    if isinstance(e, Threshold):
        return "thresh(%d, %s)" % (e.k, ", ".join(map(to_text, e.children)))
    if isinstance(e, Before):
        return "before(%d)" % e.height
    if isinstance(e, After):
        return "after(%d)" % e.height
    if isinstance(e, Chain):
        return "chain(%s)" % CHAINS.get(e.chain, ("%d" % e.chain,))[0]
    raise PolicyError("not an expression")


def parse_text(s: str) -> Expr:
    """Parse the text form, e.g.
    any(all(before(100), sig(ed25519), sig(fn-dsa-512)), sig(fn-dsa-512))"""
    toks: List[str] = []
    word = ""
    for ch in s:
        if ch in "(),":
            if word.strip():
                toks.append(word.strip())
            toks.append(ch)
            word = ""
        else:
            word += ch
    if word.strip():
        toks.append(word.strip())
    pos = 0

    def take(expect: Optional[str] = None) -> str:
        nonlocal pos
        if pos >= len(toks):
            raise PolicyError("unexpected end of policy text")
        t = toks[pos]
        if expect is not None and t != expect:
            raise PolicyError("expected %r, got %r" % (expect, t))
        pos += 1
        return t

    def args() -> List[str]:
        out = []
        take("(")
        while True:
            out.append(take())
            if take() == ")":
                return out

    def expr() -> Expr:
        nonlocal pos
        head = take()
        if head in ("all", "any", "thresh"):
            take("(")
            k = None
            if head == "thresh":
                k = int(take(), 0)
                take(",")
            kids = [expr()]
            while take() == ",":
                kids.append(expr())
            kids_t = tuple(kids)
            if head == "all":
                return All(kids_t)
            if head == "any":
                return Any_(kids_t)
            return Threshold(k, kids_t)
        (a,) = args()
        if head == "sig":
            if a in SCHEME_IDS:
                return Sig(SCHEME_IDS[a])
            return Sig(int(a, 0))
        if head == "before":
            return Before(int(a.replace("_", ""), 0))
        if head == "after":
            return After(int(a.replace("_", ""), 0))
        if head == "chain":
            return Chain(CHAIN_IDS[a] if a in CHAIN_IDS else int(a, 0))
        raise PolicyError("unknown term %r" % head)

    e = expr()
    if pos != len(toks):
        raise PolicyError("trailing text after policy")
    _limits(e)
    return e


# --- demo ---------------------------------------------------------------------
DEMO_POLICIES = [
    ("naive 'either' transition (common first attempt)",
     "any(sig(ed25519), sig(fn-dsa-512))"),
    ("hybrid until slot 400,000,000, then PQ-only, SLH-DSA recovery after 420,000,000",
     "any(all(before(400_000_000), sig(ed25519), sig(fn-dsa-512)),"
     "    all(after(400_000_000), sig(fn-dsa-512)),"
     "    all(after(420_000_000), sig(slh-dsa-sha2-128s)))"),
    ("cross-chain: Bitcoin keeps Schnorr until block 1,000,000; Solana is PQ-only now",
     "any(all(chain(bitcoin), before(1_000_000), sig(secp256k1-schnorr)),"
     "    all(chain(bitcoin), sig(slh-dsa-sha2-128s)),"
     "    all(chain(solana), sig(fn-dsa-512)))"),
]


def demo() -> None:
    print("bitSOL VM: lint post-quantum authorization policies for quantum escape hatches")
    print("Reference interpreter. No signature is verified here; see module docstring.\n")
    for title, text in DEMO_POLICIES:
        e = parse_text(text)
        blob = encode(e)
        print("== " + title)
        print("   policy:     " + to_text(e))
        print("   bytes:      %d   commitment: %s" % (len(blob), commitment(blob).hex()))
        chains = sorted({x.chain for x in _walk(e) if isinstance(x, Chain)}) or [2]
        for line in lint_report(e, chains):
            print("   " + line)
        print()


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd")
    sub.add_parser("demo", help="lint three example policies")
    c = sub.add_parser("compile", help="text policy -> hex bytes + commitment")
    c.add_argument("policy")
    li = sub.add_parser("lint", help="find classical escape hatches / PQ liveness gaps")
    li.add_argument("policy", help="text policy, or hex bytes with 0x prefix")
    li.add_argument("--chain", action="append", choices=sorted(CHAIN_IDS),
                    help="chain(s) to lint for (default: all six)")
    ev = sub.add_parser("eval", help="evaluate against verified schemes and a context")
    ev.add_argument("policy")
    ev.add_argument("--chain", required=True, choices=sorted(CHAIN_IDS))
    ev.add_argument("--height", type=int, required=True)
    ev.add_argument("--verified", default="", help="comma-separated scheme names")
    a = p.parse_args(argv)

    def load(s: str) -> Expr:
        return decode(bytes.fromhex(s[2:])) if s.startswith("0x") else parse_text(s)

    if a.cmd in (None, "demo"):
        demo()
    elif a.cmd == "compile":
        blob = encode(load(a.policy))
        print(json.dumps({"policy_hex": blob.hex(),
                          "commitment": commitment(blob).hex()}, indent=2))
    elif a.cmd == "lint":
        chains = [CHAIN_IDS[c] for c in a.chain] if a.chain else None
        print("\n".join(lint_report(load(a.policy), chains)))
    elif a.cmd == "eval":
        names = [n for n in a.verified.split(",") if n]
        ok = evaluate(load(a.policy), [SCHEME_IDS[n] for n in names],
                      Context(CHAIN_IDS[a.chain], a.height))
        print("AUTHORIZED" if ok else "REJECTED")
        return 0 if ok else 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
