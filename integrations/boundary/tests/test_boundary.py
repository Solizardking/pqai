import ast
import hashlib
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "scripts")]
import boundary as b  # noqa: E402
import devnet_receipts as ed  # noqa: E402

SEED = hashlib.sha256(b"pqai boundary unit test key, never fund").digest()


def b58decode(text):
    n = 0
    for c in text:
        n = n * 58 + ed.ALPHABET.index(c)
    return n.to_bytes(32, "big")


def point(p):
    z = pow(p[2], ed.P - 2, ed.P)
    x, y = p[0] * z % ed.P, p[1] * z % ed.P
    return (y | (x & 1) << 255).to_bytes(32, "little")


def test_sign(message):
    """Stands in for the person's wallet. The boundary itself has no signing code."""
    h = hashlib.sha512(SEED).digest()
    a = int.from_bytes(h[:32], "little") & ((1 << 254) - 8) | 1 << 254
    r = int.from_bytes(hashlib.sha512(h[32:] + message).digest(), "little") % ed.L
    big_r, public = point(ed._mul(r, ed.BASE)), point(ed._mul(a, ed.BASE))
    k = int.from_bytes(hashlib.sha512(big_r + public + message).digest(), "little") % ed.L
    return big_r + ((r + k * a) % ed.L).to_bytes(32, "little")


KEY = ed.b58encode(point(ed._mul(int.from_bytes(hashlib.sha512(SEED).digest()[:32], "little")
                                 & ((1 << 254) - 8) | 1 << 254, ed.BASE)))


class Chain:
    def __init__(self, genesis=b.DEVNET):
        self.genesis, self.slot, self.calls = genesis, 100, []

    def __call__(self, method, params):
        self.calls.append(method)
        return {"getGenesisHash": self.genesis, "getSlot": self.slot}.get(method)


def door(chain, keys=(KEY,), **more):
    return b.Boundary(chain, lambda key, m, s: ed.ed25519_verify(b58decode(key), m, s), keys, **more)


class Test(unittest.TestCase):
    def setUp(self):
        self.chain = Chain()
        self.door = door(self.chain)

    def ask(self, **more):
        return self.door.ask(**{"target": "bunker-mode", "action": "rotate the test vault", "payload": b"x", "key": KEY,
                                **more})

    def test_only_reads_pass(self):
        self.door.read("getSlot", [])
        for method in ("sendTransaction", "requestAirdrop", "simulateTransaction", "getslot", ""):
            with self.assertRaises(b.Refused):
                self.door.read(method, [])
        self.assertEqual(set(self.chain.calls), {"getGenesisHash", "getSlot"})

    def test_mainnet_and_testnet_are_refused(self):
        for genesis in b.PUBLIC_CLUSTERS:
            with self.assertRaises(b.Refused):
                door(Chain(genesis)).read("getSlot", [])
            with self.assertRaises(b.Refused):
                door(Chain(genesis), local_genesis=genesis)

    def test_switching_the_cluster_later_is_noticed(self):
        request = self.ask()
        self.chain.genesis = next(iter(b.PUBLIC_CLUSTERS))
        with self.assertRaises(b.Refused):
            self.door.answer(request["id"], test_sign(b.offchain_message(request["text"])))

    def test_approval_works_once_and_authorizes_nothing(self):
        request = self.ask()
        signature = test_sign(b.offchain_message(request["text"]))
        done = self.door.answer(request["id"], signature)
        self.assertEqual(done["status"], "approved_by_test_key")
        self.assertIs(done["authorization"], False)
        self.assertIs(request["authorization"], False)
        with self.assertRaises(b.Refused):
            self.door.answer(request["id"], signature)

    def test_approval_does_not_move_to_another_request(self):
        first, second = self.ask(), self.ask()
        with self.assertRaises(b.Refused):
            self.door.answer(second["id"], test_sign(b.offchain_message(first["text"])))

    def test_expiry(self):
        request = self.ask(life=5)
        self.chain.slot += 6
        with self.assertRaises(b.Refused):
            self.door.answer(request["id"], test_sign(b.offchain_message(request["text"])))

    def test_bad_requests(self):
        for more in ({"key": "11111111111111111111111111111111"}, {"target": "musebook"}, {"life": 0}, {"life": 10**6},
                     {"life": True}, {"action": "a | action: b"}, {"action": "a\nb"}, {"action": ""}):
            with self.subTest(more), self.assertRaises(b.Refused):
                self.ask(**more)
        with self.assertRaises(b.Refused):
            door(self.chain, keys=()).ask("clawd-wallet", "anything", b"", KEY)

    def test_a_request_is_never_a_transaction(self):
        self.assertEqual(b.offchain_message("x")[0], 0xFF)

    def test_the_code_cannot_reach_a_network_a_shell_or_a_secret(self):
        allowed = {"__future__", "hashlib", "re", "secrets", "typing"}
        policy = allowed | {"json", "dataclasses"}
        for path, names in ((HERE / "boundary.py", allowed), (HERE.parent / "bunker-mode/bunker.py", policy)):
            tree = ast.parse(path.read_text())
            used = {n.module if isinstance(n, ast.ImportFrom) else a.name
                    for n in ast.walk(tree) if isinstance(n, (ast.Import, ast.ImportFrom)) for a in n.names}
            self.assertLessEqual(used, names, path.name)
            calls = {n.func.id for n in ast.walk(tree) if isinstance(n, ast.Call) and isinstance(n.func, ast.Name)}
            self.assertFalse(calls & {"open", "exec", "eval", "compile", "__import__", "getattr"}, path.name)
        page = (HERE.parent / "bunkr/index.html").read_text()
        for word in ("fetch(", "XMLHttpRequest", "WebSocket", "signTransaction", "signMessage", "window.solana", "<script src"):
            self.assertNotIn(word, page)


if __name__ == "__main__":
    unittest.main()
