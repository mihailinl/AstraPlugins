#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
"""The author-owned workflow's plan step, run as GitHub runs it, and held to
the reusable workflow's.

    python3 tools/test_init_ci_author_owned.py        # the couplings job

`astra-plugin init-ci` writes `astra-plugin-cli/resources/init-ci/author-owned.yml`
into an author's repository, and its `plan` step decides which builds a tag
starts: one per `[platform].os` for a Rust plugin, one `noarch` otherwise unless `os` leaves a system out. That
is the same decision `plugin-release.yml`'s plan makes since #271, written a
second time in a second file, and two files that must agree are how a Windows-only
plugin once failed its Linux and macOS legs. So this does what
`tools/test_plugin_release_plan.py` does for the first file — cuts the heredoc
out of the file itself (never a copy), runs it in a scratch checkout with the
environment GitHub gives it, reads `$GITHUB_OUTPUT` back — and then feeds both
plans the same plugins and compares what they decide.

The template's placeholders (`@@TAG_PREFIX@@` and the rest) sit inside quoted
scalars and comments, so the file is a valid workflow as it stands and the
plan's script needs nothing substituted: it reads its inputs from the
environment, which is set here the way the workflow's own `env:` block sets it.

No network, no third-party packages.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_plugin_release_plan as reusable  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
TEMPLATE = ROOT / "astra-plugin-cli/resources/init-ci/author-owned.yml"
RELEASE = ROOT / ".github/workflows/plugin-release.yml"

LINUX = {"target": "linux-x64", "runner": "ubuntu-24.04"}
WINDOWS = {"target": "windows-x64", "runner": "windows-2022"}
MACOS = {"target": "macos-arm64", "runner": "macos-15"}
NOARCH = {"target": "noarch", "runner": "ubuntu-24.04"}


def plan_script() -> str:
    """The Python the template's plan step feeds to `python3 - <<'PY'`."""
    lines = TEMPLATE.read_text(encoding="utf-8").splitlines()
    openers = [i for i, l in enumerate(lines) if l.strip() == "python3 - <<'PY'"]
    assert len(openers) == 1, f"expected exactly one heredoc in the template, found {len(openers)}"
    body = []
    for line in lines[openers[0] + 1:]:
        if line.strip() == "PY":
            return textwrap.dedent("\n".join(body)) + "\n"
        body.append(line)
    raise AssertionError("the plan heredoc has no closing PY")


