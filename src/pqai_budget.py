#!/usr/bin/env python3
"""Wire-budget estimator for LEGACY Solana transaction serialization.

Scope: counts bytes of a legacy (non-versioned) transaction under documented
inputs. It does NOT sign, verify signatures, measure compute, or establish that
a runtime accepts the transaction. Pin the transaction format, client and
cluster before drawing a runtime conclusion.

Legacy layout:
  compact-u16 signature count | 64 B per signature | message
  message = 3 B header | compact-u16 account count | 32 B per account
            | 32 B recent blockhash | compact-u16 instruction count
            | per instruction: 1 B program index
                               | compact-u16 account-index count | 1 B each
                               | compact-u16 data length | data

Inputs attributed (not benchmarks):
  * PACKET_DATA_SIZE = 1232 bytes, the widely documented legacy packet limit.
  * Scheme key/signature sizes from vectors/pq-signatures-v1.json.
  * The 4,096-byte figure is the v1 limit recorded in docs/POST-QUANTUM-PLAN.md
    (Agave v4.3.2 reading). It is shown for context only; this tool does not
    model the v1 format.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
from typing import Iterable, Sequence

SIGNATURE_LEN = 64
PUBKEY_LEN = 32
BLOCKHASH_LEN = 32
HEADER_LEN = 3
LEGACY_LIMIT = 1232  # PACKET_DATA_SIZE
V1_LIMIT_CONTEXT = 4096  # context only, see module docstring

# name -> (public key bytes, signature bytes); from vectors/pq-signatures-v1.json
SCHEMES = {
    "fn-dsa-512 (Falcon-512)": (897, 666),
    "slh-dsa-sha2-128s": (32, 7856),
    "ml-dsa-44": (1312, 2420),
}


def compact_u16_len(n: int) -> int:
    """Bytes used by Solana's compact-u16 (shortvec) encoding of n."""
    if not 0 <= n <= 0xFFFF:
        raise ValueError("compact-u16 value out of range: %r" % (n,))
    if n < 0x80:
        return 1
    if n < 0x4000:
        return 2
    return 3


@dataclass(frozen=True)
class Instruction:
    account_indices: int  # number of account indices referenced
    data_len: int


def legacy_tx_size(num_signatures: int, num_accounts: int,
                   instructions: Iterable[Instruction]) -> int:
    """Serialized size in bytes of a legacy transaction."""
    ixs = list(instructions)
    if num_signatures < 0 or num_accounts < 0:
        raise ValueError("counts must be non-negative")
    if num_signatures > num_accounts:
        raise ValueError("more signatures than accounts")
    size = compact_u16_len(num_signatures) + SIGNATURE_LEN * num_signatures
    size += HEADER_LEN
    size += compact_u16_len(num_accounts) + PUBKEY_LEN * num_accounts
    size += BLOCKHASH_LEN
    size += compact_u16_len(len(ixs))
    for ix in ixs:
        if ix.account_indices < 0 or ix.data_len < 0:
            raise ValueError("instruction lengths must be non-negative")
        size += 1
        size += compact_u16_len(ix.account_indices) + ix.account_indices
        size += compact_u16_len(ix.data_len) + ix.data_len
    return size


def max_payload(num_signatures: int, num_accounts: int,
                other_instructions: Sequence[Instruction] = (),
                payload_account_indices: int = 1,
                limit: int = LEGACY_LIMIT) -> int:
    """Largest data length of one extra instruction that still fits `limit`.

    Returns -1 if even an empty payload instruction does not fit.
    """
    base = list(other_instructions)
    if legacy_tx_size(num_signatures, num_accounts,
                      base + [Instruction(payload_account_indices, 0)]) > limit:
        return -1
    lo, hi = 0, limit
    while lo < hi:
        mid = (lo + hi + 1) // 2
        s = legacy_tx_size(num_signatures, num_accounts,
                           base + [Instruction(payload_account_indices, mid)])
        if s <= limit:
            lo = mid
        else:
            hi = mid - 1
    return lo


def scheme_report(num_signatures: int = 1, num_accounts: int = 2,
                  limit: int = LEGACY_LIMIT):
    """For each scheme: size of a tx carrying pk+sig as one instruction's data."""
    rows = []
    for name, (pk, sig) in SCHEMES.items():
        payload = pk + sig
        size = legacy_tx_size(num_signatures, num_accounts,
                              [Instruction(1, payload)])
        rows.append((name, pk, sig, payload, size, size <= limit))
    return rows


def main(argv=None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--signatures", type=int, default=1,
                   help="classical signatures on the transaction (default 1)")
    p.add_argument("--accounts", type=int, default=2,
                   help="total account keys (default 2: payer + program)")
    p.add_argument("--limit", type=int, default=LEGACY_LIMIT,
                   help="byte limit to compare against (default %d)" % LEGACY_LIMIT)
    a = p.parse_args(argv)

    print("Legacy transaction wire budget (estimate; no signing or verification)")
    print("signatures=%d accounts=%d limit=%d bytes (v1 limit %d shown for context only)\n"
          % (a.signatures, a.accounts, a.limit, V1_LIMIT_CONTEXT))
    print("%-26s %6s %6s %8s %8s  %s" % ("scheme", "pk B", "sig B", "payload", "tx B", "fits"))
    for name, pk, sig, payload, size, ok in scheme_report(a.signatures, a.accounts, a.limit):
        print("%-26s %6d %6d %8d %8d  %s" % (name, pk, sig, payload, size, "yes" if ok else "NO"))
    room = max_payload(a.signatures, a.accounts, limit=a.limit)
    print("\nlargest single-instruction data that fits: %s bytes" % (room if room >= 0 else "none"))
    print("Fitting is a size check only: it says nothing about verifier cost,")
    print("runtime acceptance or cryptographic security.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
