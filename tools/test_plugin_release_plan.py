#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
"""The release workflow's `plan` step, run as GitHub runs it.

    python3 tools/test_plugin_release_plan.py        # the couplings job

`plugin-release.yml` decides its build matrix in a Python heredoc inside a YAML
`run:` block. Nothing could run that, so a Windows-only Rust plugin found out
by failing its linux and macos legs that the plan ignored `[platform] os`. This
cuts the heredoc out of the workflow itself (never a copy of it), runs it in a
scratch checkout with the environment GitHub would give it, and reads
`$GITHUB_OUTPUT` back. The `publish` step's file-set check is cut out the same
way, because it is the one other place that has to agree with the plan about
how many legs there are.

No network, no third-party packages.
"""

from __future__ import annotations

import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github/workflows/plugin-release.yml"

PLAN_STEP = "Parse plugin.toml and plan the matrix"
PUBLISH_STEP = "Check the file set and derive the digests"

LINUX = {"target": "linux-x64", "runner": "ubuntu-24.04"}
WINDOWS = {"target": "windows-x64", "runner": "windows-2022"}
MACOS = {"target": "macos-arm64", "runner": "macos-15"}


def heredoc(step_name: str) -> str:
    """The Python the named step feeds to `python3 - <<'PY'`, de-indented as YAML does."""
    lines = WORKFLOW.read_text(encoding="utf-8").splitlines()
    start = next(i for i, l in enumerate(lines) if l.strip() == f"- name: {step_name}")
    opener = next(i for i in range(start, len(lines)) if lines[i].strip() == "python3 - <<'PY'")
    body = []
    for line in lines[opener + 1:]:
        if line.strip() == "PY":
            return textwrap.dedent("\n".join(body)) + "\n"
        body.append(line)
    raise AssertionError(f"step '{step_name}' has no closing PY")


def run_script(script: str, cwd: Path, env: dict[str, str]) -> subprocess.CompletedProcess:
    full = {"PATH": os.environ.get("PATH", ""), **env}
    return subprocess.run(
        [sys.executable, "-I", "-"], input=script, cwd=cwd, env=full,
        capture_output=True, text=True, timeout=60,
    )


def manifest(platform: str = "", plugin_id: str = "dice", version: str = "0.1.0") -> str:
    return (
        f'[plugin]\nid = "{plugin_id}"\nversion = "{version}"\nname = "Dice"\n'
        + platform
    )


MARKERS = {"rust": "Cargo.toml", "typescript": "package.json", "python": "pyproject.toml"}


class Plan:
    """One run of the plan step against a scratch plugin directory."""

    def __init__(self, language: str, toml: str, tag: str = "v0.1.0"):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        (self.dir / "plugin.toml").write_text(toml, encoding="utf-8")
        (self.dir / MARKERS[language]).write_text("", encoding="utf-8")
        self.output = self.dir / "github-output"
        self.output.write_text("", encoding="utf-8")
        self.proc = run_script(
            heredoc(PLAN_STEP), self.dir,
            {
                "PLUGIN_DIR": ".", "TAG_PREFIX": "v", "REF_TYPE": "tag", "REF_NAME": tag,
                "GITHUB_OUTPUT": str(self.output),
            },
        )

    @property
    def ok(self) -> bool:
        return self.proc.returncode == 0

    @property
    def outputs(self) -> dict[str, str]:
        return dict(l.split("=", 1) for l in self.output.read_text().splitlines() if "=" in l)

    @property
    def legs(self) -> list[dict]:
        return json.loads(self.outputs["matrix"])["include"]

    def targets(self) -> list[str]:
        return [l["target"] for l in self.legs]

    def close(self) -> None:
        self.tmp.cleanup()


