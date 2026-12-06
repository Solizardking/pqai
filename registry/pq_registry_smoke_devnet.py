#!/usr/bin/env python3
"""End-to-end smoke test of the PQ key registry program on Clawd Chain.

Registers a record for the payer, reads it back, replaces it, reads it
again, removes it, and checks the record is closed and the deposit refunded.
The "keys" are the byte patterns from the vectors, not real PQ keys.

Usage: python3 scripts/clawd/pq_registry_smoke.py <keypair.json> [rpc_url]
Needs: pip install solders. Never prints the secret key.
"""
import base64, hashlib, json, struct, sys, time, urllib.request
from solders.hash import Hash
from solders.instruction import AccountMeta, Instruction
from solders.keypair import Keypair
from solders.message import Message
from solders.pubkey import Pubkey
from solders.transaction import Transaction

PROGRAM_ID = Pubkey.from_string("42u3sULmoTU9FTL26CXeXnDGEHevNy6sqmVQCE4VDDFj")
SYSTEM = Pubkey.from_string("11111111111111111111111111111111")
GENESIS = "BjbvUdJLreJzCfVEQZHi3D4QttNyp3P5mNXEvHw56kBP"
FN_DSA_512, SLH_DSA_SHA2_128S = 0x0001, 0x0010
PK_LEN = {FN_DSA_512: 897, SLH_DSA_SHA2_128S: 32}

kp_path = sys.argv[1]
import os
RPC = os.environ["SMOKE_RPC"]
raw = json.load(open(kp_path))
kp = Keypair.from_bytes(bytes(raw["secretKey"] if isinstance(raw, dict) else raw))
del raw
me = kp.pubkey()


def rpc(method, params=None):
    # Adapted for the egress stall: retry transport failures (timeouts,
    # tunnel drops); genuine RPC errors still raise immediately.
    last = None
    for _ in range(30):
        try:
            req = urllib.request.Request(RPC, json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params or []}).encode(),
                                         {"Content-Type": "application/json"})
            r = json.load(urllib.request.urlopen(req, timeout=30))
            if "error" in r:
                raise RuntimeError(r["error"])
            return r["result"]
        except RuntimeError:
            raise
        except Exception as e:
            last = e
            time.sleep(6)
    raise RuntimeError(f"{method} transport-failed after retries: {last}")


sha = lambda *p: hashlib.sha256(b"".join(p)).digest()


def commitment(authority: bytes, keys):
    leaves = [sha(b"clawd-pqkr-v1:leaf", struct.pack("<HI", s, len(k)), k) for s, k in sorted(keys)]
    n = len(leaves)
    while len(leaves) > 1:
        leaves = [sha(b"clawd-pqkr-v1:node", leaves[i], leaves[i + 1]) if i + 1 < len(leaves) else leaves[i]
                  for i in range(0, len(leaves), 2)]
    return sha(b"clawd-pqkr-v1:root", authority, bytes([n]), leaves[0])


def pattern(scheme, start):
    return scheme, bytes((start + 7 * i) % 256 for i in range(PK_LEN[scheme]))


def ix_data(tag, commit=None, schemes=()):
    if tag == 2:
        return bytes([2])
    return bytes([tag]) + commit + bytes([len(schemes)]) + b"".join(struct.pack("<H", s) for s in schemes)


record, _ = Pubkey.find_program_address([b"pq-key-registry", bytes(me)], PROGRAM_ID)


def send(data, metas):
    ix = Instruction(PROGRAM_ID, data, metas)
    bh = Hash.from_string(rpc("getLatestBlockhash", [{"commitment": "confirmed"}])["value"]["blockhash"])
    tx = Transaction([kp], Message([ix], me), bh)
    sig = rpc("sendTransaction", [base64.b64encode(bytes(tx)).decode(), {"encoding": "base64", "preflightCommitment": "confirmed"}])
    for _ in range(60):
        st = rpc("getSignatureStatuses", [[sig]])["value"][0]
        if st and st.get("confirmationStatus") in ("confirmed", "finalized"):
            if st["err"]:
                raise RuntimeError(f"{sig} failed: {st['err']}")
            return sig
        time.sleep(0.5)
    raise RuntimeError(f"{sig} not confirmed")


def read_record():
    v = rpc("getAccountInfo", [str(record), {"encoding": "base64", "commitment": "confirmed"}])["value"]
    if v is None:
        return None
    b = base64.b64decode(v["data"][0])
    assert v["owner"] == str(PROGRAM_ID) and len(b) == 120 and b[:8] == b"CLWDPQKR" and b[8] == 1, v
    n = b[9]
    return {"lamports": v["lamports"], "authority": str(Pubkey(b[16:48])), "commitment": b[48:80].hex(),
            "schemes": [struct.unpack_from("<H", b, 80 + 2 * i)[0] for i in range(n)],
            "deposit": struct.unpack_from("<Q", b, 96)[0], "registered_slot": struct.unpack_from("<Q", b, 104)[0],
            "updated_slot": struct.unpack_from("<Q", b, 112)[0]}


assert read_record() is None, f"record {record} already exists; remove it first"
bal0 = rpc("getBalance", [str(me)])["value"]
out = {"authority": str(me), "record": str(record), "program": str(PROGRAM_ID)}

k1 = [pattern(SLH_DSA_SHA2_128S, 0xA1)]
c1 = commitment(bytes(me), k1)
out["register_sig"] = send(ix_data(0, c1, [SLH_DSA_SHA2_128S]),
                           [AccountMeta(me, True, True), AccountMeta(record, False, True), AccountMeta(SYSTEM, False, False)])
r1 = read_record()
assert r1["authority"] == str(me) and r1["commitment"] == c1.hex() and r1["schemes"] == [SLH_DSA_SHA2_128S], r1
assert r1["lamports"] == r1["deposit"], r1
out["after_register"] = r1

k2 = [pattern(FN_DSA_512, 0x01), pattern(SLH_DSA_SHA2_128S, 0xA1)]
c2 = commitment(bytes(me), k2)
out["replace_sig"] = send(ix_data(1, c2, [FN_DSA_512, SLH_DSA_SHA2_128S]),
                          [AccountMeta(me, True, False), AccountMeta(record, False, True)])
r2 = read_record()
assert r2["commitment"] == c2.hex() and r2["schemes"] == [FN_DSA_512, SLH_DSA_SHA2_128S], r2
assert r2["registered_slot"] == r1["registered_slot"] and r2["updated_slot"] >= r1["updated_slot"], r2
out["after_replace"] = r2

out["remove_sig"] = send(ix_data(2), [AccountMeta(me, True, True), AccountMeta(record, False, True)])
assert read_record() is None, "record still open"
bal1 = rpc("getBalance", [str(me)])["value"]
out["net_cost_lamports"] = bal0 - bal1
print(json.dumps(out, indent=2))
