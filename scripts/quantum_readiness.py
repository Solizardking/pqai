"""Offline preparation report (not a Solana transaction builder or verifier)."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VECTOR = ROOT / "vectors/pq-signatures-v1.json"
CHALLENGES = (
    "Harvest Now, Decrypt Later", "First Vector", "One-Time Vault",
    "Falcon Gate", "The Heavy Key", "Quantum Swap", "Airlock",
    "Crypto Agility", "SPHINCS+ the Hard Way", "Q-Day Audit",
)
EXPECTED = {
    "fn-dsa-512": (897, 666),
    "ml-dsa-44": (1312, 2420),
    "slh-dsa-sha2-128s": (32, 7856),
    "slh-dsa-shake-128s": (32, 7856),
}
V1_LIMIT = 4096


def build_report(path=VECTOR):
    raw = Path(path).read_bytes()
    doc = json.loads(raw)
    rows = {}
    for entry in doc["entries"]:
        name = entry["scheme_name"]
        if name not in EXPECTED or name in rows:
            raise ValueError("unexpected or duplicate vector")
        pk = bytes.fromhex(entry["public_key_hex"])
        sig = bytes.fromhex(entry["signature_hex"])
        sizes = (len(pk), len(sig))
        if sizes != EXPECTED[name] or sizes != (
            entry["public_key_len"], entry["signature_len"]
        ):
            raise ValueError("vector size mismatch")
        if hashlib.sha256(sig).hexdigest() != entry["signature_sha256_hex"]:
            raise ValueError("signature vector digest mismatch")
        payload = sum(sizes)
        rows[name] = {
            "public_key_bytes": sizes[0],
            "signature_bytes": sizes[1],
            "combined_payload_bytes": payload,
            "fits_v1_payload_only": payload <= V1_LIMIT,
        }
    if set(rows) != set(EXPECTED):
        raise ValueError("missing required vector")
    return {
        "schema": "pqai/quantum-readiness-preflight/v1",
        "scope": "offline vector integrity and payload size only",
        "vectors_sha256": hashlib.sha256(raw).hexdigest(),
        "v1_envelope_bytes": V1_LIMIT,
        "schemes": rows,
        "challenges": [
            {"id": n, "name": name, "judge_status": "not_submitted"}
            for n, name in enumerate(CHALLENGES, 1)
        ],
        "signature_verification_performed": False,
        "onchain_transactions": 0,
    }


if __name__ == "__main__":
    print(json.dumps(build_report(), indent=2, sort_keys=True))
