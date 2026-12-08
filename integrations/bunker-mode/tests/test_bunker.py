import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
import bunker as b  # noqa: E402


class Policy(unittest.TestCase):
    def test_truth_table(self):
        cases = {
            b.PQ_ONLY: {(0, 0): 0, (1, 0): 0, (0, 1): 1, (1, 1): 1},
            b.HYBRID_BOTH: {(0, 0): 0, (1, 0): 0, (0, 1): 0, (1, 1): 1},
            b.TRANSITION_EITHER: {(0, 0): 0, (1, 0): 1, (0, 1): 1, (1, 1): 1},
        }
        for mode, table in cases.items():
            for (c, p), want in table.items():
                self.assertEqual(b.authorize(mode, bool(c), bool(p)), bool(want), (mode, c, p))

    def test_unknown_mode(self):
        with self.assertRaises(ValueError):
            b.authorize("nope", True, True)


class Quorum(unittest.TestCase):
    ok = staticmethod(lambda who, m, s: s == b"sig-" + who.encode())

    def test_threshold(self):
        att = {"a": b"sig-a", "b": b"sig-b"}
        self.assertTrue(b.quorum_met(b"m", att, ["a", "b", "c"], 2, self.ok))
        self.assertFalse(b.quorum_met(b"m", att, ["a", "b", "c"], 3, self.ok))

    def test_unlisted_and_invalid_do_not_count(self):
        att = {"a": b"sig-a", "x": b"sig-x", "b": b"bad"}
        self.assertFalse(b.quorum_met(b"m", att, ["a", "b", "c"], 2, self.ok))

    def test_bad_threshold(self):
        for t in (0, 4):
            with self.assertRaises(ValueError):
                b.quorum_met(b"m", {}, ["a", "b", "c"], t, self.ok)


class Recovery(unittest.TestCase):
    def test_delay_enforced(self):
        r = b.Recovery(delay=100)
        r.request(10, b"c")
        with self.assertRaises(RuntimeError):
            r.execute(109)
        self.assertEqual(r.execute(110), b"c")

    def test_cancel_and_double_request(self):
        r = b.Recovery(delay=1)
        r.request(0, b"c")
        with self.assertRaises(RuntimeError):
            r.request(0, b"d")
        r.cancel()
        with self.assertRaises(RuntimeError):
            r.execute(5)


class Receipts(unittest.TestCase):
    def test_chain_detects_edit(self):
        log = b.ReceiptLog()
        log.append("register", {"n": 1})
        head = log.append("replace", {"n": 2})
        self.assertTrue(log.verify(head))
        log.entries[0]["payload"]["n"] = 9
        self.assertFalse(log.verify())

    def test_truncation_needs_stored_head(self):
        log = b.ReceiptLog()
        log.append("a", {})
        head = log.append("b", {})
        log.entries.pop()
        self.assertTrue(log.verify())         # chain alone cannot see it
        self.assertFalse(log.verify(head))    # a stored head can


if __name__ == "__main__":
    unittest.main()
