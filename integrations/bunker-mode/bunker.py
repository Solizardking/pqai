"""bunker-mode: vault policy, attester quorum, timelocked recovery and receipts.

A PQai research MODEL, not a wallet and not on-chain code. It encodes rules so
they can be tested. Nothing here signs or verifies a signature itself: callers
inject verification callbacks. In particular the attester quorum is a count of
classical (e.g. Ed25519) attestations checked by a caller-supplied function; it
does NOT verify post-quantum signatures. An on-chain program that trusts such a
quorum inherits the attesters' trust. Unaudited.
"""
from __future__ import annotations

import hashlib
import json
from dataclasses import dataclass, field
from typing import Callable, Dict, List, Optional, Sequence

PQ_ONLY = "pq_only"
HYBRID_BOTH = "hybrid_both"            # classical AND post-quantum required
TRANSITION_EITHER = "transition_either"  # classical OR post-quantum suffices
MODES = (PQ_ONLY, HYBRID_BOTH, TRANSITION_EITHER)


def authorize(mode: str, classical_ok: bool, pq_ok: bool) -> bool:
    """Whether an action is authorized given which signature checks passed."""
    if mode == PQ_ONLY:
        return pq_ok
    if mode == HYBRID_BOTH:
        return classical_ok and pq_ok
    if mode == TRANSITION_EITHER:
        return classical_ok or pq_ok
    raise ValueError("unknown mode %r" % (mode,))


def quorum_met(message: bytes, attestations: Dict[str, bytes],
               attesters: Sequence[str], threshold: int,
               verify: Callable[[str, bytes, bytes], bool]) -> bool:
    """True iff at least `threshold` DISTINCT listed attesters verify.

    attestations: attester id -> signature. Unlisted ids and duplicates never
    count. `verify(attester, message, signature)` is caller-supplied.
    """
    if threshold < 1 or threshold > len(set(attesters)):
        raise ValueError("threshold must be between 1 and the number of attesters")
    allowed = set(attesters)
    good = 0
    for who, sig in attestations.items():
        if who in allowed and verify(who, message, sig):
            good += 1
    return good >= threshold


@dataclass
class Recovery:
    """Timelocked recovery: request, wait `delay` slots, then execute. The
    current owner can cancel at any time before execution."""
    delay: int
    pending: Optional[dict] = None

    def request(self, slot: int, new_commitment: bytes) -> None:
        if self.pending is not None:
            raise RuntimeError("recovery already pending")
        self.pending = {"slot": slot, "commitment": new_commitment}

    def cancel(self) -> None:
        if self.pending is None:
            raise RuntimeError("no recovery pending")
        self.pending = None

    def execute(self, slot: int) -> bytes:
        if self.pending is None:
            raise RuntimeError("no recovery pending")
        if slot < self.pending["slot"] + self.delay:
            raise RuntimeError("recovery delay has not elapsed")
        c = self.pending["commitment"]
        self.pending = None
        return c


def _h(prev: str, action: str, payload: dict) -> str:
    body = json.dumps(payload, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(("%s|%s|%s" % (prev, action, body)).encode()).hexdigest()


@dataclass
class ReceiptLog:
    """Append-only hash chain of actions. Tamper-evident, not tamper-proof: it
    detects edits to earlier entries only if the head hash is stored elsewhere."""
    entries: List[dict] = field(default_factory=list)

    def head(self) -> str:
        return self.entries[-1]["hash"] if self.entries else "0" * 64

    def append(self, action: str, payload: dict) -> str:
        h = _h(self.head(), action, payload)
        self.entries.append({"action": action, "payload": payload, "hash": h})
        return h

    def verify(self, expected_head: Optional[str] = None) -> bool:
        prev = "0" * 64
        for e in self.entries:
            if _h(prev, e["action"], e["payload"]) != e["hash"]:
                return False
            prev = e["hash"]
        return expected_head is None or prev == expected_head
