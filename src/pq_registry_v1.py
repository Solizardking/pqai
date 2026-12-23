"""Solana PQ Key Registry v1 (solana-program/pq-key-registry docs/PROTOCOL.md)
in dependency-free Python, for pqai's Python integrations (bunker-mode, molt).

EXPERIMENTAL, UNAUDITED. Covers everything in v1 that is hashing and
encoding: keygen-seed and update-lock derivation (HKDF-SHA256), key sets,
the fixed height-5 tagged Merkle tree, proofs, the registered root, key-file
verification, the registry PDA, the 114-byte account and the Create /
Update / Close instruction data. PQ keygen itself (ML-DSA, FN-DSA-R3,
SLH-DSA) is not here: derive public keys with the Rust crate
registry/clawd-pq-registry-v1-compat, which runs the official KATs, and
pass them in.

Checked byte-for-byte against vectors/solana-pq-key-registry-v1/
official-cross-impl.json, produced by the official crates. Synced with
upstream a1fb25a (2026-12-18): ML-DSA-44 is mandatory in every key set
(09fdd36, #37), and the deposit is read from the Rent sysvar rather than
hard-coded (456fd02, #52).
"""

import base64
import hashlib
import hmac
import json

# --- Conventions -----------------------------------------------------------

def tag(s: bytes) -> bytes:
    """tag(s) = len(s):u8 || s."""
    if len(s) > 255:
        raise ValueError("tag too long")
    return bytes([len(s)]) + s


MASTER = b"solana-pq-key-registry/v1/master"
KEYGEN = b"solana-pq-key-registry/v1/keygen"
UNLOCK = b"solana-pq-key-registry/v1/unlock"
LOCK = b"solana-pq-key-registry/v1/lock"
LEAF = b"solana-pq-key-registry/v1/leaf"
NODE = b"solana-pq-key-registry/v1/node"
ROOT = b"solana-pq-key-registry/v1/root"
PASSPHRASE = b"solana-pq-key-registry/v1/passphrase"
SELF_CHECK_MESSAGE = b"solana-pq-key-registry/v1/self-check"
KEY_FILE_FORMAT = "solana-pq-key-registry/v1/keys"

TREE_HEIGHT = 5
NUM_LEAVES = 1 << TREE_HEIGHT
EMPTY_LEAF = bytes(32)


def H(*parts: bytes) -> bytes:
    return hashlib.sha256(b"".join(parts)).digest()


# --- Signature schemes -----------------------------------------------------

# id: (name, pk_len, keygen_seed_len)
SCHEMES = {
    0x0101: ("MlDsa44", 1312, 32),
    0x0102: ("MlDsa65", 1952, 32),
    0x0103: ("MlDsa87", 2592, 32),
    0x0201: ("FnDsaR3_512", 897, 48),
    0x0202: ("FnDsaR3_1024", 1793, 48),
    0x0301: ("SlhDsaSha2_128s", 32, 48),
    0x0302: ("SlhDsaShake128s", 32, 48),
    0x0303: ("SlhDsaSha2_192s", 48, 72),
    0x0304: ("SlhDsaShake192s", 48, 72),
    0x0305: ("SlhDsaSha2_256s", 64, 96),
    0x0306: ("SlhDsaShake256s", 64, 96),
}

ML_DSA_44 = 0x0101  # mandatory first entry of every key set (upstream #37)
DEFAULT_KEY_SET = "0x0101=1,0x0201=1,0x0301=1"

# Clawd scheme id -> v1 scheme id (same parameter set, NOT the same keys:
# Clawd derives with HKDF-SHA512 and uses fn-dsa 0.4 for Falcon).
CLAWD_TO_V1 = {0x0001: 0x0201, 0x0002: 0x0202, 0x0010: 0x0301, 0x0011: 0x0302, 0x0020: 0x0101}


# --- Key derivation and update lock ----------------------------------------

def _prk(ikm: bytes) -> bytes:
    return hmac.new(tag(MASTER), ikm, hashlib.sha256).digest()


def _expand(prk: bytes, info: bytes, length: int) -> bytes:
    out, t, i = b"", b"", 1
    while len(out) < length:
        t = hmac.new(prk, t + info + bytes([i]), hashlib.sha256).digest()
        out += t
        i += 1
    return out[:length]


def keygen_seed(wallet_seed: bytes, scheme_id: int, key_index: int) -> bytes:
    """The seed fed to the scheme's deterministic KeyGen."""
    if len(wallet_seed) != 32:
        raise ValueError("wallet seed is the 32-byte ed25519 seed")
    info = tag(KEYGEN) + scheme_id.to_bytes(2, "little") + key_index.to_bytes(2, "little")
    return _expand(_prk(wallet_seed), info, SCHEMES[scheme_id][2])


def unlock_of(secret: bytes, lock_nonce: bytes) -> bytes:
    """unlock from the wallet seed (or a passphrase secret) and a 16-byte nonce."""
    if len(lock_nonce) != 16:
        raise ValueError("lock nonce is 16 bytes")
    return _expand(_prk(secret), tag(UNLOCK) + lock_nonce, 32)


