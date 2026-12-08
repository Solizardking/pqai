"""FN-DSA-512 (Falcon-512) signature VERIFIER, written from the fn-dsa 0.4.0 source.

EXPERIMENTAL and UNAUDITED. Pure Python, variable-time, for research and for
cross-checking test vectors only. Verification only: there is no signing or key
generation. No production, on-chain or security claim is made.

Profile implemented ("fn-dsa-0.4.0"; the same one `signatures/` uses: pure mode,
empty context). It is the fn-dsa 0.4.0 encoding, which is a DRAFT FN-DSA profile
and NOT guaranteed to equal the original Falcon submission or the final FIPS 206:
  * public key: 0x09 header, then 512 x 14-bit values packed LSB-first (897 B).
                fn-dsa 0.4.0 multiplies these values POINTWISE in the NTT domain
                (confirmed against the Rust intermediate s1 for the vector), so
                this encoding may differ from other Falcon implementations
  * signature : 0x39 header, 40-byte nonce, compressed s2 (sign bit, 7 low bits,
                unary high part; LSB-first), zero padded to 666 B; |s2_i| <= 2047
  * mu = SHAKE256(SHAKE256(pk,64) || 0x00 || len(ctx) || ctx || msg, 64)
  * c  = hash_to_point(SHAKE256(nonce || mu)): 16-bit LITTLE-endian words,
         accepted when < 61445, reduced mod q=12289
  * accept iff ||(c - s2*h mod q, s2)||^2 <= 34034726 (n=512)
Source reviewed: fn-dsa-comm 0.4.0 (lib.rs, codec.rs, mq.rs), fn-dsa-vrfy 0.4.0.
Cross-checked: accepts the fn-dsa-512 entry of vectors/pq-signatures-v1.json.
"""
from __future__ import annotations

import hashlib

N = 512
Q = 12289
LOGN = 9
PK_LEN = 897
SIG_LEN = 666
NONCE_LEN = 40
B_INF = 2047
BOUND = 34034726


class InvalidEncoding(ValueError):
    pass


def decode_pk(pk: bytes):
    if len(pk) != PK_LEN or pk[0] != LOGN:
        raise InvalidEncoding("bad public key header or length")
    big = int.from_bytes(pk[1:], "little")
    out = []
    for i in range(N):
        v = (big >> (14 * i)) & 0x3FFF
        if v >= Q:
            raise InvalidEncoding("public key coefficient out of range")
        out.append(v)
    return out


def decode_sig(sig: bytes):
    """Returns (nonce, s2). Rejects non-canonical encodings."""
    if len(sig) != SIG_LEN or sig[0] != 0x30 + LOGN:
        raise InvalidEncoding("bad signature header or length")
    nonce = sig[1:1 + NONCE_LEN]
    body = sig[1 + NONCE_LEN:]
    total = len(body) * 8
    pos = 0

    def bit():
        nonlocal pos
        if pos >= total:
            raise InvalidEncoding("signature truncated")
        b = (body[pos >> 3] >> (pos & 7)) & 1
        pos += 1
        return b

    s2 = []
    for _ in range(N):
        sign = bit()
        low = 0
        for k in range(7):
            low |= bit() << k
        high = 0
        while bit() == 0:
            high += 1
            if high > (B_INF >> 7):
                raise InvalidEncoding("coefficient too large")
        v = (high << 7) | low
        if v > B_INF:
            raise InvalidEncoding("coefficient too large")
        if sign and v == 0:
            raise InvalidEncoding("negative zero")
        s2.append(-v if sign else v)
    while pos < total:
        if bit():
            raise InvalidEncoding("nonzero padding")
    return nonce, s2


def message_representative(pk: bytes, msg: bytes, ctx: bytes = b"") -> bytes:
    if len(ctx) > 255:
        raise ValueError("context too long")
    hv = hashlib.shake_256(pk).digest(64)
    return hashlib.shake_256(hv + b"\x00" + bytes([len(ctx)]) + ctx + msg).digest(64)


def hash_to_point(nonce: bytes, mu: bytes):
    sh = hashlib.shake_256(nonce + mu)
    stream = sh.digest(2 * N * 4)
    out, i = [], 0
    while len(out) < N:
        if i + 2 > len(stream):
            stream = sh.digest(len(stream) * 2)
        w = stream[i] | (stream[i + 1] << 8)
        i += 2
        if w < 61445:
            out.append(w % Q)
    return out


# NTT, ported from fn-dsa-comm 0.4.0 mq.rs (values mod q; zero is kept as 0).
# fn-dsa multiplies by Montgomery factors 2^32; reduction divides by 2^32.
_G = 7  # GM[i] = 7^rev10(i) * 2^32 mod q, per the comment in mq.rs
_R32 = pow(2, 32, Q)
_R32_INV = pow(_R32, -1, Q)
_R2 = 5664  # 2^32 mod q, as in mq.rs


def _brev10(i: int) -> int:
    return int(format(i, "010b")[::-1], 2)


_GM = [pow(_G, _brev10(i), Q) * _R32 % Q for i in range(1024)]
_IGM = [pow(pow(_G, -1, Q), _brev10(i), Q) * pow(2, 31, Q) % Q for i in range(1024)]


def _mmul(x, y):
    return x * y * _R32_INV % Q


def _ntt(a):
    a = a[:]
    t = N
    m = 1
    while m < N:
        ht = t >> 1
        j0 = 0
        for i in range(m):
            s = _GM[i + m]
            for j in range(ht):
                j1 = j0 + j
                j2 = j1 + ht
                x1 = a[j1]
                x2 = _mmul(a[j2], s)
                a[j1] = (x1 + x2) % Q
                a[j2] = (x1 - x2) % Q
            j0 += t
        t = ht
        m <<= 1
    return a


def _intt(a):
    a = a[:]
    t = 1
    hm = N >> 1
    while hm >= 1:
        dt = t << 1
        j0 = 0
        for i in range(hm):
            s = _IGM[i + hm]
            for j in range(t):
                j1 = j0 + j
                j2 = j1 + t
                x1, x2 = a[j1], a[j2]
                a[j1] = (x1 + x2) * pow(2, -1, Q) % Q
                a[j2] = _mmul((x1 - x2) % Q, s)
            j0 += dt
        t = dt
        hm >>= 1
    return a


def _mul_ntt(a, b):
    return [_mmul(_mmul(x, y), _R2) for x, y in zip(a, b)]


def verify(pk: bytes, msg: bytes, sig: bytes, ctx: bytes = b"") -> bool:
    """True iff sig is valid for msg. Malformed input returns False."""
    try:
        h = decode_pk(pk)
        nonce, s2 = decode_sig(sig)
    except InvalidEncoding:
        return False
    c = hash_to_point(nonce, message_representative(pk, msg, ctx))
    # h (the decoded key values) is already in NTT form in this encoding.
    t2 = _intt(_mul_ntt(_ntt([x % Q for x in s2]), h))
    s1 = [(ci - t) % Q for ci, t in zip(c, t2)]
    s1 = [x - Q if x > Q // 2 else x for x in s1]
    return sum(x * x for x in s1) + sum(x * x for x in s2) <= BOUND
