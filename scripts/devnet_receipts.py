#!/usr/bin/env python3
"""Keep raw Solana devnet RPC responses, and re-check them offline.

    python3 scripts/devnet_receipts.py             check the committed receipts (no network)
    python3 scripts/devnet_receipts.py --capture   fetch them again, read-only

`receipts/devnet/targets.json` lists what to fetch. Each response is stored exactly as
received, gzip-compressed, in `receipts/devnet/raw/`. `receipts/devnet/index.json` is
derived from those bytes, and checking derives it again and compares.

What a receipt shows: this RPC returned these bytes for this request. The Ed25519
signatures on a transaction are verified here, so its content was signed by those keys.
Whether the cluster included it is the RPC's word, not a proof.

Only read methods are used. Nothing is signed or sent, and no key is needed.
"""
import base64
import gzip
import hashlib
import json
import sys
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOME = ROOT / "receipts/devnet"
RPC = "https://api.devnet.solana.com"
GENESIS = "EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG"
READ_METHODS = {"getGenesisHash", "getTransaction", "getAccountInfo"}
LOADER = "BPFLoaderUpgradeab1e11111111111111111111111"
ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58encode(raw):
    n, out = int.from_bytes(raw, "big"), ""
    while n:
        n, r = divmod(n, 58)
        out = ALPHABET[r] + out
    return "1" * (len(raw) - len(raw.lstrip(b"\0"))) + out