def lock_of(unlock: bytes) -> bytes:
    return H(tag(LOCK), unlock)


def passphrase_secret(passphrase: str, wallet: bytes) -> bytes:
    """Argon2id(NFKC(passphrase), tag(passphrase) || wallet, 64 MiB, t=3, p=1).

    Needs the optional `argon2-cffi` package.
    """
    import unicodedata
    from argon2.low_level import Type, hash_secret_raw  # optional dependency

    return hash_secret_raw(
        unicodedata.normalize("NFKC", passphrase).encode(),
        tag(PASSPHRASE) + wallet,
        time_cost=3, memory_cost=65536, parallelism=1, hash_len=32, type=Type.ID, version=19,
    )


# --- Key sets --------------------------------------------------------------

def parse_key_set(text: str):
    """'0x0101=1,0x0201=1' -> canonical [(scheme_id, count)] sorted by id."""
    entries = []
    for item in text.split(","):
        sid, count = item.strip().split("=")
        sid = int(sid.strip().removeprefix("0x"), 16)
        entries.append((sid, int(count)))
    return canonical_key_set(entries)


def canonical_key_set(entries):
    entries = sorted(entries)
    if not entries:
        raise ValueError("empty key set")
    ids = [s for s, _ in entries]
    if len(set(ids)) != len(ids):
        raise ValueError("scheme repeats")
    for s, n in entries:
        if s not in SCHEMES:
            raise ValueError(f"unknown scheme 0x{s:04x}")
        if not 1 <= n <= 255:
            raise ValueError("count must be 1..255")
    if sum(n for _, n in entries) > NUM_LEAVES:
        raise ValueError("more than 32 keys")
    # Upstream 09fdd36 (#37): every key set starts with ML-DSA-44, so leaf 0
    # is always (0x0101, 0). IDs are sorted, so it can only be the first.
    if entries[0][0] != ML_DSA_44:
        raise ValueError("the first key must be ML-DSA-44 (0x0101); add 0x0101=1")
    return entries


def key_set_text(entries) -> str:
    return ",".join(f"0x{s:04x}={n}" for s, n in entries)


def encode_key_set(entries) -> bytes:
    """n:u8 || n x (scheme_id:u16le || count:u8)."""
    out = bytes([len(entries)])
    for s, n in entries:
        out += s.to_bytes(2, "little") + bytes([n])
    return out


def leaves_of(entries):
    """[(leaf_index, scheme_id, key_index)] in canonical order."""
    out = []
    for s, n in entries:
        for k in range(n):
            out.append((len(out), s, k))
    return out


def leaf_index(entries, scheme_id, key_index):
    for i, s, k in leaves_of(entries):
        if (s, k) == (scheme_id, key_index):
            return i
    return None


def key_set_from_clawd(clawd_scheme_ids):
    return canonical_key_set([(CLAWD_TO_V1[c], 1) for c in clawd_scheme_ids])


# --- Tree and root ---------------------------------------------------------

def leaf_hash(scheme_id: int, key_index: int, pk_hash: bytes) -> bytes:
    return H(tag(LEAF), scheme_id.to_bytes(2, "little"), key_index.to_bytes(2, "little"), pk_hash)


def node_hash(left: bytes, right: bytes) -> bytes:
    return H(tag(NODE), left, right)


def tree_layers(leaves):
    if len(leaves) != NUM_LEAVES:
        raise ValueError("tree has 32 leaves")
    layers = [list(leaves)]
    while len(layers[-1]) > 1:
        cur = layers[-1]
        layers.append([node_hash(cur[i], cur[i + 1]) for i in range(0, len(cur), 2)])
    return layers


def proof(layers, index):
    out = []
    for level in range(TREE_HEIGHT):
        out.append(layers[level][index ^ 1])
        index >>= 1
    return out


def registered_root(wallet: bytes, key_set_encoded: bytes, tree_root: bytes) -> bytes:
    return H(tag(ROOT), wallet, key_set_encoded, tree_root)


def commitment(wallet: bytes, entries, public_keys):
    """public_keys: {(scheme_id, key_index): pk bytes}. Returns (root, layers)."""
    leaves = [EMPTY_LEAF] * NUM_LEAVES
    for i, s, k in leaves_of(entries):
        pk = public_keys[(s, k)]
        if len(pk) != SCHEMES[s][1]:
            raise ValueError(f"wrong public key length for 0x{s:04x}")
        leaves[i] = leaf_hash(s, k, H(pk))
    layers = tree_layers(leaves)
    return registered_root(wallet, encode_key_set(entries), layers[-1][0]), layers


def verify_key(root, wallet, entries, scheme_id, key_index, pk_hash, siblings) -> bool:
    i = leaf_index(entries, scheme_id, key_index)
    if i is None or len(siblings) != TREE_HEIGHT:
        return False
    acc = leaf_hash(scheme_id, key_index, pk_hash)
    for sib in siblings:
        acc = node_hash(acc, sib) if i & 1 == 0 else node_hash(sib, acc)
        i >>= 1
    return registered_root(wallet, encode_key_set(entries), acc) == root


