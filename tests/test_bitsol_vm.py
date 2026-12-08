import hashlib
import itertools
import json
import os
import random
import struct
import sys
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, os.path.join(ROOT, "src"))

import bitsol_vm as vm  # noqa: E402

VECTORS = os.path.join(ROOT, "vectors", "bitsol-vm-v1.json")


class Encoding(unittest.TestCase):
    def test_hand_encoded_bytes(self):
        # Written byte by byte, independently of encode():
        # any(2, sig(0x8001), sig(0x0001))
        want = b"BSVM" + bytes([1, 0x03, 2, 0x01]) + struct.pack("<H", 0x8001) \
            + bytes([0x01]) + struct.pack("<H", 0x0001)
        e = vm.parse_text("any(sig(ed25519), sig(fn-dsa-512))")
        self.assertEqual(vm.encode(e), want)
        self.assertEqual(vm.decode(want), e)
        self.assertEqual(vm.commitment(want),
                         hashlib.sha256(b"bitsol-vm/policy/v1" + want).digest())

    def test_heights_are_u64_le(self):
        blob = vm.encode(vm.Before(0x0102030405060708))
        self.assertEqual(blob[5:], bytes([0x05, 8, 7, 6, 5, 4, 3, 2, 1]))

    def test_round_trip_random(self):
        rng = random.Random(7)
        schemes = sorted(vm.SCHEMES)

        def gen(depth):
            r = rng.random()
            if depth > 4 or r < 0.35:
                return vm.Sig(rng.choice(schemes))
            if r < 0.45:
                return vm.Before(rng.randrange(1 << 64))
            if r < 0.55:
                return vm.After(rng.randrange(1 << 64))
            if r < 0.6:
                return vm.Chain(rng.randrange(256))
            kids = tuple(gen(depth + 1) for _ in range(rng.randint(1, 3)))
            if r < 0.75:
                return vm.All(kids)
            if r < 0.9:
                return vm.Any_(kids)
            return vm.Threshold(rng.randint(1, len(kids)), kids)

        for _ in range(300):
            e = gen(0)
            blob = vm.encode(e)
            self.assertEqual(vm.decode(blob), e)
            self.assertEqual(vm.parse_text(vm.to_text(e)), e)

    def test_limits(self):
        deep = vm.Sig(1)
        for _ in range(16):
            deep = vm.All((deep,))
        with self.assertRaises(vm.PolicyError):
            vm.encode(deep)
        wide = vm.All(tuple(vm.All(tuple(vm.Sig(1) for _ in range(16)))
                            for _ in range(4)))
        with self.assertRaises(vm.PolicyError):
            vm.encode(wide)  # 69 nodes
        with self.assertRaises(vm.PolicyError):
            vm.encode(vm.Threshold(3, (vm.Sig(1), vm.Sig(2))))
        with self.assertRaises(vm.PolicyError):
            vm.encode(vm.Any_(()))

    def test_commitment_rejects_garbage(self):
        with self.assertRaises(vm.PolicyError):
            vm.commitment(b"BSVM\x01\x01\x01\x00\x00")


class Evaluation(unittest.TestCase):
    def test_monotone_in_signatures(self):
        """Adding verified schemes never revokes authorization."""
        e = vm.parse_text(vm.DEMO_POLICIES[1][1])
        schemes = [0x8001, 0x0001, 0x0010, 0x0020]
        for h in (0, 399_999_999, 400_000_000, 420_000_000):
            ctx = vm.Context(2, h)
            for r in range(len(schemes) + 1):
                for sub in itertools.combinations(schemes, r):
                    if vm.evaluate(e, sub, ctx):
                        for extra in schemes:
                            self.assertTrue(vm.evaluate(e, set(sub) | {extra}, ctx))

    def test_unknown_scheme_ids_are_just_unsatisfied(self):
        e = vm.Sig(0x7777)
        self.assertFalse(vm.evaluate(e, [], vm.Context(2, 0)))
        self.assertTrue(vm.evaluate(e, [0x7777], vm.Context(2, 0)))


