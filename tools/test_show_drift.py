#!/usr/bin/env python3
"""Nothing of Astra's main reaches a public log of this repository.

    python3 tools/test_show_drift.py        # what the `couplings` job runs

`proto-upstream` compares files of this repository with a private checkout. On 2026-12-31 it printed the difference of
the command schema, and with it the names of commands no released Astra had.
"""
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
CI = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
SECRET = "a_command_nobody_has_yet"


def step(name: str) -> str:
    """The `run: |` block of the ci.yml step with this name."""
    at = CI.index(f"      - name: {name}\n")
    body = CI[at:].split("        run: |\n", 1)[1]
    lines = []
    for line in body.split("\n"):
        if line.strip() and not line.startswith(" " * 10):
            break
        lines.append(line[10:])
    return "\n".join(lines)


class ShowDrift(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = pathlib.Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)

    def run_in(self, github: bool, *argv, **kw):
        env = {k: v for k, v in os.environ.items() if k != "GITHUB_ACTIONS"} | kw.pop("env", {})
        if github:
            env["GITHUB_ACTIONS"] = "true"
        done = subprocess.run(argv, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **kw)
        return done.returncode, done.stdout

    def test_a_count_on_github_and_the_lines_at_home(self):
        ours, theirs = self.dir / "ours", self.dir / "theirs"
        ours.write_text("one\ntwo\n")
        theirs.write_text(f"one\n{SECRET}\nthree\n")
        code, out = self.run_in(True, "bash", str(ROOT / "tools/show-drift.sh"), str(ours), str(theirs))
        self.assertEqual(code, 0, out)
        self.assertIn("3 line(s) differ", out)
        self.assertNotIn(SECRET, out)
        code, out = self.run_in(False, "bash", str(ROOT / "tools/show-drift.sh"), str(ours), str(theirs))
        self.assertEqual(code, 0, out)
        self.assertIn(f"+{SECRET}", out)

    def test_the_command_schema_step_fails_and_names_only_the_file(self):
        schema = "spec/content/schemas/portable-command-v1.schema.json"
        astra = self.dir / "astra-core/schemas"
        astra.mkdir(parents=True)
        text = (ROOT / schema).read_text(encoding="utf-8")
        (astra / "portable-command.schema.json").write_text(text.replace('"type"', f'"{SECRET}",\n"type"', 1), encoding="utf-8")
        code, out = self.run_in(True, "bash", "-c", step("the vendored portable-command schema matches Astra's (full)"),
                                cwd=ROOT, env={"ASTRA_ROOT": str(self.dir), "ASTRA_REF": "0" * 40, "GITHUB_STEP_SUMMARY": str(self.dir / "s")})
        self.assertNotEqual(code, 0, out)
        self.assertIn(schema, out)
        self.assertIn("line(s) differ", out)
        self.assertNotIn(SECRET, out)

    def test_the_parity_step_fails_and_names_no_row(self):
        fake = self.dir / "python3"
        fake.write_text(f"#!/bin/sh\necho 'parity: 2 rules'\necho '  R6  the daemon gates {SECRET}, which no row has' >&2\nexit 1\n")
        fake.chmod(0o755)
        code, out = self.run_in(True, "bash", "-c", step("parity R5, R6 (daemon_calls provenance, permission gates)"),
                                cwd=ROOT, env={"ASTRA_ROOT": str(self.dir), "PATH": f"{self.dir}:{os.environ['PATH']}"})
        self.assertNotEqual(code, 0, out)
        self.assertIn("1 finding(s)", out)
        self.assertNotIn(SECRET, out)

    def test_nothing_in_the_job_prints_a_difference_by_itself(self):
        job = re.split(r"\n  [a-z][a-z0-9-]*:\n", CI.split("\n  proto-upstream:\n", 1)[1], maxsplit=1)[0]
        self.assertGreater(len(job), 20_000, "this read something else than the proto-upstream job")
        for where, text in (("ci.yml, proto-upstream", job), ("gen-proto-lock.sh", (ROOT / "tools/gen-proto-lock.sh").read_text(encoding="utf-8"))):
            for line in text.split("\n"):
                code = line.split("#", 1)[0]
                if re.search(r"(^|[\s;|&(])(git\b.*\s)?diff\s", code) and not re.search(r"\s(-q|--quiet)\b", code):
                    self.assertRegex(code, r"^\s*(echo|printf)\b", f"{where} prints a difference: {line.strip()}")


if __name__ == "__main__":
    sys.exit(unittest.main())
