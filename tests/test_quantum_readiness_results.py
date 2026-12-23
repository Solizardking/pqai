import json
import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
V2 = ROOT / "challenges/quantum-readiness/results-2026-12-22-v2.json"


class ResultsV2(unittest.TestCase):
    def setUp(self):
        self.doc = json.loads(V2.read_text(encoding="utf-8"))

    def test_shape(self):
        self.assertEqual(self.doc["schema"], "pqai/quantum-readiness-results/v2")
        self.assertEqual([r["challenge"] for r in self.doc["results"]], list(range(1, 11)))
        self.assertFalse(self.doc["production_authorization"])

    def test_receipts_succeeded(self):
        for r in self.doc["results"]:
            rec = r["devnet_receipt"]
            if rec:
                self.assertIsNone(rec["err"])
                self.assertEqual(len(rec["signature"]) in range(86, 89), True)

    def test_board_matches_receipt_where_same_quantity(self):
        by = {r["challenge"]: r for r in self.doc["results"]}
        self.assertEqual(by[6]["leaderboard"]["value"], by[6]["devnet_receipt"]["compute_units_consumed"])
        self.assertEqual(by[7]["leaderboard"]["value"], by[7]["devnet_receipt"]["wire_bytes"])
        self.assertEqual(by[8]["leaderboard"]["value"], by[8]["devnet_receipt"]["compute_units_consumed"])


if __name__ == "__main__":
    unittest.main()
