#!/usr/bin/env python3
"""Rebuild the registry program that is on devnet and compare it, byte for byte.

    python3 scripts/ci_tools.py solana-devnet-registry   once: the tools it was built with
    python3 scripts/reproduce_devnet_registry.py         clone, build, compare

The devnet program was built from the SDK repository, not from the copy in this one.
The sources are the same, but the build paths and the Solana crates around them are not,
so only that repository gives the same bytes. The expected SHA-256 comes from the saved
RPC answer in receipts/devnet/. The matching file is left in target/deploy/, where the
program's tests look for it.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = "https://github.com/Solizardking/clawd-chain-sdk"
COMMIT = "331d7abcd7bf9e1d4a69c72bf61da0ef373bb1d5"
BUILD = Path.home() / ".cache/solana/agave-4.2.2/solana-release/bin/cargo-build-sbf"
ELF = "clawd_pq_key_registry_program.so"
CRATES = ("clawd-pq-key-registry-program", "clawd-pq-key-registry-interface")


def deployed(index=ROOT / "receipts/devnet/index.json"):
    """(size, SHA-256) of the program bytes that the devnet RPC returned."""
    for receipt in json.loads(index.read_text())["receipts"]:
        if receipt["name"] == "registry-program-data":
            return receipt["facts"]["elf_bytes"], receipt["facts"]["elf_sha256"]
    raise SystemExit("receipts/devnet/index.json has no registry-program-data receipt")


def sources(folder):
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*.rs"))}


def main():
    size, want = deployed()
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp) / "sdk"
        git = ["git", "-C", str(repo)]
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        subprocess.run([*git, "fetch", "-q", "--depth", "1", SOURCE, COMMIT], check=True)
        subprocess.run([*git, "checkout", "-q", "FETCH_HEAD"], check=True)
        env = {**os.environ, "PATH": f"{BUILD.parent}{os.pathsep}{os.environ['PATH']}"}
        env.pop("CARGO_TARGET_DIR", None)
        subprocess.run([str(BUILD), "--arch", "v3", "--tools-version", "v1.54",
                        "--manifest-path", f"{CRATES[0]}/Cargo.toml", "--", "--locked"],
                       cwd=repo, env=env, check=True)
        built = (repo / "target/deploy" / ELF).read_bytes()
        got = hashlib.sha256(built).hexdigest()
        print(f"devnet  {size} bytes  {want}\nrebuilt {len(built)} bytes  {got}")
        if (len(built), got) != (size, want):
            raise SystemExit("The rebuild is not the program on devnet.")
        for crate in CRATES:
            if sources(repo / crate / "src") != sources(ROOT / "registry" / crate / "src"):
                raise SystemExit(f"registry/{crate}/src is no longer the source that was deployed.")
        out = ROOT / "target/deploy" / ELF
        out.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(repo / "target/deploy" / ELF, out)
    print(f"Same bytes, and the same source as registry/. Saved to {out.relative_to(ROOT)}.")


if __name__ == "__main__":
    sys.exit(main())