class PlanTests(unittest.TestCase):
    def plan(self, language: str, toml: str, **kw) -> Plan:
        p = Plan(language, toml, **kw)
        self.addCleanup(p.close)
        return p

    def assertPlans(self, p: Plan, want: list[dict]) -> None:
        self.assertTrue(p.ok, p.proc.stdout + p.proc.stderr)
        self.assertEqual([{k: l[k] for k in ("target", "runner")} for l in p.legs], want)
        self.assertEqual(
            json.loads(p.outputs["artifacts"]),
            [f"dice-0.1.0-{w['target']}.astraplugin" for w in want],
        )

    def assertRefused(self, p: Plan, *needles: str) -> None:
        self.assertFalse(p.ok, "the plan should have refused: " + p.proc.stdout)
        self.assertEqual(p.output.read_text(), "", "a refused plan must leave no matrix behind")
        errors = [l for l in p.proc.stdout.splitlines() if l.startswith("::error::")]
        self.assertTrue(errors, p.proc.stdout + p.proc.stderr)
        for n in needles:
            self.assertTrue(any(n in e for e in errors), f"{n!r} not in {errors}")
        self.assertNotIn("Traceback", p.proc.stderr)

    # ── native code: the legs follow `[platform] os` ─────────────────────────

    def test_no_platform_table_is_all_three_legs(self):
        self.assertPlans(self.plan("rust", manifest()), [LINUX, WINDOWS, MACOS])

    def test_platform_table_without_os_is_all_three_legs(self):
        toml = manifest('\n[platform]\narch = ["x86_64"]\n')
        self.assertPlans(self.plan("rust", toml), [LINUX, WINDOWS, MACOS])

    def test_empty_os_is_all_three_legs(self):
        self.assertPlans(self.plan("rust", manifest("\n[platform]\nos = []\n")), [LINUX, WINDOWS, MACOS])

    def test_windows_only_is_one_windows_leg(self):
        p = self.plan("rust", manifest('\n[platform]\nos = ["windows"]\n'))
        self.assertPlans(p, [WINDOWS])
        self.assertEqual(p.legs[0]["language"], "rust")

    def test_linux_only_is_one_linux_leg(self):
        self.assertPlans(self.plan("rust", manifest('\n[platform]\nos = ["linux"]\n')), [LINUX])

    def test_macos_only_is_one_macos_leg(self):
        self.assertPlans(self.plan("rust", manifest('\n[platform]\nos = ["macos"]\n')), [MACOS])

    def test_linux_and_macos_skip_windows(self):
        toml = manifest('\n[platform]\nos = ["linux", "macos"]\n')
        self.assertPlans(self.plan("rust", toml), [LINUX, MACOS])

    def test_every_os_named_is_all_three_legs(self):
        toml = manifest('\n[platform]\nos = ["macos", "windows", "linux"]\n')
        self.assertPlans(self.plan("rust", toml), [LINUX, WINDOWS, MACOS])

    def test_order_and_repeats_in_the_manifest_do_not_change_the_plan(self):
        toml = manifest('\n[platform]\nos = ["macos", "linux", "macos"]\n')
        self.assertPlans(self.plan("rust", toml), [LINUX, MACOS])

    def test_arch_does_not_filter_legs(self):
        toml = manifest('\n[platform]\nos = ["windows"]\narch = ["aarch64"]\n')
        self.assertPlans(self.plan("rust", toml), [WINDOWS])

    # ── native code: what the plan refuses, before any runner starts ─────────

    def test_unknown_os_is_refused(self):
        p = self.plan("rust", manifest('\n[platform]\nos = ["solaris"]\n'))
        self.assertRefused(p, "solaris", '"linux", "windows", "macos"')

    def test_one_unknown_value_refuses_the_whole_list(self):
        # Dropping `freebsd` and building `windows` alone would be a release
        # with fewer platforms than the author wrote down.
        p = self.plan("rust", manifest('\n[platform]\nos = ["windows", "freebsd"]\n'))
        self.assertRefused(p, "freebsd")

    def test_os_values_are_exact_and_lowercase(self):
        for bad in ("Windows", "win32", "darwin", "macos-arm64", "windows-x64", ""):
            with self.subTest(bad=bad):
                p = self.plan("rust", manifest(f'\n[platform]\nos = ["{bad}"]\n'))
                self.assertRefused(p, "[platform].os")

    def test_os_that_is_not_a_list_is_refused(self):
        for value in ('"windows"', "3", "true", '{ windows = true }'):
            with self.subTest(value=value):
                p = self.plan("rust", manifest(f"\n[platform]\nos = {value}\n"))
                self.assertRefused(p, "must be a list of strings")

    def test_os_list_with_a_non_string_is_refused(self):
        for value in ("[1]", '[["windows"]]', '["windows", 2]'):
            with self.subTest(value=value):
                p = self.plan("rust", manifest(f"\n[platform]\nos = {value}\n"))
                self.assertRefused(p, "has no release leg")

    def test_platform_that_is_not_a_table_is_refused(self):
        p = self.plan("rust", 'platform = "windows"\n' + manifest())
        self.assertRefused(p, "[platform]", "must be a table")

    def test_a_bad_os_is_reported_with_the_other_errors(self):
        # The tag is wrong too; both are one run's answer, not two.
        p = self.plan("rust", manifest('\n[platform]\nos = ["solaris"]\n'), tag="v9.9.9")
        self.assertRefused(p, "solaris", "does not match plugin.toml")

    # ── interpreted code: one noarch leg, unless os leaves a system out ──────

    def test_interpreted_code_that_leaves_a_system_out_gets_a_leg_for_each_it_names(self):
        noarch = {"target": "noarch", "runner": "ubuntu-24.04"}
        linux = {"runner": "ubuntu-24.04"}  # nothing is compiled, so every leg is packed there
        for language in ("typescript", "python"):
            for platform, want in (
                ('["windows"]', [{**WINDOWS, **linux}]),
                ('["macos", "linux"]', [LINUX, {**MACOS, **linux}]),
                ('["macos", "windows", "linux"]', [noarch]),
                ("[]", [noarch]),
            ):
                with self.subTest(language=language, os=platform):
                    p = self.plan(language, manifest(f"\n[platform]\nos = {platform}\n"))
                    self.assertPlans(p, want)
                    self.assertEqual(p.legs[0]["language"], language)
            for platform in ('["solaris"]', '"windows"'):
                with self.subTest(language=language, os=platform):
                    p = self.plan(language, manifest(f"\n[platform]\nos = {platform}\n"))
                    self.assertRefused(p, "[platform].os")

    def test_noarch_with_no_platform_is_one_noarch_leg(self):
        noarch = {"target": "noarch", "runner": "ubuntu-24.04"}
        self.assertPlans(self.plan("typescript", manifest()), [noarch])


