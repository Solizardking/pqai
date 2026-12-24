"""Independent recheck of the SHRINCS figures quoted in the PqAI notes.

Usage: python3 shrincs_review.py <path to bip-0363/impl/shrincs.py> [--json out.json]

Two routes, compared with each other and with the published figures:
  calculated  closed formulas written here from the parameter tables in BIP 363
  measured    real signatures from the BIP's own reference code, counting its SHA-256 calls

It does not import or read src/shrincs_sizes.py. Fixed demo seeds, no network, no real keys.
"""
import hashlib
import importlib.util
import json
import sys

# Parameters copied from the tables in BIP 363 (stateful, then stateless).
N, CHAINS_C, W_MAX, SUM_C, HEIGHT, INDEX_BITS = 16, 32, 15, 240, 255, 32
D, H_PRIME, A, K, LEN1, LEN2 = 5, 9, 13, 10, 32, 3


def index_width(depth):
    return -(-min(depth, INDEX_BITS) // 8)


def stateful_size(depth):
    # indicator, randomizer, leaf index, grinding counter, chains, one node per level
    return 1 + 16 + index_width(depth) + 2 + CHAINS_C * N + depth * N


def stateless_size(d, hp, a, k):
    return N + k * (a + 1) * N + d * (LEN1 + LEN2 + hp) * N


def blocks(length):
    """SHA-256 compressions for a message of `length` bytes."""
    return (length + 9 + 63) // 64


def verify_cost(depth, cached):
    """Compressions for one stateful verification, 32-byte message, empty context."""
    seed = 0 if cached else 1             # the padded pk_seed block in front of every tweaked hash
    msg = blocks(16 + 16 + 16 + 9 + 2 + 16 + 32) + blocks(16 + 16 + 32 + 9)
    steps = CHAINS_C * W_MAX - SUM_C      # constant-sum chains: the same for every signature
    leaf = blocks(22 + CHAINS_C * N) + seed
    return msg + (1 + seed) * (1 + steps + depth) + leaf


def stateless_verify_cost(cached):
    seed = 0 if cached else 1
    msg = blocks(16 + 16 + 16 + 2 + 16 + 32) + blocks(16 + 16 + 32 + 4)
    fors = (1 + seed) * K * (A + 1) + blocks(22 + K * N) + seed

    def steps(checksum):                  # chain steps left for the verifier in one WOTS-TW key
        digits = [checksum >> 8 & 15, checksum >> 4 & 15, checksum & 15]
        return checksum + LEN2 * W_MAX - sum(digits)

    layer = blocks(22 + (LEN1 + LEN2) * N) + seed + (1 + seed) * H_PRIME
    every = [steps(c) for c in range(LEN1 * W_MAX + 1)]
    return tuple(msg + fors + D * (layer + (1 + seed) * s) for s in (min(every), max(every)))


class Counter:
    """Counts SHA-256 calls and compressions made by the reference code."""

    def __init__(self):
        self.full = self.seeded = 0

    def wrap(self, original):
        def sha256(message):
            message = bytes(message)
            # pad as SHA-256 does and count the blocks; does not use blocks()
            padded = message + b"\x80" + bytes(-(len(message) + 9) % 64) + (8 * len(message)).to_bytes(8, "big")
            assert len(padded) % 64 == 0
            self.full += len(padded) // 64
            # tweaked hashes start with pk_seed and 48 zero bytes, one full block
            self.seeded += len(message) > 64 and message[16:64] == bytes(48)
            return original(message)
        return sha256


def load(path):
    spec = importlib.util.spec_from_file_location("shrincs_reference", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def main():
    path = sys.argv[1]
    # LF line endings, so a Windows checkout gives the same hash as the git blob
    digest = hashlib.sha256(open(path, "rb").read().replace(b"\r\n", b"\n")).hexdigest()
    ref = load(path)
    counter = Counter()
    ref.sha256 = counter.wrap(ref.sha256)
    failures = []

    def check(name, got, want):
        ok = got == want
        print(f"{'ok  ' if ok else 'FAIL'} {name}: {got}" + ("" if ok else f", expected {want}"))
        if not ok:
            failures.append(name)
        return got

    out = {"reference_sha256": digest}
    print("reference code sha256", digest)

    print("\n-- calculated")
    check("stateful minimum", stateful_size(1), 548)
    check("stateful maximum", stateful_size(255), 4615)
    check("stateless", 1 + stateless_size(D, H_PRIME, A, K), 5777)
    check("same formula with the FIPS 205 128s parameters (d=7, h'=9, a=12, k=14)", stateless_size(7, 9, 12, 14), 7856)
    check("stateful verify, cached seed block", (verify_cost(1, True), verify_cost(255, True)), (255, 509))
    check("stateless verify, cached seed block", stateless_verify_cost(True), (467, 2792))
    out["verify_without_cached_block"] = {"stateful": [verify_cost(1, False), verify_cost(255, False)],
                                          "stateless": list(stateless_verify_cost(False))}
    print("     without the cached block:", out["verify_without_cached_block"])
    for limit in (1232, 4096):
        for extra, label in ((0, "signature alone"), (48, "with public key")):
            deepest = max(d for d in range(1, 256) if stateful_size(d) + extra <= limit)
            out[f"deepest_leaf_{limit}_{extra}"] = deepest
            print(f"     deepest leaf within {limit} bytes, {label}: {deepest} ({stateful_size(deepest) + extra} bytes)")

    print("\n-- measured with the reference code")
    message = bytes(range(32))
    uxmss = bytes([ref.FXMSS_SHAPE_UNBALANCED, 255])
    secret, public = keygen(ref, uxmss)
    check("public key bytes", len(public), 48)
    rows = []
    for depth in (1, 2, 8, 9, 16, 17, 24, 25, 32, 33, 254, 255):
        signature = ref.shrincs_sign(message, b"", secret, depth - 1, None)
        counter.full = counter.seeded = 0
        valid = ref.shrincs_verify(message, signature, b"", public)
        measured = (len(signature), valid, counter.full - counter.seeded, counter.full)
        check(f"unbalanced tree, leaf depth {depth}: bytes, valid, compressions cached / not cached", measured,
              (stateful_size(depth), True, verify_cost(depth, True), verify_cost(depth, False)))
        rows.append([depth, *measured])
    out["stateful_measured"] = rows

    signature = ref.shrincs_sign(message, b"", secret, None, None)
    counter.full = counter.seeded = 0
    valid = ref.shrincs_verify(message, signature, b"", public)
    cached = counter.full - counter.seeded
    low, high = stateless_verify_cost(True)
    check("stateless: bytes, valid, compressions inside the calculated range", (len(signature), valid, low <= cached <= high), (5777, True, True))
    # The cost beyond the fixed part is the number of chain steps, always a multiple of 15.
    # That number then fixes how many hashes start with the pk_seed block.
    fixed = blocks(16 + 16 + 16 + 2 + 16 + 32) + blocks(16 + 16 + 32 + 4) + K * (A + 1) + blocks(22 + K * N)
    fixed += D * (blocks(22 + (LEN1 + LEN2) * N) + H_PRIME)
    steps = cached - fixed
    check("stateless: chain steps are a multiple of 15", steps % 15, 0)
    check("stateless: hashes that start with the pk_seed block", counter.seeded, K * (A + 1) + 1 + D * (1 + H_PRIME) + steps)
    out["stateless_measured"] = [len(signature), cached, counter.full]
    print(f"     this signature: {cached} compressions cached, {counter.full} not cached")

    print("\n-- what a verifier sees in the leaf index field")
    small = bytes([ref.FXMSS_SHAPE_UNBALANCED, 4])
    balanced = bytes([ref.FXMSS_SHAPE_BALANCED, 4])
    seen = {}
    for label, structure, count in (("unbalanced, depth 4", small, 5), ("balanced, depth 4", balanced, 16)):
        secret, public = keygen(ref, structure)
        fields = []
        for state in range(count):
            signature = ref.shrincs_sign(message, b"", secret, state, None)
            if not ref.shrincs_verify(message, signature, b"", public):
                failures.append(label)
            depth = HEIGHT - signature[0]
            fields.append((depth, int.from_bytes(signature[17:17 + index_width(depth)], "big")))
        seen[label] = fields
        print(f"     {label}: (leaf depth, leaf index) for counters 0..{count - 1} = {fields}")
    check("unbalanced index field is not a counter", [i for _, i in seen["unbalanced, depth 4"]], [1, 1, 1, 1, 0])
    check("balanced index field is the counter", [i for _, i in seen["balanced, depth 4"]], list(range(16)))
    check("same position (4, 0), different counters: unbalanced, balanced",
          [seen[label].index((4, 0)) for label in ("unbalanced, depth 4", "balanced, depth 4")], [4, 0])
    out["leaf_fields"] = seen
    out["failures"] = failures

    if "--json" in sys.argv:
        with open(sys.argv[sys.argv.index("--json") + 1], "w", encoding="utf-8", newline="\n") as f:
            json.dump(out, f, indent=2, sort_keys=True)
            f.write("\n")
    print("\nRESULT", "FAILED: " + ", ".join(failures) if failures else "all checks passed")
    return 1 if failures else 0


def keygen(ref, structure):
    """Public demo seed. Returns (secret key, public key)."""
    return ref.shrincs_keygen(bytes(range(48)), structure)


if __name__ == "__main__":
    sys.exit(main())