# --- Key file --------------------------------------------------------------

_B58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def b58decode(s: str) -> bytes:
    n = 0
    for c in s:
        n = n * 58 + _B58.index(c)
    raw = n.to_bytes((n.bit_length() + 7) // 8, "big") if n else b""
    return bytes(len(s) - len(s.lstrip("1"))) + raw


def b58encode(b: bytes) -> str:
    n = int.from_bytes(b, "big")
    out = ""
    while n:
        n, r = divmod(n, 58)
        out = _B58[r] + out
    return "1" * (len(b) - len(b.lstrip(b"\0"))) + out


_KEYFILE_FIELDS = {"format", "wallet", "keySet", "root", "keys"}
_ENTRY_FIELDS = {"schemeId", "scheme", "keyIndex", "publicKey", "imported"}


def verify_key_file(doc) -> bytes:
    """Checks a parsed key file like the official KeyFile::verify; returns the root."""
    if isinstance(doc, str):
        doc = json.loads(doc)
    if set(doc) != _KEYFILE_FIELDS or doc["format"] != KEY_FILE_FORMAT:
        raise ValueError("not a v1 key file")
    wallet = b58decode(doc["wallet"])
    if len(wallet) != 32:
        raise ValueError("wallet must be 32 bytes")
    entries = parse_key_set(doc["keySet"])
    slots = leaves_of(entries)
    if len(doc["keys"]) != len(slots):
        raise ValueError("keys do not match the key set")
    pks = {}
    for e, (_, s, k) in zip(doc["keys"], slots):
        if set(e) != _ENTRY_FIELDS or not isinstance(e["imported"], bool):
            raise ValueError("bad key entry")
        if (e["schemeId"], e["scheme"], e["keyIndex"]) != (f"0x{s:04x}", SCHEMES[s][0], k):
            raise ValueError("entry out of order or mislabeled")
        pks[(s, k)] = base64.b64decode(e["publicKey"], validate=True)
    root, _ = commitment(wallet, entries, pks)
    if base64.b64decode(doc["root"], validate=True) != root:
        raise ValueError("root is not the root of the listed keys")
    return root


# --- Registry PDA, account and instructions --------------------------------

REGISTRY_SEED = b"registry"
ACCOUNT_LEN = 114
ACCOUNT_VERSION = 1
def deposit_at(lamports_per_byte: int) -> int:
    """Rent-exempt minimum for the registry account at the Rent sysvar's
    rate: (128 + ACCOUNT_LEN) x lamports_per_byte."""
    return (128 + ACCOUNT_LEN) * lamports_per_byte


# Agave's built-in Rent::default() (6960/byte), which Mollusk and a fresh test
# validator use; the cross-impl vectors' deposit. NOT the network value:
# clients must read the deposit from the Rent sysvar or
# getMinimumBalanceForRentExemption (PROTOCOL.md since upstream 456fd02).
RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT = deposit_at(6960)  # 1,684,320
RENT_EXEMPT_MINIMUM_DEFAULT = RENT_EXEMPT_MINIMUM_AGAVE_DEFAULT  # old name
# The mainnet/devnet deposit PROTOCOL.md quotes for 2026-12-11 (2,575/byte).
# Informational: the rate can change.
DEPOSIT_MAINNET_2026_12_11 = deposit_at(2575)  # 623,150

_P = 2**255 - 19
_D = (-121665 * pow(121666, _P - 2, _P)) % _P


def is_on_curve(b: bytes) -> bool:
    """curve25519-dalek CompressedEdwardsY::decompress().is_some()."""
    y = int.from_bytes(b, "little") & ((1 << 255) - 1)
    y %= _P
    u = (y * y - 1) % _P
    v = (_D * y * y + 1) % _P
    w = u * pow(v, _P - 2, _P) % _P
    return w == 0 or pow(w, (_P - 1) // 2, _P) == 1


def find_program_address(seeds, program_id: bytes):
    for bump in range(255, -1, -1):
        h = H(*seeds, bytes([bump]), program_id, b"ProgramDerivedAddress")
        if not is_on_curve(h):
            return h, bump
    raise ValueError("no viable bump")


def find_registry_address(program_id: bytes, wallet: bytes):
    return find_program_address([REGISTRY_SEED, wallet], program_id)


def pack_account(bump, wallet, root, lock_nonce, lock) -> bytes:
    return bytes([ACCOUNT_VERSION, bump]) + wallet + root + lock_nonce + lock


def unpack_account(data: bytes):
    if len(data) != ACCOUNT_LEN:
        raise ValueError("registry account is 114 bytes")
    return {
        "account_version": data[0], "bump": data[1], "wallet": data[2:34],
        "root": data[34:66], "lock_nonce": data[66:82], "lock": data[82:114],
    }


def ix_create(root, lock_nonce, lock) -> bytes:
    return b"\x00" + root + lock_nonce + lock


def ix_update(new_root, unlock, next_lock_nonce, next_lock) -> bytes:
    return b"\x01" + new_root + unlock + next_lock_nonce + next_lock


def ix_close(unlock) -> bytes:
    return b"\x02" + unlock