# --- Ed25519 verification, from RFC 8032 section 6. Public data only, so speed and timing do not matter.
P = 2**255 - 19
L = 2**252 + 27742317777372353535851937790883648493
D = -121665 * pow(121666, P - 2, P) % P
SQRT_M1 = pow(2, (P - 1) // 4, P)


def _add(p, q):
    a, b = (p[1] - p[0]) * (q[1] - q[0]) % P, (p[1] + p[0]) * (q[1] + q[0]) % P
    c, d = 2 * p[3] * q[3] * D % P, 2 * p[2] * q[2] % P
    e, f, g, h = b - a, d - c, d + c, b + a
    return e * f % P, g * h % P, f * g % P, e * h % P


def _mul(s, p):
    q = (0, 1, 1, 0)
    while s:
        if s & 1:
            q = _add(q, p)
        p, s = _add(p, p), s >> 1
    return q


def _decode(raw):
    y = int.from_bytes(raw, "little")
    sign, y = y >> 255, y & (1 << 255) - 1
    if y >= P:
        return None
    x2 = (y * y - 1) * pow(D * y * y + 1, P - 2, P) % P
    x = pow(x2, (P + 3) // 8, P)
    if (x * x - x2) % P:
        x = x * SQRT_M1 % P
    if (x * x - x2) % P or (x == 0 and sign):
        return None
    if x & 1 != sign:
        x = P - x
    return x, y, 1, x * y % P


BASE = _decode((4 * pow(5, P - 2, P) % P).to_bytes(32, "little"))


def ed25519_verify(public, message, signature):
    a, r, s = _decode(public), _decode(signature[:32]), int.from_bytes(signature[32:], "little")
    if a is None or r is None or s >= L:
        return False
    h = int.from_bytes(hashlib.sha512(signature[:32] + public + message).digest(), "little") % L
    left, right = _mul(s, BASE), _add(r, _mul(h, a))
    return (left[0] * right[2] - right[0] * left[2]) % P == 0 and (left[1] * right[2] - right[1] * left[2]) % P == 0


# --- reading a transaction ---
def _short(raw, at):
    value = shift = 0
    while True:
        byte = raw[at]
        value, at, shift = value | (byte & 127) << shift, at + 1, shift + 7
        if byte < 128:
            return value, at


def read_transaction(raw):
    """(version, signatures, signer keys, signed message). Legacy, v0 and v1 formats."""
    if raw[0] == 0x81:  # v1 (SIMD-0385): the message comes first and the signatures last
        signers, addresses = raw[1], raw[41]
        keys = [raw[42 + 32 * i:74 + 32 * i] for i in range(addresses)]
        body = len(raw) - 64 * signers
        return 1, [raw[body + 64 * i:body + 64 * i + 64] for i in range(signers)], keys[:signers], raw[:body]
    count, at = _short(raw, 0)
    signatures = [raw[at + 64 * i:at + 64 * i + 64] for i in range(count)]
    message = raw[at + 64 * count:]
    version, start = (message[0] & 127, 1) if message[0] & 128 else ("legacy", 0)
    if version not in ("legacy", 0):
        raise ValueError(f"unsupported message version {version}")
    signers = message[start]
    _, keys = _short(message, start + 3)
    return version, signatures, [message[keys + 32 * i:keys + 32 * i + 32] for i in range(signers)], message


def transaction_facts(target, result):
    if result is None:
        return {"found": False}
    raw = base64.b64decode(result["transaction"][0])
    version, signatures, signers, message = read_transaction(raw)
    if b58encode(signatures[0]) != target["id"]:
        raise ValueError("the RPC returned a different transaction")
    if len(signatures) != len(signers) or not all(map(ed25519_verify, signers, [message] * len(signers), signatures)):
        raise ValueError("a transaction signature does not verify")
    meta = result["meta"]
    return {"found": True, "succeeded": meta["err"] is None, "slot": result["slot"], "block_time": result["blockTime"],
            "version": version, "wire_bytes": len(raw), "compute_units": meta.get("computeUnitsConsumed"),
            "fee_lamports": meta["fee"], "signers": [b58encode(k) for k in signers], "signatures_verified": True}


def account_facts(target, result):
    value = result["value"]
    if value is None:
        return {"found": False}
    data = base64.b64decode(value["data"][0])
    facts = {"found": True, "slot": result["context"]["slot"], "owner": value["owner"], "executable": value["executable"],
             "data_bytes": len(data), "data_sha256": hashlib.sha256(data).hexdigest()}
    if value["owner"] == LOADER and value["executable"] and data[:4] == b"\2\0\0\0":
        facts["program_data"] = b58encode(data[4:36])
    elif value["owner"] == LOADER and data[:4] == b"\3\0\0\0":
        # The deployed ELF follows a 45-byte header. Space after it is zero padding.
        facts.update(deployed_slot=int.from_bytes(data[4:12], "little"),
                     upgrade_authority=b58encode(data[13:45]) if data[12] else None,
                     elf_bytes=len(data) - 45, elf_sha256=hashlib.sha256(data[45:]).hexdigest())
    return facts


def request(target):
    if target["kind"] == "transaction":
        return "getTransaction", [target["id"], {"encoding": "base64", "commitment": "finalized",
                                                 "maxSupportedTransactionVersion": 1}]
    if target["kind"] == "account":
        return "getAccountInfo", [target["id"], {"encoding": "base64", "commitment": "finalized"}]
    if target["kind"] == "genesis":
        return "getGenesisHash", []
    raise ValueError(f"unknown kind {target['kind']}")


def facts(target, raw):
    reply = json.loads(raw)
    if "error" in reply:
        raise ValueError(f"{target['name']}: RPC error {reply['error']}")
    if target["kind"] == "genesis":
        if reply["result"] != GENESIS:
            raise ValueError("this is not Solana devnet")
        return {"genesis_hash": reply["result"]}
    return (transaction_facts if target["kind"] == "transaction" else account_facts)(target, reply["result"])


def call(target):
    method, params = request(target)
    if method not in READ_METHODS:
        raise ValueError(f"{method} is not a read-only method")
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    for attempt in range(6):
        try:
            with urllib.request.urlopen(urllib.request.Request(
                    RPC, body, {"Content-Type": "application/json"}), timeout=60) as reply:
                return reply.read()
        except OSError:
            if attempt == 5:
                raise
            time.sleep(2 ** attempt)


def index(targets, raws, captured_at):
    rows = [{"name": t["name"], "kind": t["kind"], **({"id": t["id"]} if "id" in t else {}),
             "method": request(t)[0], "raw": f"raw/{t['name']}.json.gz", "raw_sha256": hashlib.sha256(raw).hexdigest(),
             "facts": facts(t, raw)} for t, raw in zip(targets, raws)]
    by_id = {r.get("id"): r for r in rows}
    for row in rows:  # a program account must point at the program data that was kept beside it
        data = row["facts"].get("program_data")
        if data and data not in by_id:
            raise ValueError(f"{row['name']}: add its program data account {data} to targets.json")
    return {"schema": "pqai/devnet-receipts/v1", "network": "devnet", "rpc": RPC, "captured_at": captured_at,
            "authorization": False, "scope": "Bytes returned by one public RPC. Transaction signatures are verified; "
            "inclusion in the chain is not proved.", "receipts": rows}


def main(argv):
    targets = json.loads((HOME / "targets.json").read_text())
    if [t["kind"] for t in targets].count("genesis") != 1 or len({t["name"] for t in targets}) != len(targets):
        raise SystemExit("targets.json needs one genesis entry and unique names")
    path = HOME / "index.json"
    if "--capture" in argv:
        raws = []
        for t in targets:
            raws.append(call(t))
            time.sleep(0.5)
        out = index(targets, raws, time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()))
        (HOME / "raw").mkdir(parents=True, exist_ok=True)
        for old in (HOME / "raw").glob("*.json.gz"):
            old.unlink()
        for t, raw in zip(targets, raws):
            (HOME / f"raw/{t['name']}.json.gz").write_bytes(gzip.compress(raw, 9, mtime=0))
        path.write_text(json.dumps(out, indent=2) + "\n")
    saved = json.loads(path.read_text())
    raws = [gzip.decompress((HOME / f"raw/{t['name']}.json.gz").read_bytes()) for t in targets]
    if index(targets, raws, saved["captured_at"]) != saved:
        raise SystemExit("index.json does not match the raw receipts")
    if {p.name for p in (HOME / "raw").iterdir()} != {f"{t['name']}.json.gz" for t in targets}:
        raise SystemExit("raw/ holds a file that targets.json does not list")
    for row in saved["receipts"]:
        f = row["facts"]
        state = "not returned by the RPC" if f.get("found") is False else "failed on chain" if f.get("succeeded") is False else "ok"
        print(f"{row['name']}: {state}")
    print(f"{len(raws)} receipts re-checked offline")


if __name__ == "__main__":
    main(sys.argv[1:])