# The first bytes `file` tells a program by.
ELF = b"\x7fELF\x02\x01\x01" + bytes(9) + struct.pack("<HHIQQQIHHHHHH", 2, 62, 1, 0, 0, 0, 0, 64, 56, 0, 64, 0, 0)
PE = b"MZ" + bytes(58) + struct.pack("<I", 64) + b"PE\0\0" + struct.pack("<HHIIIHHH", 0x8664, 1, 0, 0, 0, 240, 2, 0x20B) + bytes(300)
MACHO = struct.pack("<IIIIIIII", 0xFEEDFACF, 0x0100000C, 0, 2, 0, 0, 0, 0)


class ScriptBundleNativeFiles(unittest.TestCase):
    """A script plugin's bundle for one system, packed on Linux, holds that system's program or none."""

    STEP = "Assert a script bundle's native files are for its own system"

    def gate(self, target: str, *files: bytes) -> subprocess.CompletedProcess:
        text = WORKFLOW.read_text(encoding="utf-8")
        body = re.search(rf"- name: {re.escape(self.STEP)}\n(?:        .*\n)*?        run: \|\n((?:          .*\n|\n)+)", text)
        with tempfile.TemporaryDirectory() as tmp:
            unpacked = Path(tmp, "unpacked")
            unpacked.mkdir()
            Path(unpacked, "index.js").write_text("1\n")
            for i, data in enumerate(files):
                Path(unpacked, f"native{i}").write_bytes(data)
            return subprocess.run(
                ["bash", "-c", textwrap.dedent(body.group(1))], capture_output=True, text=True, timeout=60,
                env={"PATH": os.environ.get("PATH", ""), "RUNNER_TEMP": tmp, "TARGET": target},
            )

    def test_its_own_program_or_none_passes_and_only_a_foreign_one_is_refused(self):
        for target, files, passes in (
            ("windows-x64", (), True),
            ("windows-x64", (PE,), True),
            ("windows-x64", (PE, ELF), True),
            ("windows-x64", (ELF,), False),
            ("linux-x64", (ELF,), True),
            ("linux-x64", (PE,), False),
            ("macos-arm64", (), True),
            ("macos-arm64", (ELF,), False),
            ("macos-arm64", (MACHO,), False),
        ):
            with self.subTest(target=target, files=len(files)):
                got = self.gate(target, *files)
                self.assertEqual(got.returncode == 0, passes, got.stdout + got.stderr)


