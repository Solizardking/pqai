"""The only door from Crust or PQai to Bunker Mode and Clawd Wallet.

It can do two things: read devnet (or a local test chain), and carry a question to a
person. It cannot sign, send, fund or deploy, holds no secret key and opens no
connection itself. EXPERIMENTAL and UNAUDITED.

A request for approval is a readable sentence in Solana's off-chain message format
(`solana sign-offchain-message`). It starts with byte 0xff, which no transaction can, so
the signature approves that sentence and can never be replayed as a transaction. An
approval is a record that a named TEST key agreed to one request, once, before a given
slot. It is not permission: ``authorization`` is always false, and nothing here acts on it.
"""
from __future__ import annotations

import hashlib
import re
import secrets
from typing import Callable

DEVNET = "EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG"
PUBLIC_CLUSTERS = {"5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d": "mainnet",
                   "4uhcVJyU9pJkvQyS88uRDiswHScCkY3zQawwpjk2NsNY": "testnet"}
READS = frozenset({"getAccountInfo", "getBalance", "getBlockHeight", "getGenesisHash", "getMultipleAccounts",
                   "getSignatureStatuses", "getSignaturesForAddress", "getSlot", "getTransaction"})
TARGETS = ("bunker-mode", "clawd-wallet")
MAX_LIFE = 1500  # slots, about ten minutes


class Refused(Exception):
    pass


def offchain_message(text: str) -> bytes:
    """The bytes `solana sign-offchain-message TEXT` signs (version 0, printable ASCII)."""
    raw = text.encode("ascii")
    if not raw or len(raw) > 1212 or not all(32 <= b < 127 for b in raw):
        raise Refused("the request must be one short line of plain text")
    return b"\xffsolana offchain\x00\x00" + len(raw).to_bytes(2, "little") + raw


class Boundary:
    """``call(method, params)`` reads an RPC. ``verify(key, message, signature)`` checks Ed25519.

    ``test_keys`` are base58 public keys that a person listed for this purpose. With none
    listed, every request is refused.
    """

    def __init__(self, call: Callable, verify: Callable, test_keys=(), local_genesis: str | None = None):
        if local_genesis == DEVNET or local_genesis in PUBLIC_CLUSTERS:
            raise Refused("that is a public cluster, not a local test chain")
        self._call, self._verify, self._keys = call, verify, frozenset(test_keys)
        self._genesis, self._open = local_genesis or DEVNET, {}

    def read(self, method: str, params: list):
        """Read-only RPC. The cluster is checked again before every read."""
        if method not in READS:
            raise Refused(f"{method} is not a read")
        found = self._call("getGenesisHash", [])
        if found != self._genesis:
            raise Refused(f"this is {PUBLIC_CLUSTERS.get(found, 'another cluster')}, not the expected test chain")
        return found if method == "getGenesisHash" else self._call(method, params)

    def ask(self, target: str, action: str, payload: bytes, key: str, life: int = 300) -> dict:
        """Prepare one request for a person to read and sign with their own wallet."""
        if target not in TARGETS:
            raise Refused("unknown target")
        if key not in self._keys:
            raise Refused("that key is not a listed test key")
        if not re.fullmatch(r"[A-Za-z0-9 ,.-]{1,120}", action):
            raise Refused("describe the action in one short plain sentence")
        if type(life) is not int or not 0 < life <= MAX_LIFE:
            raise Refused(f"a request lives 1 to {MAX_LIFE} slots")
        expires, nonce = self.read("getSlot", []) + life, secrets.token_hex(16)
        text = (f"PQai test approval, moves no funds | target: {target} | action: {action} | "
                f"payload sha256: {hashlib.sha256(payload).hexdigest()} | key: {key} | "
                f"genesis: {self._genesis} | expires at slot: {expires} | id: {nonce}")
        offchain_message(text)
        self._open[nonce] = (text, key, expires)
        return {"id": nonce, "status": "waiting_for_human", "text": text, "key": key, "expires_slot": expires,
                "authorization": False}

    def answer(self, request_id: str, signature: bytes) -> dict:
        """Record the person's signature. Each request is answered once, right or wrong."""
        try:
            text, key, expires = self._open.pop(request_id)
        except KeyError:
            raise Refused("no such open request; it may already be answered") from None
        if self.read("getSlot", []) > expires:
            raise Refused("the request expired")
        if len(signature) != 64 or not self._verify(key, offchain_message(text), signature):
            raise Refused("the signature does not match this request and key")
        return {"id": request_id, "status": "approved_by_test_key", "text": text, "key": key,
                "signature": signature.hex(), "authorization": False}
