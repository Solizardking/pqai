#!/usr/bin/env python3
"""Check module pins, URLs and (when present) checked-out revisions; never fetch or run module code.

The pin is the Git link recorded in the index, which can be verified without
the submodule being checked out (for example in CI, where some module
repositories are not readable by the job's token). A checkout, if present,
must also match. Pass --require-checkout to fail when a module is not checked out.
"""
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]

def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args], text=True, stderr=subprocess.PIPE).strip()

def main():
    require_checkout = "--require-checkout" in sys.argv[1:]
    lock = json.loads((ROOT / "upstream/lock.json").read_text())
    if lock["schema_version"] != 1:
        raise ValueError("unsupported integration lock schema")
    configured = set(git("config", "-f", ".gitmodules", "--name-only", "--get-regexp", r"^submodule\..*\.path$").splitlines())
    expected = {f"submodule.{m['path']}.path" for m in lock["modules"]}
    if configured != expected:
        raise ValueError(".gitmodules and lock file do not list the same modules")
    for module in lock["modules"]:
        path = module["path"]
        actual_path = git("config", "-f", ".gitmodules", "--get", f"submodule.{path}.path")
        url = git("config", "-f", ".gitmodules", "--get", f"submodule.{path}.url")
        if actual_path != path or url != module["url"]:
            raise ValueError(f"{path}: path or URL differs from lock")
        index = git("ls-files", "--stage", "--", path).split()
        if len(index) < 2 or index[0] != "160000" or index[1] != module["commit"]:
            raise ValueError(f"{path}: Git link and lock must match")
        if (ROOT / path / ".git").exists():
            sha = git("-C", path, "rev-parse", "HEAD")
            if sha != module["commit"]:
                raise ValueError(f"{path}: checkout {sha} differs from the pinned commit")
            print(f"{module['name']}: {sha} OK")
        elif require_checkout:
            raise ValueError(f"{path}: initialize with git submodule update --init --recursive")
        else:
            print(f"{module['name']}: {module['commit']} gitlink OK (not checked out)")
    git("merge-base", "--is-ancestor", lock["foundation"]["commit"], "HEAD")
    print("Foundation ancestry and all module pins: OK")

if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as exc:
        print(f"Integration check failed: {exc}", file=sys.stderr)
        sys.exit(1)
