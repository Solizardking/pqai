import hashlib
import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "integrations/falcon-round3"), str(ROOT / "integrations/molt")]
import falcon512 as draft  # noqa: E402
import falcon_round3 as round3  # noqa: E402

PROFILES = json.loads((ROOT / "vectors/falcon/profiles.json").read_text())["profiles"]


def load(name):
    return json.loads((ROOT / name).read_text())


def vectors(name):
    return [tuple(bytes.fromhex(v[k]) for k in ("public_key_hex", "message_hex", "signature_hex"))
            for v in load(f"vectors/falcon/{name}.json")["vectors"]]


class Test(unittest.TestCase):
    def test_each_verifier_accepts_only_its_own_format(self):
        for own, other, name, count in ((round3, draft, "falcon-round3-512", 3), (draft, round3, "fn-dsa-draft-0.4.0-512", 1)):
            found = vectors(name)
            self.assertEqual(len(found), count)
            for v in found:
                self.assertTrue(own.verify(*v))
                self.assertFalse(other.verify(*v))

    def test_round3_vectors_are_the_official_ones(self):
        pins = load("vectors/solana-pq-key-registry-v1/fn_dsa_r3.json")["sets"][0]
        ours = load("vectors/falcon/falcon-round3-512.json")
        self.assertEqual(ours["source_rsp_sha256"], pins["rsp_sha256"])
        keys = {k["count"]: k["pk_sha256"] for k in pins["keys"]}
        for v in ours["vectors"]:
            self.assertEqual(hashlib.sha256(bytes.fromhex(v["public_key_hex"])).hexdigest(), keys[v["count"]])
        self.assertEqual(ours["vectors"][0]["signature_hex"], pins["signature"]["signature"])
        self.assertEqual(ours["vectors"][0]["message_hex"], pins["signature"]["message"])

    def test_draft_vector_is_the_one_in_the_shared_file(self):
        whole = load("vectors/pq-signatures-v1.json")
        entry = next(e for e in whole["entries"] if e["scheme_name"] == "fn-dsa-512")
        ours = load("vectors/falcon/fn-dsa-draft-0.4.0-512.json")["vectors"][0]
        self.assertEqual(ours, {"message_hex": whole["message_hex"], "public_key_hex": entry["public_key_hex"],
                                "signature_hex": entry["signature_hex"]})

    def test_every_falcon_file_has_exactly_one_profile(self):
        listed = [f for p in PROFILES.values() for f in p["files"]]
        self.assertEqual(len(listed), len(set(listed)))
        found = {str(p.relative_to(ROOT)) for p in (ROOT / "vectors").rglob("*.json")
                 if p.name != "profiles.json" and re.search(r"falcon|fn-?_?dsa", p.read_text(), re.I)}
        self.assertEqual(found, set(listed))
        for p in PROFILES.values():
            self.assertTrue((ROOT / p["verifier"]).is_file())

    def test_round3_rejects_changes(self):
        key, message, sig = vectors("falcon-round3-512")[0]
        self.assertFalse(round3.verify(key, message + b"x", sig))
        for at in (0, 5, 100, len(sig) - 1):
            bad = bytearray(sig)
            bad[at] ^= 1
            self.assertFalse(round3.verify(key, message, bytes(bad)), at)
        self.assertFalse(round3.verify(key, message, sig + b"\x00"))
        self.assertFalse(round3.verify(key, message, sig[:-1]))
        self.assertFalse(round3.verify(b"\x0a" + key[1:], message, sig))
        self.assertFalse(round3.verify(b"\x09" + b"\xff" * 896, message, sig))
        self.assertFalse(round3.verify(b"", b"", b""))


if __name__ == "__main__":
    unittest.main()
