import json
import os
import sys
import unittest

HERE = os.path.dirname(__file__)
sys.path.insert(0, os.path.join(HERE, ".."))
import falcon512 as f  # noqa: E402

VEC = os.path.join(HERE, "..", "..", "..", "vectors", "pq-signatures-v1.json")


def load():
    d = json.load(open(VEC))
    e = next(x for x in d["entries"] if x["scheme_name"] == "fn-dsa-512")
    return (bytes.fromhex(e["public_key_hex"]), bytes.fromhex(e["signature_hex"]),
            bytes.fromhex(d["message_hex"]))


class Vector(unittest.TestCase):
    def setUp(self):
        self.pk, self.sig, self.msg = load()

    def test_accepts_repo_vector(self):
        self.assertTrue(f.verify(self.pk, self.msg, self.sig))

    def test_rejects_other_message(self):
        self.assertFalse(f.verify(self.pk, self.msg + b"x", self.sig))

    def test_rejects_other_context(self):
        self.assertFalse(f.verify(self.pk, self.msg, self.sig, ctx=b"c"))

    def test_rejects_tampered_nonce(self):
        bad = bytearray(self.sig)
        bad[5] ^= 1
        self.assertFalse(f.verify(self.pk, self.msg, bytes(bad)))

    def test_rejects_tampered_body(self):
        bad = bytearray(self.sig)
        bad[100] ^= 0x10
        self.assertFalse(f.verify(self.pk, self.msg, bytes(bad)))

    def test_rejects_wrong_key(self):
        bad = bytearray(self.pk)
        bad[10] ^= 1
        self.assertFalse(f.verify(bytes(bad), self.msg, self.sig))

    def test_rejects_bad_lengths_and_headers(self):
        self.assertFalse(f.verify(self.pk[:-1], self.msg, self.sig))
        self.assertFalse(f.verify(self.pk, self.msg, self.sig[:-1]))
        self.assertFalse(f.verify(b"\x08" + self.pk[1:], self.msg, self.sig))
        self.assertFalse(f.verify(self.pk, self.msg, b"\x3a" + self.sig[1:]))

    def test_rejects_nonzero_padding(self):
        bad = bytearray(self.sig)
        bad[-1] = 1
        self.assertFalse(f.verify(self.pk, self.msg, bytes(bad)))

    def test_rejects_out_of_range_key_coefficient(self):
        bad = bytearray(self.pk)
        bad[1:] = b"\xff" * 896
        self.assertFalse(f.verify(bytes(bad), self.msg, self.sig))

    def test_matches_rust_intermediates(self):
        # s1[:5] printed by fn-dsa-comm 0.4.0 for this vector (mq:: functions).
        h = f.decode_pk(self.pk)
        nonce, s2 = f.decode_sig(self.sig)
        c = f.hash_to_point(nonce, f.message_representative(self.pk, self.msg))
        self.assertEqual(c[:5], [2562, 2145, 3525, 3048, 8367])
        t = f._intt(f._mul_ntt(f._ntt([x % f.Q for x in s2]), h))
        self.assertEqual([(a - b) % f.Q for a, b in zip(c, t)][:5],
                         [194, 12129, 12230, 68, 174])


class BoundaryVectors(unittest.TestCase):
    """Verdicts of fn-dsa-vrfy 0.4.0 itself, including |s1_i| and |s2_i| at 840 and 841."""

    def test_all(self):
        path = os.path.join(HERE, "..", "..", "..", "vectors", "falcon", "fn-dsa-draft-0.4.0-512-boundary.json")
        with open(path) as fh:
            doc = json.load(fh)
        cases = doc if isinstance(doc, list) else doc["vectors"]
        self.assertEqual(len(cases), 52)
        h = bytes.fromhex
        for c in cases:
            with self.subTest(c["name"]):
                self.assertEqual(f.verify(h(c["pk"]), h(c["msg"]), h(c["sig"]), ctx=h(c["ctx"])), c["expect"])


if __name__ == "__main__":
    unittest.main()
