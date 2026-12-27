import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

import shrincs_sizes as s  # noqa: E402


class ShrincsSizes(unittest.TestCase):
    def test_published_sizes_follow_from_the_parameters(self):
        self.assertEqual(s.PUBLIC_KEY, 48)
        self.assertEqual(s.stateful_size(1, 1), 548)
        self.assertEqual(s.stateful_size(255, 4), 4615)
        self.assertEqual(s.stateless_size(), 5777)

    def test_stateless_signature_exceeds_every_transaction_limit(self):
        self.assertGreater(s.stateless_size(), s.V1_LIMIT)
        self.assertGreater(s.V1_LIMIT, s.LEGACY_LIMIT)

    def test_deepest_leaf_is_the_exact_boundary(self):
        for limit in (s.LEGACY_LIMIT, s.V1_LIMIT):
            depth = s.deepest_leaf(limit)
            self.assertLessEqual(s.stateful_size(depth, 4) + s.PUBLIC_KEY, limit)
            self.assertGreater(s.stateful_size(depth + 1, 4) + s.PUBLIC_KEY, limit)
            self.assertEqual(depth, s.deepest_leaf(limit, index_bytes=1))
        self.assertEqual(s.deepest_leaf(100), 0)
        self.assertEqual(s.deepest_leaf(1 << 20), s.FXMSS_HEIGHT)

    def test_out_of_range_inputs_are_refused(self):
        for depth, index in ((0, 1), (256, 1), (1, 0), (1, 5)):
            with self.assertRaises(ValueError):
                s.stateful_size(depth, index)

    def test_the_document_names_the_same_revision_and_sizes(self):
        text = (ROOT / "docs" / "SHRINCS-RESEARCH.md").read_text(encoding="utf-8")
        revision = s.SPEC_URL.split("/")[-2]
        for needle in (revision, s.SPEC_SHA256, "| 5777 |", "548–4615"):
            self.assertIn(needle, text)


if __name__ == "__main__":
    unittest.main()
