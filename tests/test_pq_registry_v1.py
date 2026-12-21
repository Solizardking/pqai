import json
import os
import sys
import unittest

ROOT = os.path.join(os.path.dirname(__file__), "..")
sys.path.insert(0, os.path.join(ROOT, "src"))
import pq_registry_v1 as v1  # noqa: E402

with open(os.path.join(ROOT, "vectors", "solana-pq-key-registry-v1", "official-cross-impl.json")) as f:
    V = json.load(f)

h = bytes.fromhex


class Derivation(unittest.TestCase):
    def test_keygen_seeds(self):
        seed = h(V["wallet_seed"])
        for c in V["commitments"]:
            for k in c["keys"]:
                sid = int(k["scheme_id"], 16)
                self.assertEqual(v1.keygen_seed(seed, sid, k["key_index"]).hex(), k["keygen_seed"])

    def test_official_unit_vectors(self):
        # keygen/src/derive.rs `vectors` in the official repo.
        seed = bytes([7] * 32)
        self.assertEqual(v1.keygen_seed(seed, 0x0101, 0).hex(),
                         "7581ba9ff3fc0791b0f53b2ea30c649d445fd05d8897026811f0c653fb76b7db")
        self.assertEqual(v1.keygen_seed(seed, 0x0301, 2).hex(),
                         "b78da648659bec6ba1c83a1a2d4dd12367bb9cb4c161ebfa4faba4060e1d25af"
                         "31be92b6dbe4dadd637a8faa481b7a03")
        nonce = bytes(range(16))
        self.assertEqual(v1.unlock_of(seed, nonce).hex(),
                         "619cbffa15038e72694654973437a7a7c70a428bcf0da992e1b81b8db4c5563b")

    def test_locks(self):
        seed, l = h(V["wallet_seed"]), V["lock"]
        self.assertEqual(v1.unlock_of(seed, h(l["nonce"])).hex(), l["unlock"])
        self.assertEqual(v1.lock_of(h(l["unlock"])).hex(), l["lock"])
        self.assertEqual(v1.lock_of(v1.unlock_of(seed, h(l["nonce2"]))).hex(), l["lock2"])

    @unittest.skipUnless(__import__("importlib").util.find_spec("argon2"), "argon2-cffi not installed")
    def test_passphrase_lock(self):
        p = V["passphrase_lock"]
        s = v1.passphrase_secret(p["passphrase"], h(V["wallet_hex"]))
        self.assertEqual(v1.lock_of(v1.unlock_of(s, h(p["nonce"]))).hex(), p["lock"])


class Tree(unittest.TestCase):
    def test_merkle_unit_vectors(self):
        # interface/src/merkle.rs `hashes_use_length_prefixed_tags`.
        self.assertEqual(v1.node_hash(bytes(32), bytes(32)).hex(), V["empty_node"])
        self.assertEqual(v1.leaf_hash(0x0201, 3, bytes([9] * 32)).hex(),
                         "a2d5a546a6517510ee45ba4fe7cd62d3e06f970c40e7cfa87110f1a29136e0a1")
        ks = v1.encode_key_set(v1.parse_key_set(v1.DEFAULT_KEY_SET))
        self.assertEqual(ks, bytes([3, 1, 1, 1, 1, 2, 1, 1, 3, 1]))
        self.assertEqual(v1.registered_root(bytes([1] * 32), ks, bytes([2] * 32)).hex(),
                         "848849b829c231da29a4560875afeadbca472549e5319b5bc55a86f03ff4c536")

    def test_commitments_and_proofs(self):
        wallet = h(V["wallet_hex"])
        for c in V["commitments"]:
            entries = v1.parse_key_set(c["key_set"])
            self.assertEqual(v1.key_set_text(entries), c["key_set"])
            self.assertEqual(v1.encode_key_set(entries).hex(), c["key_set_encoded"])
            pks = {(int(k["scheme_id"], 16), k["key_index"]): h(k["pk"]) for k in c["keys"]}
            root, layers = v1.commitment(wallet, entries, pks)
            self.assertEqual(layers[-1][0].hex(), c["tree_root"])
            self.assertEqual(root.hex(), c["root"])
            for k in c["keys"]:
                sid = int(k["scheme_id"], 16)
                self.assertEqual(layers[0][k["leaf_index"]].hex(), k["leaf"])
                pr = v1.proof(layers, k["leaf_index"])
                self.assertEqual([p.hex() for p in pr], k["proof"])
                self.assertTrue(v1.verify_key(root, wallet, entries, sid, k["key_index"], h(k["pk_sha256"]), pr))
                self.assertFalse(v1.verify_key(root, bytes(32), entries, sid, k["key_index"], h(k["pk_sha256"]), pr))
            self.assertEqual(v1.verify_key_file(c["key_file"]), root)

    def test_key_file_tamper(self):
        doc = json.loads(json.dumps(V["commitments"][0]["key_file"]))
        doc["keys"][0]["imported"] = True  # not part of the root
        v1.verify_key_file(doc)
        doc["extra"] = 1
        with self.assertRaises(ValueError):
            v1.verify_key_file(doc)

    def test_clawd_mapping(self):
        self.assertEqual(v1.key_set_text(v1.key_set_from_clawd([0x0020, 0x0001, 0x0010])), v1.DEFAULT_KEY_SET)

    def test_rejects_bad_key_sets(self):
        for bad in ["", "0x0101=0", "0x0101=1,0x0101=1", "0x9999=1", "0x0101=33",
                    # ML-DSA-44 is mandatory (upstream 09fdd36, #37).
                    "0x0102=1", "0x0201=1,0x0301=1"]:
            with self.assertRaises((ValueError, KeyError)):
                v1.parse_key_set(bad)
        with self.assertRaises(ValueError):
            v1.key_set_from_clawd([0x0001, 0x0010])

    def test_deposits(self):
        self.assertEqual(v1.RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT, 1_684_320)
        self.assertEqual(v1.DEPOSIT_MAINNET_2026_12_11, 623_150)
        self.assertEqual(v1.deposit_at(2575), 623_150)


class Chain(unittest.TestCase):
    def test_pda(self):
        wallet = h(V["wallet_hex"])
        self.assertEqual(v1.b58encode(wallet), V["wallet"])
        for p in V["registry_pdas"]:
            addr, bump = v1.find_registry_address(h(p["program_id_hex"]), wallet)
            self.assertEqual(addr.hex(), p["registry_hex"])
            self.assertEqual(bump, p["bump"])

    def test_account_and_instructions(self):
        seed, wallet, l = h(V["wallet_seed"]), h(V["wallet_hex"]), V["lock"]
        root = h(V["commitments"][0]["root"])
        n1, n2 = h(l["nonce"]), h(l["nonce2"])
        ix = V["instructions"]
        self.assertEqual(v1.ix_create(root, n1, h(l["lock"])).hex(), ix["create"])
        self.assertEqual(v1.ix_update(root, h(l["unlock"]), n2, h(l["lock2"])).hex(), ix["update"])
        self.assertEqual(v1.ix_close(v1.unlock_of(seed, n2)).hex(), ix["close"])
        self.assertEqual(ix["create_with_deposit"]["deposit"], v1.RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT)
        prog = v1.b58decode(V["registry_account"]["program_id"])
        _, bump = v1.find_registry_address(prog, wallet)
        acct = v1.pack_account(bump, wallet, root, n1, h(l["lock"]))
        self.assertEqual(acct.hex(), V["registry_account"]["hex"])
        self.assertEqual(v1.unpack_account(acct)["root"], root)


if __name__ == "__main__":
    unittest.main()
