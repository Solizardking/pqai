import base64
import gzip
import importlib.util
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("devnet_receipts", ROOT / "scripts/devnet_receipts.py")
receipts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(receipts)
INDEX = json.loads((ROOT / "receipts/devnet/index.json").read_text())
ROWS = {r["name"]: r for r in INDEX["receipts"]}


def raw(name):
    return json.loads(gzip.decompress((ROOT / f"receipts/devnet/raw/{name}.json.gz").read_bytes()))


class DevnetReceiptTests(unittest.TestCase):
    def test_ed25519_against_rfc_8032(self):
        public = bytes.fromhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
        signature = bytes.fromhex("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da"
                                  "085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00")
        self.assertTrue(receipts.ed25519_verify(public, b"\x72", signature))
        self.assertFalse(receipts.ed25519_verify(public, b"\x73", signature))

    def test_a_changed_transaction_is_refused(self):
        for name in ("registry-deploy", "challenge-06-transaction"):  # legacy and v1 formats
            target, reply = {"name": name, "kind": "transaction", "id": ROWS[name]["id"]}, raw(name)
            wire = bytearray(base64.b64decode(reply["result"]["transaction"][0]))
            version = ROWS[name]["facts"]["version"]
            wire[150 if version == 1 else -1] ^= 1  # inside the signed message
            reply["result"]["transaction"][0] = base64.b64encode(wire).decode()
            with self.assertRaisesRegex(ValueError, "signature does not verify"):
                receipts.facts(target, json.dumps(reply))

    def test_another_cluster_or_transaction_is_refused(self):
        with self.assertRaisesRegex(ValueError, "not Solana devnet"):
            receipts.facts({"name": "g", "kind": "genesis"}, json.dumps(
                {"result": "5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d"}))
        with self.assertRaisesRegex(ValueError, "different transaction"):
            receipts.facts({"name": "x", "kind": "transaction", "id": ROWS["registry-deploy"]["id"]},
                           json.dumps(raw("registry-smoke-remove")))

    def test_only_read_methods_can_be_called(self):
        self.assertFalse([m for m in receipts.READ_METHODS if not m.startswith("get")])
        self.assertIs(INDEX["authorization"], False)

    def test_reported_challenge_numbers_match_the_receipts(self):
        reported = json.loads((ROOT / "challenges/quantum-readiness/results-2026-12-22.json").read_text())
        checked = 0
        for r in reported["results"]:
            if "transaction" not in r:
                continue
            row = ROWS[f"challenge-{r['challenge']:02d}-transaction"]
            self.assertEqual(row["id"], r["transaction"])
            self.assertTrue(row["facts"]["succeeded"])
            for field in ("compute_units", "wire_bytes"):
                if field in r:
                    self.assertEqual(row["facts"][field], r[field], (r["name"], field))
                    checked += 1
        self.assertEqual(checked, 7)


if __name__ == "__main__":
    unittest.main()
