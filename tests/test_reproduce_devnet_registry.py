import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import reproduce_devnet_registry as r  # noqa: E402


class Test(unittest.TestCase):
    def test_expected_bytes_come_from_the_receipt_and_match_the_docs(self):
        size, digest = r.deployed()
        self.assertEqual(size, 77896)
        for name in ("docs/DEVNET-DEPLOY.md", "evidence/records/registry-devnet.json"):
            text = (ROOT / name).read_text()
            self.assertIn(digest, text, name)
            self.assertIn(r.COMMIT, text, name)

    def test_the_v1_program_is_a_different_program(self):
        recorded = (ROOT / "registry/clawd-pq-registry-v1-program/program.so.sha256").read_text().split()[0]
        self.assertTrue(re.fullmatch("[0-9a-f]{64}", recorded))
        self.assertNotEqual(recorded, r.deployed()[1])


if __name__ == "__main__":
    unittest.main()
