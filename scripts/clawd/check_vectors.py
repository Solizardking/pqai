#!/usr/bin/env python3
"""Independent (stdlib-only) re-derivation of the Clawd Chain vectors.

Recomputes, from the JSON alone, every hash and byte string that does not
need a signature-scheme implementation: registry leaves, Merkle roots,
commitments, inclusion proofs, instruction data, record bytes, and the
HKDF-SHA512 PQ seed derivation. PDA addresses and PQ public keys/signatures
are not rechecked here (they need ed25519 curve checks and the PQ schemes).

Usage: python3 scripts/clawd/check_vectors.py
"""
import hashlib, hmac, json, os, struct, sys

ROOT = os.path.join(os.path.dirname(__file__), "..", "..", "vectors")
sha = lambda *parts: hashlib.sha256(b"".join(parts)).digest()
fails = 0

def check(cond, what):
    global fails
    if not cond:
        fails += 1
        print("FAIL", what)

def leaf(sid, pk):
    return sha(b"clawd-pqkr-v1:leaf", struct.pack("<HI", sid, len(pk)), pk)

def node(l, r):
    return sha(b"clawd-pqkr-v1:node", l, r)

def tree_levels(leaves):
    lv = [leaves]
    while len(lv[-1]) > 1:
        cur = lv[-1]
        lv.append([node(cur[i], cur[i + 1]) if i + 1 < len(cur) else cur[i] for i in range(0, len(cur), 2)])
    return lv

def proof(leaves, idx):
    lv, out, i = tree_levels(leaves), b"", idx
    steps = []
    for level in lv[:-1]:
        s = i ^ 1
        if s < len(level):
            steps.append(bytes([1 if s < i else 0]) + level[s])
        i //= 2
    return bytes([idx, len(leaves), len(steps)]) + b"".join(steps)

reg = json.load(open(os.path.join(ROOT, "pq-key-registry-v1.json")))
for c in reg["cases"]:
    auth = bytes.fromhex(c["authority_hex"])
    keys = [(k["scheme_id"], bytes.fromhex(k["public_key_hex"])) for k in c["keys"]]
    for n, (_, pk) in enumerate(keys):
        start = pk[0]
        check(pk == bytes((start + 7 * i) % 256 for i in range(len(pk))), f"{c['name']} key pattern {n}")
    leaves = [leaf(s, pk) for s, pk in keys]
    check([l.hex() for l in leaves] == c["leaf_hashes_hex"], c["name"] + " leaves")
    root = tree_levels(leaves)[-1][0]
    check(root.hex() == c["merkle_root_hex"], c["name"] + " root")
    commit = sha(b"clawd-pqkr-v1:root", auth, bytes([len(keys)]), root)
    check(commit.hex() == c["commitment_hex"], c["name"] + " commitment")
    check([proof(leaves, i).hex() for i in range(len(keys))] == c["inclusion_proofs_hex"], c["name"] + " proofs")
    ids = b"".join(struct.pack("<H", s) for s, _ in keys)
    body = commit + bytes([len(keys)]) + ids
    check(c["register_data_hex"] == (b"\x00" + body).hex(), c["name"] + " register data")
    check(c["replace_data_hex"] == (b"\x01" + body).hex(), c["name"] + " replace data")
    check(c["remove_data_hex"] == "02", c["name"] + " remove data")
    r = c["record"]
    rec = (b"CLWDPQKR" + bytes([1, len(keys)]) + b"\x00" * 6 + auth + commit
           + ids + b"\x00" * (16 - len(ids))
           + struct.pack("<QQQ", r["deposit_lamports"], r["registered_slot"], r["updated_slot"]))
    check(len(rec) == reg["record_len"] and rec.hex() == r["bytes_hex"], c["name"] + " record bytes")

def hkdf_sha512(salt, ikm, info, length):
    prk = hmac.new(salt, ikm, hashlib.sha512).digest()
    okm, t, i = b"", b"", 1
    while len(okm) < length:
        t = hmac.new(prk, t + info + bytes([i]), hashlib.sha512).digest()
        okm += t
        i += 1
    return okm[:length]

sig = json.load(open(os.path.join(ROOT, "pq-signatures-v1.json")))
seed = bytes.fromhex(sig["ed25519_seed_hex"])
for e in sig["entries"]:
    info = b"clawd-pq-keygen-v1" + struct.pack("<HI", e["scheme_id"], e["index"])
    okm = hkdf_sha512(b"clawd-pq-keygen-v1", seed, info, 64)
    check(okm.hex() == e["derived_seed_hex"], e["scheme_name"] + " hkdf")
    s = bytes.fromhex(e["signature_hex"])
    check(len(s) == e["signature_len"] and hashlib.sha256(s).hexdigest() == e["signature_sha256_hex"], e["scheme_name"] + " sig digest")
    if e["scheme_name"].startswith("slh-dsa"):
        # FIPS 205 public key = PK.seed || PK.root; PK.seed is okm[32..48].
        check(bytes.fromhex(e["public_key_hex"])[:16] == okm[32:48], e["scheme_name"] + " pk_seed")

print("checked", len(reg["cases"]), "registry cases and", len(sig["entries"]), "signature entries:", "OK" if fails == 0 else f"{fails} FAILURES")
sys.exit(1 if fails else 0)