class AuthorPlan:
    """One run of the author-owned plan against a scratch plugin."""

    def __init__(self, language: str, toml: str, tag: str = "v0.1.0", prefix: str = "v", plugin_dir: str = "."):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        d = root / plugin_dir
        d.mkdir(parents=True, exist_ok=True)
        (d / "plugin.toml").write_text(toml, encoding="utf-8")
        (d / reusable.MARKERS[language]).write_text("", encoding="utf-8")
        self.output = root / "github-output"
        self.output.write_text("", encoding="utf-8")
        self.proc = reusable.run_script(
            plan_script(), root,
            {"PLUGIN_DIR": plugin_dir, "TAG_PREFIX": prefix, "GITHUB_REF_NAME": tag,
             "GITHUB_OUTPUT": str(self.output)},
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

    def close(self) -> None:
        self.tmp.cleanup()


def legs_of(plan) -> list[tuple[str, str, str]]:
    return [(l["target"], l["runner"], l["artifact"]) for l in plan.legs]


class OsFilteringTests(unittest.TestCase):
    def plan(self, language: str, toml: str, **kw) -> AuthorPlan:
        p = AuthorPlan(language, toml, **kw)
        self.addCleanup(p.close)
        return p

    def assertPlans(self, p: AuthorPlan, want: list[dict]) -> None:
        self.assertTrue(p.ok, p.proc.stdout + p.proc.stderr)
        self.assertEqual([{k: l[k] for k in ("target", "runner")} for l in p.legs], want)
        self.assertEqual(
            [l["artifact"] for l in p.legs], [f"dice-0.1.0-{w['target']}.astraplugin" for w in want]
        )

    def test_a_windows_only_plugin_builds_on_windows_only(self):
        p = self.plan("rust", reusable.manifest('\n[platform]\nos = ["windows"]\n'))
        self.assertPlans(p, [WINDOWS])
        self.assertEqual(p.legs[0]["language"], "rust")

    def test_no_platform_table_builds_all_three(self):
        self.assertPlans(self.plan("rust", reusable.manifest()), [LINUX, WINDOWS, MACOS])

    def test_empty_os_and_a_table_without_os_build_all_three(self):
        for platform in ("\n[platform]\nos = []\n", '\n[platform]\narch = ["x86_64"]\n'):
            with self.subTest(platform=platform):
                self.assertPlans(self.plan("rust", reusable.manifest(platform)), [LINUX, WINDOWS, MACOS])

    def test_two_named_systems_build_two_legs_in_canonical_order(self):
        toml = reusable.manifest('\n[platform]\nos = ["macos", "linux", "macos"]\n')
        self.assertPlans(self.plan("rust", toml), [LINUX, MACOS])

    def test_interpreted_code_is_one_noarch_leg_unless_os_leaves_a_system_out(self):
        # Nothing is compiled, so every leg is packed on Linux.
        def on_linux(leg):
            return {**leg, "runner": LINUX["runner"]}

        for language in ("typescript", "python"):
            for platform, want in (
                ("[]", [NOARCH]),
                ('["macos", "windows", "linux"]', [NOARCH]),
                ('["windows"]', [on_linux(WINDOWS)]),
                ('["macos", "linux"]', [LINUX, on_linux(MACOS)]),
            ):
                with self.subTest(language=language, os=platform):
                    p = self.plan(language, reusable.manifest(f"\n[platform]\nos = {platform}\n"))
                    self.assertPlans(p, want)
                    self.assertEqual(p.legs[0]["language"], language)

    def test_an_os_with_no_build_here_is_refused_before_a_runner_starts(self):
        # One unknown value refuses the whole list: dropping `freebsd` and
        # building `windows` alone would be fewer platforms than the author wrote.
        for value in ('["solaris"]', '["windows", "freebsd"]', '"windows"', "3", '["Windows"]', "[1]", '[["windows"]]'):
            with self.subTest(os=value):
                p = self.plan("rust", reusable.manifest(f"\n[platform]\nos = {value}\n"))
                self.assertFalse(p.ok, p.proc.stdout)
                self.assertIn("::error::[platform].os must be a list of linux, windows, macos", p.proc.stdout)
                self.assertEqual(p.output.read_text(), "", "a refused plan must leave no matrix behind")
                self.assertNotIn("Traceback", p.proc.stderr)

    def test_a_platform_that_is_not_a_table_is_refused_too(self):
        p = self.plan("rust", 'platform = "windows"\n' + reusable.manifest())
        self.assertFalse(p.ok, p.proc.stdout)
        self.assertNotIn("Traceback", p.proc.stderr)


class TagAssertionTests(unittest.TestCase):
    def run_plan(self, **kw) -> AuthorPlan:
        p = AuthorPlan("rust", reusable.manifest(), **kw)
        self.addCleanup(p.close)
        return p

    def test_the_tag_must_be_the_prefix_and_the_manifests_version(self):
        self.assertTrue(self.run_plan(tag="v0.1.0").ok)
        for tag in ("v0.1.1", "0.1.0", "dice-v0.1.0"):
            with self.subTest(tag=tag):
                p = self.run_plan(tag=tag)
                self.assertFalse(p.ok)
                self.assertIn("does not match plugin.toml: expected v0.1.0", p.proc.stdout)
                self.assertEqual(p.output.read_text(), "", "a refused plan must leave no matrix behind")

    def test_a_monorepo_prefix_and_directory(self):
        p = self.run_plan(tag="dice-v0.1.0", prefix="dice-v", plugin_dir="plugins/dice")
        self.assertTrue(p.ok, p.proc.stdout + p.proc.stderr)
        self.assertEqual((p.outputs["id"], p.outputs["version"]), ("dice", "0.1.0"))
        # the same tag under the bare prefix is the mistake a monorepo makes
        bare = self.run_plan(tag="dice-v0.1.0", prefix="v", plugin_dir="plugins/dice")
        self.assertFalse(bare.ok)


class AgreesWithTheReusableWorkflow(unittest.TestCase):
    """The same plugins, both plans: the same builds, the same file names."""

    SCENARIOS = [
        ("rust", reusable.manifest()),
        ("rust", reusable.manifest('\n[platform]\nos = ["windows"]\n')),
        ("rust", reusable.manifest('\n[platform]\nos = ["linux"]\n')),
        ("rust", reusable.manifest('\n[platform]\nos = ["macos"]\n')),
        ("rust", reusable.manifest('\n[platform]\nos = ["linux", "macos"]\n')),
        ("rust", reusable.manifest('\n[platform]\nos = ["windows"]\narch = ["aarch64"]\n')),
        ("rust", reusable.manifest("\n[platform]\nos = []\n")),
        ("typescript", reusable.manifest()),
        ("python", reusable.manifest()),
    ]

    def test_a_script_plugin_that_leaves_a_system_out_is_where_they_differ(self):
        # The reusable workflow still packs `noarch`. When it follows `os` too, this
        # fails: move the case into SCENARIOS and delete this test.
        toml = reusable.manifest('\n[platform]\nos = ["windows"]\n')
        theirs, ours = reusable.Plan("typescript", toml), AuthorPlan("typescript", toml)
        self.addCleanup(theirs.close)
        self.addCleanup(ours.close)
        self.assertEqual([l["target"] for l in theirs.legs], ["noarch"])
        self.assertEqual([l["target"] for l in ours.legs], ["windows-x64"])

    def test_every_scenario_plans_the_same_legs(self):
        for language, toml in self.SCENARIOS:
            with self.subTest(language=language, toml=toml):
                theirs = reusable.Plan(language, toml)
                ours = AuthorPlan(language, toml)
                self.addCleanup(theirs.close)
                self.addCleanup(ours.close)
                self.assertTrue(theirs.ok and ours.ok, theirs.proc.stdout + ours.proc.stdout)
                self.assertEqual(legs_of(ours), [(l["target"], l["runner"], a) for l, a in zip(theirs.legs, json.loads(theirs.outputs["artifacts"]))])
                self.assertEqual([l["language"] for l in ours.legs], [l["language"] for l in theirs.legs])

    def test_what_one_refuses_the_other_refuses(self):
        for platform in ('["solaris"]', '"windows"', "3", '["windows", "freebsd"]', "[1]"):
            toml = reusable.manifest(f"\n[platform]\nos = {platform}\n")
            theirs, ours = reusable.Plan("rust", toml), AuthorPlan("rust", toml)
            self.addCleanup(theirs.close)
            self.addCleanup(ours.close)
            self.assertFalse(theirs.ok, platform)
            self.assertFalse(ours.ok, f"the author-owned plan accepts os = {platform}")


class ActionPinsAgree(unittest.TestCase):
    """Both files pin every shared action to the same commit.

    A pin moved in one and not the other is two files that no longer mean the
    same build environment, and nothing else compares them.
    """

    USES = re.compile(r"uses:\s*([\w./-]+)@([0-9a-f]{40})\s*#\s*(\S+)")

    def pins(self, path: Path) -> dict[str, tuple[str, str]]:
        return {m[1]: (m[2], m[3]) for m in self.USES.finditer(path.read_text(encoding="utf-8"))}

    def test_every_action_is_pinned_and_matches_plugin_release(self):
        ours, theirs = self.pins(TEMPLATE), self.pins(RELEASE)
        text = TEMPLATE.read_text(encoding="utf-8")
        self.assertEqual(len(re.findall(r"^\s*(?:- )?uses:", text, re.M)), sum(
            1 for _ in self.USES.finditer(text)), "an action in the template is not pinned to a commit")
        self.assertGreaterEqual(len(ours), 7)
        for action, pin in ours.items():
            with self.subTest(action=action):
                self.assertIn(action, theirs, f"{action} is not used by plugin-release.yml, so nothing keeps this pin honest")
                self.assertEqual(pin, theirs[action])


class TemplateShapeTests(unittest.TestCase):
    def test_the_placeholders_are_exactly_the_five_the_cli_fills(self):
        text = TEMPLATE.read_text(encoding="utf-8")
        found = sorted(set(re.findall(r"@@([A-Z_]+)@@", text)))
        self.assertEqual(found, ["CLI_VERSION", "LINUX_PACKAGES", "PLUGIN_DIR", "TAG_PREFIX", "TEMPLATE_VERSION"])
        src = (ROOT / "astra-plugin-cli/src/commands/init_ci.rs").read_text(encoding="utf-8")
        for name in found:
            self.assertIn(f'"@@{name}@@"', src, f"init_ci.rs never fills @@{name}@@")

    def test_the_first_line_is_the_marker_the_cli_reads(self):
        src = (ROOT / "astra-plugin-cli/src/commands/init_ci.rs").read_text(encoding="utf-8")
        marker = re.search(r'AUTHOR_OWNED_MARKER: &str = "([^"]+)"', src).group(1)
        self.assertTrue(TEMPLATE.read_text(encoding="utf-8").startswith(marker + " @@TEMPLATE_VERSION@@\n"))

    def test_it_calls_no_reusable_workflow_and_no_service(self):
        text = TEMPLATE.read_text(encoding="utf-8")
        self.assertNotIn("plugin-release.yml", text)
        for literal in ("api.minice.ai", "author/wake", "ACTIONS_ID_TOKEN_REQUEST_", "secrets:"):
            self.assertNotIn(literal, text)


if __name__ == "__main__":
    unittest.main()
