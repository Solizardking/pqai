#!/usr/bin/env python3
"""Recompute the SHRINCS sizes published in the BIP 363 draft, and compare them
with Solana transaction limits.

Research only. This is byte arithmetic: it implements no signature scheme, holds
no keys, and measures no compute. A size that fits says nothing about whether a
runtime could verify the signature. The parameters come from one pinned draft
(v0.2.0) and must be re-read whenever that draft changes.
"""
from __future__ import annotations

SPEC_URL = ("https://raw.githubusercontent.com/SHRINCS/bips/"
            "19e39029f73ff8a1b096ec67798d8d9675955406/bip-0363.md")
SPEC_SHA256 = "23cbc91d65e6e42c0313cf5f304dd85a869c4a985e6213a3f74c7eb6984e5e1b"

N = 16                    # hash output bytes
INDICATOR = 1             # leading byte of every SHRINCS signature
WOTS_C_CHAIN_COUNT = 32   # stateful path
FXMSS_HEIGHT = 255
FXMSS_INDEX_BITS = 32
LAYERS, XMSS_HEIGHT = 5, 9           # stateless path (non-standard SLH-DSA set)
FORS_HEIGHT, FORS_COUNT = 13, 10
WOTS_TW_CHAIN_COUNT = 35

PUBLIC_KEY = 3 * N        # sl_root, sf_root, pk_seed

LEGACY_LIMIT = 1232       # legacy and v0 packet
V1_LIMIT = 4096           # transaction v1, see docs/POST-QUANTUM-PLAN.md


def stateful_size(depth: int, index_bytes: int) -> int:
    """Bytes of a stateful signature from a leaf at `depth`."""
    if not 1 <= depth <= FXMSS_HEIGHT:
        raise ValueError(f"depth must be in 1..{FXMSS_HEIGHT}")
    if not 1 <= index_bytes <= FXMSS_INDEX_BITS // 8:
        raise ValueError(f"index_bytes must be in 1..{FXMSS_INDEX_BITS // 8}")
    return INDICATOR + N + index_bytes + 2 + WOTS_C_CHAIN_COUNT * N + N * depth


def stateless_size() -> int:
    """Bytes of a stateless signature. Every one has the same size."""
    fors = N * FORS_COUNT * (FORS_HEIGHT + 1)
    hypertree = LAYERS * (WOTS_TW_CHAIN_COUNT * N + N * XMSS_HEIGHT)
    return INDICATOR + N + fors + hypertree


def deepest_leaf(limit: int, other_bytes: int = PUBLIC_KEY, index_bytes: int = 4) -> int:
    """Deepest stateful leaf whose signature plus `other_bytes` is within `limit`; 0 if none.

    By default only the public key is counted, so this is an upper bound: a real
    transaction also carries accounts, a blockhash and at least one Ed25519 signature.
    """
    room = limit - other_bytes - stateful_size(1, index_bytes) + N
    return max(0, min(FXMSS_HEIGHT, room // N))


def main() -> None:
    rows = (("stateful, smallest", stateful_size(1, 1)),
            ("stateful, largest", stateful_size(FXMSS_HEIGHT, 4)),
            ("stateless", stateless_size()))
    print(f"SHRINCS sizes, BIP 363 draft v0.2.0 (public key {PUBLIC_KEY} bytes)")
    print(f"{'signature':20} {'bytes':>6}  {'<= 1232':>8} {'<= 4096':>8}")
    for name, size in rows:
        fits = ["yes" if size <= limit else "no" for limit in (LEGACY_LIMIT, V1_LIMIT)]
        print(f"{name:20} {size:>6}  {fits[0]:>8} {fits[1]:>8}")
    print(f"deepest stateful leaf, signature and public key only: "
          f"{deepest_leaf(LEGACY_LIMIT)} in 1232 bytes, {deepest_leaf(V1_LIMIT)} in 4096 bytes")
    print("Byte arithmetic only: not a compute measurement and not a security claim.")


if __name__ == "__main__":
    main()