class Lint(unittest.TestCase):
    def finding(self, text, chain="solana"):
        (f,) = vm.lint(vm.parse_text(text), [vm.CHAIN_IDS[chain]])
        return f

    def test_either_is_open_forever(self):
        f = self.finding("any(sig(ed25519), sig(fn-dsa-512))")
        self.assertEqual(f.classical_only, [(0, None)])
        self.assertEqual(f.pq_unreachable, [])

    def test_pq_only_is_closed(self):
        f = self.finding("sig(fn-dsa-512)")
        self.assertEqual(f.classical_only, [])
        self.assertEqual(f.pq_unreachable, [])

    def test_transition_closes(self):
        f = self.finding("any(all(before(100), sig(ed25519)), sig(fn-dsa-512))")
        self.assertEqual(f.classical_only, [(0, 100)])

    def test_classical_only_policy_flags_no_pq(self):
        f = self.finding("sig(ed25519)")
        self.assertTrue(f.no_pq_named)
        self.assertEqual(f.pq_unreachable, [(0, None)])

    def test_late_reopened_hatch_is_found(self):
        # A classical "recovery" that unlocks later is still an escape hatch.
        f = self.finding("any(sig(fn-dsa-512), all(after(500), sig(ed25519)))")
        self.assertEqual(f.classical_only, [(500, None)])

    def test_lint_agrees_with_brute_force(self):
        rng = random.Random(11)
        texts = [p[1] for p in vm.DEMO_POLICIES] + [
            "thresh(2, sig(ed25519), sig(fn-dsa-512), all(after(50), sig(p256-ecdsa)))",
            "any(all(chain(ethereum), before(20), sig(secp256k1-ecdsa)), sig(ml-dsa-44))",
        ]
        for text in texts:
            e = vm.parse_text(text)
            classical = [s for s in vm._schemes(e) if vm.is_classical(s)]
            for f in vm.lint(e):
                for _ in range(200):
                    h = rng.choice([0, 1, 19, 20, 49, 50, 51, 999_999, 1_000_000,
                                    399_999_999, 400_000_000, 420_000_000,
                                    rng.randrange(1 << 40)])
                    opened = any(lo <= h and (hi is None or h < hi)
                                 for lo, hi in f.classical_only)
                    self.assertEqual(opened, vm.evaluate(e, classical,
                                                         vm.Context(f.chain, h)), text)


class Vectors(unittest.TestCase):
    def test_vectors(self):
        with open(VECTORS) as fh:
            data = json.load(fh)
        self.assertEqual(data["domain"], vm.DOMAIN.decode())
        for p in data["policies"]:
            blob = bytes.fromhex(p["policy_hex"])
            e = vm.decode(blob)
            self.assertEqual(vm.encode(e), blob, p["name"])
            self.assertEqual(vm.parse_text(p["text"]), e, p["name"])
            self.assertEqual(vm.commitment(blob).hex(), p["commitment"], p["name"])
            for c in p["cases"]:
                got = vm.evaluate(e, [vm.SCHEME_IDS[s] for s in c["verified"]],
                                  vm.Context(vm.CHAIN_IDS[c["chain"]], c["height"]))
                self.assertEqual(got, c["authorized"], (p["name"], c))
        for bad in data["invalid"]:
            with self.assertRaises(vm.PolicyError, msg=bad["why"]):
                vm.decode(bytes.fromhex(bad["policy_hex"]))

    def test_generator_is_in_sync(self):
        import subprocess
        r = subprocess.run([sys.executable, os.path.join(ROOT, "scripts",
                                                         "gen_bitsol_vectors.py"),
                            "--check"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)


class CLI(unittest.TestCase):
    def test_demo_runs(self):
        import contextlib
        import io
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.assertEqual(vm.main(["demo"]), 0)
        out = buf.getvalue()
        self.assertIn("OPEN", out)
        self.assertIn("CLOSED", out)
        self.assertIn("CLOSES", out)


if __name__ == "__main__":
    unittest.main()
