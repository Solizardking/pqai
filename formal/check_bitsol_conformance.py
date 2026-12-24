#!/usr/bin/env python3
"""Conformance check: Lean model (BitSolLint.lean) vs Python reference
interpreter (src/bitsol_vm.py) vs vectors/bitsol-vm-v1.json.

Generates a Lean program that runs the model's `decode`, `encodePolicy`,
`evalPolicy`, `lintClassical`, `lintPqUnreachable` and `noPqNamed` on:
  * every policy / eval case / lint finding / invalid encoding in the
    vectors file,
  * every truncation of every vector policy,
  * the Python demo policies,
  * seeded random policies (eval at sampled heights/witnesses, lint on
    all six chains),
  * limit edge cases (depth 16/17, nodes 64/65, children 16/17,
    threshold bounds, u64-max height, chain 255, unknown scheme id),
and compares each result with the Python interpreter (and, for vector
entries, with the vectors file itself).  Python lint interval membership
is also brute-force checked against evaluation at sampled heights.

The Rust crate (bitsol-vm) has no lint; its validate/commitment/evaluate
agreement with the same vectors is covered by `cargo test -p bitsol-vm`
(pass --with-rust to run it from here).

Exit status is non-zero on any mismatch.  No network, no writes outside
a temporary generated Lean file in this directory (removed afterwards).
"""
import argparse
import importlib.util
import json
import os
import random
import shutil
import subprocess
import sys

FORMAL = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(FORMAL)

spec = importlib.util.spec_from_file_location(
    "bitsol_vm", os.path.join(ROOT, "src", "bitsol_vm.py"))
vm = importlib.util.module_from_spec(spec)
sys.modules["bitsol_vm"] = vm
spec.loader.exec_module(vm)


def spans_str(spans):
    return "".join(
        "%d-%s;" % (lo, "inf" if hi is None else hi) for lo, hi in spans)


class Checks:
    """tag -> expected string; also emits the Lean expression for it."""

    def __init__(self):
        self.expected = {}
        self.lean_lines = []

    def add(self, tag, expected, lean_expr):
        assert tag not in self.expected, tag
        self.expected[tag] = expected
        self.lean_lines.append(
            '  IO.println ("%s=" ++ (%s))' % (tag, lean_expr))

    def add_policy(self, name, blob, eval_samples=()):
        """decode/encode round-trip, lint on all chains, eval samples."""
        b = "[" + ",".join(str(x) for x in blob) + "]"
        try:
            expr = vm.decode(blob)
            py_ok = True
        except vm.PolicyError:
            py_ok = False
        self.add(name + ":decode",
                 "ok:" + ",".join(str(x) for x in vm.encode(expr))
                 if py_ok else "none",
                 'match decode %s with | some e => "ok:" ++ '
                 'showBytes (encodePolicy e) | none => "none"' % b)
        if not py_ok:
            for idx, (chain, height, witness) in enumerate(eval_samples):
                self.add("%s:eval%d:%d:%d:%s" % (name, idx, chain, height,
                                               "-".join(map(str, witness))),
                         "none",
                         'showOptBool (evalPolicy %s [%s] ⟨%d, %d⟩)'
                         % (b, ",".join(map(str, witness)), chain, height))
            return None
        for finding in vm.lint(expr):
            self.add("%s:lintC:%d" % (name, finding.chain),
                     spans_str(finding.classical_only),
                     'showSpans (lintClassical (decodeOr %s) %d)'
                     % (b, finding.chain))
            self.add("%s:lintP:%d" % (name, finding.chain),
                     spans_str(finding.pq_unreachable),
                     'showSpans (lintPqUnreachable (decodeOr %s) %d)'
                     % (b, finding.chain))
        self.add(name + ":noPq",
                 "true" if vm.lint(expr)[0].no_pq_named else "false",
                 'toString (noPqNamed (decodeOr %s))' % b)
        for idx, (chain, height, witness) in enumerate(eval_samples):
            want = vm.evaluate(expr, witness, vm.Context(chain, height))
            self.add("%s:eval%d:%d:%d:%s" % (name, idx, chain, height,
                                           "-".join(map(str, witness))),
                     "some " + ("true" if want else "false"),
                     'showOptBool (evalPolicy %s [%s] ⟨%d, %d⟩)'
                     % (b, ",".join(map(str, witness)), chain, height))
        return expr


