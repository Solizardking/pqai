"""Falcon-512 as submitted to round 3 of NIST's process: signature VERIFIER only.

EXPERIMENTAL and UNAUDITED. Pure Python, variable-time, for telling this format apart
from the FN-DSA draft format in `integrations/molt`. The two look alike (same key and
header sizes) and are not interchangeable:

                    round 3 (this file)              fn-dsa 0.4.0 draft (molt)
  bits              most significant first           least significant first
  public key        plain coefficients               values in the NTT domain
  hashed message    SHAKE256(nonce || message)       SHAKE256(nonce || mu), mu binds key and context
  hash words        big-endian                       little-endian
  signature         ends after the last coefficient  zero-padded to 666 bytes

Checked against the official round-3 known answers in `vectors/falcon/`.
"""
from __future__ import annotations

import hashlib

N, Q, LOGN, NONCE = 512, 12289, 9, 40
PK_LEN, SIG_MAX = 897, 752
BOUND = 34034726


class InvalidEncoding(ValueError):
    pass


def _bits(raw):
    return "".join(format(b, "08b") for b in raw)


def decode_key(pk):
    if len(pk) != PK_LEN or pk[0] != LOGN:
        raise InvalidEncoding("bad public key header or length")
    bits = _bits(pk[1:])
    h = [int(bits[14 * i:14 * i + 14], 2) for i in range(N)]
    if max(h) >= Q:
        raise InvalidEncoding("public key coefficient out of range")
    return h


def decode_signature(sig):
    if not 1 + NONCE < len(sig) <= SIG_MAX or sig[0] != 0x30 + LOGN:
        raise InvalidEncoding("bad signature header or length")
    bits, at, s2 = _bits(sig[1 + NONCE:]), 0, []
    for _ in range(N):
        one = bits.find("1", at + 8)
        if one < 0:
            raise InvalidEncoding("signature truncated")
        value = (one - at - 8) << 7 | int(bits[at + 1:at + 8], 2)
        if value > 2047 or (value == 0 and bits[at] == "1"):
            raise InvalidEncoding("coefficient not canonical")
        s2.append(-value if bits[at] == "1" else value)
        at = one + 1
    if len(bits) - at >= 8 or "1" in bits[at:]:
        raise InvalidEncoding("trailing data")
    return sig[1:1 + NONCE], s2


def hash_to_point(nonce, message):
    shake, size = hashlib.shake_256(nonce + message), 4 * N
    while True:
        stream = shake.digest(size)
        words = [int.from_bytes(stream[i:i + 2], "big") for i in range(0, size, 2)]
        out = [w % Q for w in words if w < 5 * Q]
        if len(out) >= N:
            return out[:N]
        size *= 2


def verify(pk: bytes, message: bytes, sig: bytes) -> bool:
    """True iff ``sig`` is valid for ``message``. Malformed input returns False."""
    try:
        h, (nonce, s2) = decode_key(pk), decode_signature(sig)
    except InvalidEncoding:
        return False
    product = [0] * (2 * N)
    for i, a in enumerate(s2):
        if a:
            for j, b in enumerate(h):
                product[i + j] += a * b
    c = hash_to_point(nonce, message)
    s1 = [(c[i] - product[i] + product[i + N]) % Q for i in range(N)]  # x^512 = -1
    s1 = [x - Q if x > Q // 2 else x for x in s1]
    return sum(x * x for x in s1) + sum(x * x for x in s2) <= BOUND
