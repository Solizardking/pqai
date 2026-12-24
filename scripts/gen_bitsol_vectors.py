#!/usr/bin/env python3
"""Regenerate vectors/bitsol-vm-v1.json from the reference interpreter.

Usage: python3 scripts/gen_bitsol_vectors.py [--check]

--check exits non-zero if the committed file differs from what the interpreter
produces now (used by tests/CI). Any change to these vectors is a wire-format
change and needs a version bump, not a silent regeneration.
"""
import json
import os
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, os.path.join(ROOT, "src"))
import bitsol_vm as vm  # noqa: E402

OUT = os.path.join(ROOT, "vectors", "bitsol-vm-v1.json")

POLICIES = [
    ("either", "any(sig(ed25519), sig(fn-dsa-512))", [
        ("solana", 0, ["ed25519"], True),
        ("solana", 0, ["fn-dsa-512"], True),
        ("solana", 0, [], False),
        ("bitcoin", 0, ["secp256k1-schnorr"], False),
    ]),
    ("hybrid-then-pq-with-recovery",
     "any(all(before(400000000), sig(ed25519), sig(fn-dsa-512)),"
     " all(after(400000000), sig(fn-dsa-512)),"
     " all(after(420000000), sig(slh-dsa-sha2-128s)))", [
        ("solana", 399999999, ["ed25519", "fn-dsa-512"], True),
        ("solana", 399999999, ["fn-dsa-512"], False),
        ("solana", 399999999, ["ed25519"], False),
        ("solana", 400000000, ["fn-dsa-512"], True),
        ("solana", 400000000, ["ed25519"], False),
        ("solana", 419999999, ["slh-dsa-sha2-128s"], False),
        ("solana", 420000000, ["slh-dsa-sha2-128s"], True),
    ]),
    ("cross-chain",
     "any(all(chain(bitcoin), before(1000000), sig(secp256k1-schnorr)),"
     " all(chain(bitcoin), sig(slh-dsa-sha2-128s)),"
     " all(chain(solana), sig(fn-dsa-512)))", [
        ("bitcoin", 999999, ["secp256k1-schnorr"], True),
        ("bitcoin", 1000000, ["secp256k1-schnorr"], False),
        ("bitcoin", 1000000, ["slh-dsa-sha2-128s"], True),
        ("solana", 0, ["fn-dsa-512"], True),
        ("solana", 0, ["secp256k1-schnorr"], False),
        ("ethereum", 0, ["fn-dsa-512", "slh-dsa-sha2-128s"], False),
    ]),
    ("threshold-2-of-3", "thresh(2, sig(ed25519), sig(fn-dsa-512), sig(ml-dsa-44))", [
        ("tempo", 7, ["ed25519"], False),
        ("tempo", 7, ["ed25519", "ml-dsa-44"], True),
        ("tempo", 7, ["fn-dsa-512", "ml-dsa-44"], True),
    ]),
    ("zcash-orchard-hybrid", "all(chain(zcash), sig(redpallas), sig(slh-dsa-shake-128s))", [
        ("zcash", 3000000, ["redpallas"], False),
        ("zcash", 3000000, ["redpallas", "slh-dsa-shake-128s"], True),
        ("midnight", 3000000, ["redpallas", "slh-dsa-shake-128s"], False),
    ]),
    # Mainnet-anchored schedule used by the v2 poster (docs/brand/bitsol-vm-v2.*).
    # Appended after the v1 entries so existing vectors and commitments are unchanged.
    ("hybrid-then-pq-with-recovery-mainnet-anchored",
     "any(all(before(500000000), sig(ed25519), sig(fn-dsa-512)),"
     " all(after(500000000), sig(fn-dsa-512)),"
     " all(after(520000000), sig(slh-dsa-sha2-128s)))", [
        ("solana", 0, ["ed25519", "fn-dsa-512"], True),
        ("solana", 499999999, ["ed25519", "fn-dsa-512"], True),
        ("solana", 499999999, ["fn-dsa-512"], False),
        ("solana", 499999999, ["ed25519"], False),
        ("solana", 500000000, ["fn-dsa-512"], True),
        ("solana", 500000000, ["ed25519"], False),
        ("solana", 519999999, ["slh-dsa-sha2-128s"], False),
        ("solana", 520000000, ["slh-dsa-sha2-128s"], True),
        ("bitcoin", 500000000, ["fn-dsa-512"], True),
    ]),
]

# Each must be rejected by decode().
INVALID = [
    ("bad magic", "4253564e0101010" "0"),
    ("bad version", "4253564d020101" "00"),
    ("truncated sig", "4253564d010101"),
    ("trailing byte", "4253564d0101010000"),
    ("unknown opcode", "4253564d0108"),
    ("empty all", "4253564d010200"),
    ("threshold k=0", "4253564d01040001010100"),
    ("threshold k>n", "4253564d01040201010100"),
    ("17 children", "4253564d010311" + "010100" * 17),
]


def build():
    pols = []
    for name, text, cases in POLICIES:
        e = vm.parse_text(text)
        blob = vm.encode(e)
        lint = []
        for f in vm.lint(e):
            lint.append({
                "chain": vm.CHAINS[f.chain][0],
                "classical_only": [[lo, hi] for lo, hi in f.classical_only],
                "pq_unreachable": [[lo, hi] for lo, hi in f.pq_unreachable],
            })
        pols.append({
            "name": name,
            "text": vm.to_text(e),
            "policy_hex": blob.hex(),
            "commitment": vm.commitment(blob).hex(),
            "cases": [{"chain": c, "height": h, "verified": v, "authorized": ok}
                      for c, h, v, ok in cases],
            "lint": lint,
        })
    return {
        "description": "bitSOL VM v1 policy vectors. Reference interpreter: "
                       "src/bitsol_vm.py. 'verified' lists schemes the caller has "
                       "already verified; the VM verifies no signatures. "
                       "Intervals are [lo, hi) with null meaning unbounded.",
        "domain": vm.DOMAIN.decode(),
        "policies": pols,
        "invalid": [{"why": w, "policy_hex": h} for w, h in INVALID],
    }


def main():
    text = json.dumps(build(), indent=2) + "\n"
    if "--check" in sys.argv:
        with open(OUT) as f:
            if f.read() != text:
                print("vectors/bitsol-vm-v1.json is stale or was edited by hand")
                return 1
        print("ok   vectors/bitsol-vm-v1.json matches the interpreter")
        return 0
    with open(OUT, "w") as f:
        f.write(text)
    print("wrote", OUT)
    return 0


if __name__ == "__main__":
    sys.exit(main())
