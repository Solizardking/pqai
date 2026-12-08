import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "src"))
import pqai_budget as b  # noqa: E402


class CompactU16(unittest.TestCase):
    def test_boundaries(self):
        for n, want in [(0, 1), (127, 1), (128, 2), (16383, 2), (16384, 3), (65535, 3)]:
            self.assertEqual(b.compact_u16_len(n), want, n)

    def test_out_of_range(self):
        for n in (-1, 65536):
            with self.assertRaises(ValueError):
                b.compact_u16_len(n)


class LegacySize(unittest.TestCase):
    def test_system_transfer_is_215_bytes(self):
        # 1 sig, 3 accounts (payer, dest, system program), data = 12 B transfer
        size = b.legacy_tx_size(1, 3, [b.Instruction(2, 12)])
        self.assertEqual(size, 215)

    def test_more_signatures_than_accounts_rejected(self):
        with self.assertRaises(ValueError):
            b.legacy_tx_size(3, 2, [])

    def test_each_extra_signature_adds_64(self):
        one = b.legacy_tx_size(1, 3, [])
        two = b.legacy_tx_size(2, 3, [])
        self.assertEqual(two - one, 64)

    def test_data_len_crosses_varint_boundary(self):
        at127 = b.legacy_tx_size(1, 2, [b.Instruction(1, 127)])
        at128 = b.legacy_tx_size(1, 2, [b.Instruction(1, 128)])
        self.assertEqual(at128 - at127, 2)  # 1 data byte + 1 extra length byte


class Budget(unittest.TestCase):
    def test_max_payload_is_exact_boundary(self):
        m = b.max_payload(1, 2)
        self.assertGreater(m, 0)
        self.assertLessEqual(b.legacy_tx_size(1, 2, [b.Instruction(1, m)]), b.LEGACY_LIMIT)
        self.assertGreater(b.legacy_tx_size(1, 2, [b.Instruction(1, m + 1)]), b.LEGACY_LIMIT)

    def test_no_room_returns_minus_one(self):
        self.assertEqual(b.max_payload(1, 2, limit=10), -1)

    def test_pk_plus_sig_payload_exceeds_legacy_limit_for_all_schemes(self):
        rows = {r[0]: r for r in b.scheme_report()}
        self.assertFalse(rows["slh-dsa-sha2-128s"][5])
        self.assertFalse(rows["ml-dsa-44"][5])  # 1312 + 2420 payload exceeds 1232
        # Falcon pk+sig = 1563 bytes also exceeds the legacy packet limit
        self.assertFalse(rows["fn-dsa-512 (Falcon-512)"][5])

    def test_signature_alone_fits_only_for_falcon(self):
        # signature-only payload (public key committed elsewhere)
        for name, (pk, sig) in b.SCHEMES.items():
            size = b.legacy_tx_size(1, 2, [b.Instruction(1, sig)])
            self.assertEqual(size <= b.LEGACY_LIMIT, name.startswith("fn-dsa"), name)

    def test_sizes_match_vectors(self):
        import json
        path = os.path.join(os.path.dirname(__file__), "..", "vectors", "pq-signatures-v1.json")
        with open(path) as f:
            entries = json.load(f)["entries"]
        got = {e["scheme_name"]: (e["public_key_len"], e["signature_len"]) for e in entries}
        self.assertEqual(got["fn-dsa-512"], b.SCHEMES["fn-dsa-512 (Falcon-512)"])
        self.assertEqual(got["slh-dsa-sha2-128s"], b.SCHEMES["slh-dsa-sha2-128s"])


if __name__ == "__main__":
    unittest.main()
