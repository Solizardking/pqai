#!/usr/bin/env python3
"""Check integrations/: PQSB pin matches docs/integrations.md, original modules
exist, and their dependency-free tests pass.

Usage: python3 scripts/check_integrations.py
"""
import os
import re
import subprocess
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
fails = 0


def check(cond, what):
    global fails
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        fails += 1


def run(*cmd):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)


docs = open(os.path.join(ROOT, "docs", "integrations.md")).read()
documented = re.search(r"integrations/pqsb`.*?`([0-9a-f]{40})`", docs, re.S)
tree = run("git", "ls-tree", "HEAD", "integrations/pqsb").stdout.split()
pinned = tree[2] if len(tree) >= 3 else None
check(bool(documented) and pinned == documented.group(1),
      "PQSB gitlink matches the revision in docs/integrations.md (%s)" % pinned)

for mod in ("molt", "falcon-round3", "bunker-mode", "bunkr", "boundary"):
    check(os.path.isfile(os.path.join(ROOT, "integrations", mod, "README.md")),
          "integrations/%s/README.md exists" % mod)

for mod in ("molt", "falcon-round3", "bunker-mode", "boundary"):
    r = run(sys.executable, "-m", "unittest", "discover", "-s",
            "integrations/%s/tests" % mod)
    check(r.returncode == 0, "integrations/%s tests pass" % mod)

sys.exit(1 if fails else 0)