class PublishAgreesWithThePlan(unittest.TestCase):
    """`publish` reads the plan's artifact list as the WHOLE release.

    A planned subset must pass its file-set check when exactly that subset was
    built, and an unplanned leg's artifact must still be refused.
    """

    def publish(self, planned: Plan, built: list[str]) -> subprocess.CompletedProcess:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        work = Path(tmp.name)
        for target in built:
            name = f"dice-0.1.0-{target}.astraplugin"
            d = work / "dist-legs" / f"astraplugin-{target}"
            d.mkdir(parents=True)
            (d / name).write_bytes(b"bundle " + target.encode())
            (d / (name + ".json")).write_text("{}", encoding="utf-8")
        out = work / "github-output"
        out.write_text("", encoding="utf-8")
        proc = run_script(
            heredoc(PUBLISH_STEP), work,
            {"EXPECTED": planned.outputs["artifacts"], "GITHUB_OUTPUT": str(out)},
        )
        proc.output = dict(l.split("=", 1) for l in out.read_text().splitlines() if "=" in l)
        return proc

    def planned(self, os_list: str) -> Plan:
        p = Plan("rust", manifest(f"\n[platform]\nos = {os_list}\n"))
        self.addCleanup(p.close)
        self.assertTrue(p.ok, p.proc.stdout + p.proc.stderr)
        return p

    def test_a_windows_only_release_publishes_with_only_its_one_leg(self):
        proc = self.publish(self.planned('["windows"]'), ["windows-x64"])
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        got = json.loads(proc.output["artifacts"])
        self.assertEqual([a["target"] for a in got], ["windows-x64"])
        self.assertEqual([a["name"] for a in got], ["dice-0.1.0-windows-x64.astraplugin"])

    def test_a_two_leg_release_publishes_with_its_two_legs(self):
        proc = self.publish(self.planned('["linux", "macos"]'), ["linux-x64", "macos-arm64"])
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertEqual(
            [a["target"] for a in json.loads(proc.output["artifacts"])], ["linux-x64", "macos-arm64"]
        )

    def test_a_leg_that_was_never_planned_is_still_refused(self):
        proc = self.publish(self.planned('["windows"]'), ["windows-x64", "linux-x64"])
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("expected leg artifacts", proc.stdout)

    def test_a_planned_leg_that_is_missing_is_still_refused(self):
        proc = self.publish(self.planned('["linux", "macos"]'), ["linux-x64"])
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("expected leg artifacts", proc.stdout)


class ExtractionTests(unittest.TestCase):
    """The harness must fail loudly if the workflow stops looking the way it expects."""

    def test_both_steps_are_found_and_are_python(self):
        for step in (PLAN_STEP, PUBLISH_STEP):
            src = heredoc(step)
            compile(src, step, "exec")
            self.assertRegex(src, re.compile(r"^import ", re.M))


if __name__ == "__main__":
    unittest.main()
