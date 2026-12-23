import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

PATH = Path(__file__).resolve().parents[1] / "scripts/quantum_readiness.py"
spec = importlib.util.spec_from_file_location("quantum_readiness", PATH)
q = importlib.util.module_from_spec(spec)
spec.loader.exec_module(q)


class Readiness(unittest.TestCase):
    def test_all_challenges_start_unsubmitted(self):
        report = q.build_report()
        self.assertEqual([x["id"] for x in report["challenges"]], list(range(1, 11)))
        self.assertTrue(all(x["judge_status"] == "not_submitted" for x in report["challenges"]))
        self.assertFalse(report["signature_verification_performed"])
        self.assertEqual(report["onchain_transactions"], 0)

    def test_payload_budgets(self):
        s = q.build_report()["schemes"]
        self.assertEqual(s["fn-dsa-512"]["combined_payload_bytes"], 1563)
        self.assertEqual(s["ml-dsa-44"]["combined_payload_bytes"], 3732)
        self.assertEqual(s["slh-dsa-sha2-128s"]["combined_payload_bytes"], 7888)
        self.assertFalse(s["slh-dsa-sha2-128s"]["fits_v1_payload_only"])
        self.assertTrue(s["ml-dsa-44"]["fits_v1_payload_only"])

    def test_digest_drift_is_not_silently_accepted(self):
        data = json.loads(q.VECTOR.read_text())
        data["entries"][0]["signature_sha256_hex"] = "00" * 32
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "vectors.json"
            path.write_text(json.dumps(data))
            with self.assertRaises(ValueError):
                q.build_report(path)

    def test_missing_vector_is_rejected(self):
        data = json.loads(q.VECTOR.read_text())
        data["entries"].pop()
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "vectors.json"
            path.write_text(json.dumps(data))
            with self.assertRaises(ValueError):
                q.build_report(path)