def build_checks():
    checks = Checks()
    with open(os.path.join(ROOT, "vectors", "bitsol-vm-v1.json")) as fh:
        vectors = json.load(fh)

    # Vector policies: Lean vs Python, and Python vs the vectors file.
    for pol in vectors["policies"]:
        blob = bytes.fromhex(pol["policy_hex"])
        samples = [(vm.CHAIN_IDS[c["chain"]], c["height"],
                    [vm.SCHEME_IDS[s] for s in c["verified"]])
                   for c in pol["cases"]]
        expr = checks.add_policy("vec-" + pol["name"], blob, samples)
        assert expr is not None
        assert vm.encode(expr) == blob, pol["name"]
        assert vm.commitment(blob).hex() == pol["commitment"], pol["name"]
        for finding, want in zip(vm.lint(expr), pol["lint"]):
            assert vm.CHAIN_IDS[want["chain"]] == finding.chain
            assert [list(s) for s in finding.classical_only] == \
                want["classical_only"], (pol["name"], want)
            assert [list(s) for s in finding.pq_unreachable] == \
                want["pq_unreachable"], (pol["name"], want)
        # Every truncation must be rejected by both.
        for n in range(len(blob)):
            checks.add_policy("trunc-%s-%d" % (pol["name"], n), blob[:n])

    for bad in vectors["invalid"]:
        checks.add_policy("invalid-" + bad["why"].replace(" ", "-").replace("=", "eq"),
                          bytes.fromhex(bad["policy_hex"]))

    # Demo policies from the Python module.
    for i, (_, text) in enumerate(vm.DEMO_POLICIES):
        expr = vm.parse_text(text)
        checks.add_policy("demo-%d" % i, vm.encode(expr),
                          [(2, 0, [0x8001]), (1, 10 ** 6, [0x8003]),
                           (2, 420_000_000, [0x0010])])

    # Limit / edge cases, hand-built byte strings and ASTs.
    deep16 = vm.Sig(1)
    for _ in range(15):
        deep16 = vm.All((deep16,))
    checks.add_policy("depth16", vm.encode(deep16))
    # Depth 17 and node-count / child-count overflows cannot be encoded
    # by Python; build the bytes directly and expect rejection.
    checks.add_policy("depth17",
                      b"BSVM\x01" + b"\x02\x01" * 16 + b"\x01\x01\x00")
    wide64 = vm.All(tuple(vm.All(tuple(vm.Sig(1) for _ in range(15)))
                          for _ in range(4)))  # 1 + 4 + 60 = 65 nodes
    try:
        vm.encode(wide64)
        raise AssertionError("wide64 should exceed node limit")
    except vm.PolicyError:
        pass
    checks.add_policy(
        "nodes65",
        b"BSVM\x01\x02\x04" + (b"\x02\x0f" + b"\x01\x01\x00" * 15) * 4)
    nodes64 = vm.All(tuple([vm.All(tuple(vm.Sig(1) for _ in range(15)))] * 3
                           + [vm.All(tuple(vm.Sig(1) for _ in range(14)))]))
    checks.add_policy("nodes64", vm.encode(nodes64))
    checks.add_policy("children16",
                      vm.encode(vm.Any_(tuple(vm.Sig(0x8001)
                                             for _ in range(16)))))
    checks.add_policy("children17",
                      b"BSVM\x01\x03\x11" + b"\x01\x01\x80" * 17)
    checks.add_policy("thresh1of1", vm.encode(vm.Threshold(1, (vm.Sig(1),))))
    checks.add_policy("thresh-bad-k0", b"BSVM\x01\x04\x00\x01\x01\x01\x00")
    checks.add_policy("u64max-before",
                      vm.encode(vm.Before((1 << 64) - 1)),
                      [(2, (1 << 64) - 2, []), (2, (1 << 64) - 1, [])])
    checks.add_policy("chain255", vm.encode(vm.Chain(255)),
                      [(255, 0, []), (2, 0, [])])
    checks.add_policy("unknown-scheme", vm.encode(vm.Sig(0x7777)),
                      [(2, 0, [0x7777]), (2, 0, [])])
    # Lean models bytes as List Nat; a "byte" >= 256 must be rejected.
    # (Python bytes objects cannot contain such a value at all.)
    checks.add("byte-too-big:decode", "none",
               'match decode [66,83,86,77,1,7,256] with '
               '| some _ => "ok" | none => "none"')
    checks.add_policy("empty", b"")
    checks.add_policy("header-only", b"BSVM\x01")

    # Seeded random policies.
    rng = random.Random(20261224)
    schemes = sorted(vm.SCHEMES) + [0x7777, 0x0000, 0xFFFF]
    heights = [0, 1, 2, 50, 100, 10 ** 6, (1 << 64) - 1]

    def gen(depth):
        r = rng.random()
        if depth > 4 or r < 0.35:
            return vm.Sig(rng.choice(schemes))
        if r < 0.45:
            return vm.Before(rng.choice(heights))
        if r < 0.55:
            return vm.After(rng.choice(heights))
        if r < 0.62:
            return vm.Chain(rng.choice([1, 2, 3, 4, 5, 6, 99, 255]))
        kids = tuple(gen(depth + 1) for _ in range(rng.randint(1, 4)))
        if r < 0.75:
            return vm.All(kids)
        if r < 0.9:
            return vm.Any_(kids)
        return vm.Threshold(rng.randint(1, len(kids)), kids)

    brute = 0
    for i in range(40):
        expr = gen(0)
        try:
            blob = vm.encode(expr)
        except vm.PolicyError:
            continue
        named = sorted(vm._schemes(expr))
        classical = [s for s in named if vm.is_classical(s)]
        pq = [s for s in named if not vm.is_classical(s)]
        samples = []
        for _ in range(6):
            witness = rng.choice([classical, pq, named, [],
                                  [rng.choice(schemes)]])
            samples.append((rng.choice([1, 2, 3, 4, 5, 6, 99]),
                            rng.choice(heights + [49, 51, 99, 101]),
                            witness))
        checks.add_policy("rand-%d" % i, blob, samples)
        # Brute-force: Python lint membership == classical-only eval.
        for finding in vm.lint(expr):
            for h in heights + [49, 51, 99, 101]:
                opened = any(lo <= h and (hi is None or h < hi)
                             for lo, hi in finding.classical_only)
                assert opened == vm.evaluate(
                    expr, classical, vm.Context(finding.chain, h)), \
                    (i, finding.chain, h)
                brute += 1
    return checks, brute


