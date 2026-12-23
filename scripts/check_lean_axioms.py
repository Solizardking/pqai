#!/usr/bin/env python3
"""Check six named Lean model goals; fail closed on missing audit results."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
GOALS = tuple("PqRegistry." + name for name in (
    "readLe_leBytes",
    "decode_encode",
    "encode_decode",
    "decode_wf",
    "unpack_pack",
    "step_preserves_deposit_backed",
))
# Standard Lean kernel axioms only; in particular sorryAx is NOT permitted.
ALLOWED = frozenset({"propext", "Classical.choice", "Quot.sound"})
RESULT = re.compile(
    r"^'([^'\n]+)' (?:does not depend on any axioms|"
    r"depends on axioms:\s*\[([^\]]*)\])\s*$",
    re.MULTILINE,
)


def parse_results(output):
    results = {}
    for match in RESULT.finditer(output):
        name, axioms = match.groups()
        if name not in GOALS or name in results:
            raise ValueError(f"Unexpected or duplicate audit result: {name}")
        dependencies = sorted(x.strip() for x in (axioms or "").split(",") if x.strip())
        unexpected = set(dependencies) - ALLOWED
        if unexpected:
            raise ValueError(f"{name}: disallowed axioms: {sorted(unexpected)}")
        results[name] = dependencies
    if set(results) != set(GOALS):
        raise ValueError(f"Missing audit results: {sorted(set(GOALS) - set(results))}")
    return {name: results[name] for name in GOALS}


class ParserTests(unittest.TestCase):
    def fixture(self):
        return "\n".join(f"'{name}' does not depend on any axioms" for name in GOALS)

    def test_complete(self):
        self.assertEqual(set(parse_results(self.fixture())), set(GOALS))

    def test_allowed_axioms(self):
        output = self.fixture().replace(
            "does not depend on any axioms",
            "depends on axioms: [propext,\n Classical.choice, Quot.sound]",
            1,
        )
        self.assertEqual(set(parse_results(output)[GOALS[0]]), ALLOWED)

    def test_disallowed(self):
        for axiom in ("sorryAx", "Research.unspecified"):
            with self.subTest(axiom=axiom), self.assertRaises(ValueError):
                parse_results(self.fixture().replace(
                    "does not depend on any axioms",
                    f"depends on axioms: [{axiom}]", 1))

    def test_missing_and_duplicate(self):
        lines = self.fixture().splitlines()
        for output in ("\n".join(lines[1:]), "\n".join(lines + lines[:1]), ""):
            with self.subTest(output=output), self.assertRaises(ValueError):
                parse_results(output)

    def test_unexpected_declaration(self):
        with self.assertRaises(ValueError):
            parse_results(self.fixture() + "\n'Other.goal' does not depend on any axioms")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--output", type=Path, default=None, help="Write JSON evidence")
    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(ParserTests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1

    formal = ROOT / "formal"
    try:
        revision = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        version = subprocess.check_output(
            ["lake", "env", "lean", "--version"], cwd=formal, text=True).strip()
        proc = subprocess.run(
            ["lake", "env", "lean", "Audit.lean"], cwd=formal,
            capture_output=True, text=True, check=False)
        raw = proc.stdout + "\n" + proc.stderr
        print(raw, end="")
        if proc.returncode != 0:
            raise ValueError(f"Lean audit exited {proc.returncode}")
        results = parse_results(raw)
    except (OSError, subprocess.CalledProcessError, ValueError) as error:
        print(f"Audit failed: {error}", file=sys.stderr)
        return 1

    report = {
        "schema": "pqai-lean-model-axiom-audit/v1",
        "commit": revision,
        "toolchain": (formal / "lean-toolchain").read_text().strip(),
        "lean_version": version,
        "scope": "six named Clawd-format registry model goals only",
        "allowed_axioms": sorted(ALLOWED),
        "declarations": results,
        "status": "pass",
    }
    if args.output:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(f"Checked {len(results)}/{len(GOALS)} named declarations; allowed axioms only.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
