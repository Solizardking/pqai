#!/usr/bin/env python3
"""Install the CI toolchains from fixed releases, each checked by SHA-256 before use.

    python3 scripts/ci_tools.py elan     Lean's version manager, into ~/.elan
    python3 scripts/ci_tools.py solana   cargo-build-sbf and its compiler, into ~/.cache

`elan-init.sh` is not used: even at a fixed commit it downloads whatever elan release is
latest. Linux x86-64 only. When GITHUB_PATH is set, the tools are added to it.
"""
import hashlib
import os
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
from pathlib import Path

HOME = Path.home()
GITHUB = "https://github.com"
ELAN = (f"{GITHUB}/leanprover/elan/releases/download/v4.5.0/elan-x86_64-unknown-linux-gnu.tar.gz",
        "797beeb1244d07a6887942f85b32b5c03339c5a69adbb24ffa6ca747eb6bd5e4")
AGAVE = (f"{GITHUB}/anza-xyz/agave/releases/download/v4.4.2/solana-release-x86_64-unknown-linux-gnu.tar.bz2",
         "165d29fa81f8a0bce57c647124e38b3e0f1a03fedbb29c2d197df1a780467b1b")
PLATFORM_TOOLS = (f"{GITHUB}/anza-xyz/platform-tools/releases/download/v1.57/platform-tools-linux-x86_64.tar.bz2",
                  "b0f7af104adf726fff2a6a09ea2eb2f2d2965c92295f4d7388c08d140e0c2b00")


def unpack(source, dest):
    url, want = source
    with tempfile.TemporaryFile() as out:
        digest = hashlib.sha256()
        with urllib.request.urlopen(url, timeout=120) as reply:
            while chunk := reply.read(1 << 20):
                digest.update(chunk)
                out.write(chunk)
        if digest.hexdigest() != want:
            raise SystemExit(f"{url}\n  SHA-256 is {digest.hexdigest()}\n  expected   {want}\nNothing was unpacked.")
        out.seek(0)
        dest.mkdir(parents=True, exist_ok=True)
        with tarfile.open(fileobj=out) as archive:
            archive.extractall(dest, filter="tar")
    print(f"checked and unpacked {url.rsplit('/', 1)[1]}")


def add_to_path(folder):
    if os.environ.get("GITHUB_PATH"):
        with open(os.environ["GITHUB_PATH"], "a") as out:
            out.write(f"{folder}\n")


def elan():
    with tempfile.TemporaryDirectory() as tmp:
        unpack(ELAN, Path(tmp))
        subprocess.run([f"{tmp}/elan-init", "-y", "--no-modify-path", "--default-toolchain", "none"], check=True)
    add_to_path(HOME / ".elan/bin")


def solana():
    cache = HOME / ".cache/solana"
    unpack(AGAVE, cache / "agave-4.4.2")
    unpack(PLATFORM_TOOLS, cache / "v1.57/platform-tools")  # where cargo-build-sbf looks first
    add_to_path(cache / "agave-4.4.2/solana-release/bin")


if __name__ == "__main__":
    {"elan": elan, "solana": solana}[sys.argv[1]]()