LEAN_PREAMBLE = """import BitSolLint
open BitSol

set_option maxRecDepth 10000
set_option maxHeartbeats 0

def showBytes (bs : List Nat) : String :=
  String.intercalate "," (bs.map toString)

def showSpans (l : List (Nat × Option Nat)) : String :=
  String.join (l.map fun iv =>
    toString iv.1 ++ "-" ++
      (match iv.2 with | none => "inf" | some hi => toString hi) ++ ";")

def showOptBool : Option Bool → String
  | some b => "some " ++ toString b
  | none => "none"

def decodeOr (bs : List Nat) : Expr :=
  (decode bs).getD (.sig 0)

"""


def find_tool(name):
    path = shutil.which(name)
    if path:
        return path
    candidate = os.path.expanduser("~/.elan/bin/" + name)
    return candidate if os.path.exists(candidate) else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--with-rust", action="store_true",
                    help="also run cargo test -p bitsol-vm")
    args = ap.parse_args()

    checks, brute = build_checks()
    lake = find_tool("lake")
    if lake is None:
        print("FAIL: lake not found (expected on PATH or ~/.elan/bin)")
        return 1
    build = subprocess.run([lake, "build", "BitSolLint"], cwd=FORMAL,
                           capture_output=True, text=True)
    if build.returncode != 0:
        print("FAIL: lake build BitSolLint\n" + build.stdout + build.stderr)
        return 1
    gen_path = os.path.join(FORMAL, ".bitsol-conformance-gen.lean")
    try:
        with open(gen_path, "w") as fh:
            fh.write(LEAN_PREAMBLE)
            # Split into small chunks: one huge `do` block exceeds the
            # elaborator recursion depth.
            chunks = [checks.lean_lines[i:i + 40]
                      for i in range(0, len(checks.lean_lines), 40)]
            for i, chunk in enumerate(chunks):
                fh.write("def chunk%d : IO Unit := do\n" % i)
                fh.write("\n".join(chunk) + "\n\n")
            fh.write("def main : IO Unit := do\n")
            for i in range(len(chunks)):
                fh.write("  chunk%d\n" % i)
        run = subprocess.run([lake, "env", "lean", "--run", gen_path],
                             cwd=FORMAL, capture_output=True, text=True)
    finally:
        if os.path.exists(gen_path):
            os.remove(gen_path)
    if run.returncode != 0:
        print("FAIL: generated Lean program\n" + run.stdout + run.stderr)
        return 1
    got = {}
    for line in run.stdout.splitlines():
        if "=" in line:
            tag, value = line.split("=", 1)
            got[tag] = value
    mismatches = []
    for tag, want in sorted(checks.expected.items()):
        if got.get(tag) != want:
            mismatches.append((tag, want, got.get(tag)))
    extra = sorted(set(got) - set(checks.expected))
    print("checks: %d Lean-vs-Python comparisons, %d Python lint "
          "brute-force membership checks" % (len(checks.expected), brute))
    if mismatches or extra:
        for tag, want, have in mismatches[:30]:
            print("MISMATCH %s: python/vectors=%r lean=%r" % (tag, want, have))
        if extra:
            print("EXTRA Lean output tags:", extra[:10])
        print("FAIL: %d mismatches" % len(mismatches))
        return 1
    print("PASS: Lean model agrees with Python interpreter and vectors "
          "on all %d checks" % len(checks.expected))
    print("NOTE: Rust bitsol-vm has no lint function; lint agreement is "
          "Python + vectors only. Rust validate/evaluate/commitment "
          "agreement is via cargo test -p bitsol-vm.")
    if args.with_rust:
        cargo = shutil.which("cargo") or os.path.expanduser(
            "~/.cargo/bin/cargo")
        rust = subprocess.run([cargo, "test", "-p", "bitsol-vm"],
                              cwd=ROOT, capture_output=True, text=True)
        print(rust.stdout[-3000:])
        if rust.returncode != 0:
            print(rust.stderr[-3000:])
            print("FAIL: cargo test -p bitsol-vm")
            return 1
        print("PASS: cargo test -p bitsol-vm")
    return 0


if __name__ == "__main__":
    sys.exit(main())
