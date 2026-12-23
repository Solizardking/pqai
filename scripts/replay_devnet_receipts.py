#!/usr/bin/env python3
"""Re-fetch every devnet receipt in a quantum-readiness results file and compare.

Read-only: uses public devnet RPC getTransaction. Needs no keys, funds or wallet.

    python3 scripts/replay_devnet_receipts.py challenges/quantum-readiness/results-2026-12-22-v2.json
    python3 scripts/replay_devnet_receipts.py FILE --rpc https://api.devnet.solana.com
"""
from __future__ import annotations

import argparse
import base64
import json
import sys
import time
import urllib.request

FIELDS = ("slot", "blockTime", "err", "version", "compute_units_consumed", "wire_bytes", "fee_lamports")


def fetch(rpc, signature):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": "getTransaction", "params": [
        signature, {"encoding": "base64", "maxSupportedTransactionVersion": 1, "commitment": "confirmed"}]}).encode()
    for attempt in range(5):
        try:
            req = urllib.request.Request(rpc, body, {"Content-Type": "application/json"})
            res = json.load(urllib.request.urlopen(req, timeout=30))
            break
        except Exception:  # rate limits on public RPC
            time.sleep(5 * (attempt + 1))
    else:
        raise RuntimeError("rpc unreachable")
    x = res.get("result")
    if not x:
        return None
    meta = x["meta"]
    return {"slot": x["slot"], "blockTime": x["blockTime"], "err": meta["err"], "version": x.get("version"),
            "compute_units_consumed": meta.get("computeUnitsConsumed"),
            "wire_bytes": len(base64.b64decode(x["transaction"][0])), "fee_lamports": meta["fee"]}


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("results")
    ap.add_argument("--rpc", default="https://api.devnet.solana.com")
    a = ap.parse_args(argv)
    doc = json.load(open(a.results, encoding="utf-8"))
    bad = 0
    for row in doc["results"]:
        rec = row.get("devnet_receipt")
        if not rec:
            print(f"C{row['challenge']:02d} no receipt")
            continue
        got = fetch(a.rpc, rec["signature"])
        if got is None:
            print(f"C{row['challenge']:02d} NOT FOUND {rec['signature']}")
            bad += 1
            continue
        diff = {k: (rec[k], got[k]) for k in FIELDS if rec[k] != got[k]}
        print(f"C{row['challenge']:02d} {'ok' if not diff else 'MISMATCH ' + json.dumps(diff)}")
        bad += bool(diff)
        time.sleep(2)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
