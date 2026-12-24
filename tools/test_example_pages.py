#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
"""C41's own tests: red on a page one byte too long, on a moved limit, in the registry
or in the CLI, and on an empty tree."""

import importlib.util
import pathlib
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("pages", HERE / "check-example-pages.py")
C = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(C)


class ExamplePages(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        self.cli("pub const MAX_README_BYTES: usize = 16 * 1024;")

    def cli(self, line):
        source = self.root / C.CLI_SOURCE
        source.parent.mkdir(parents=True, exist_ok=True)
        source.write_text(line + "\n")

    def page(self, size):
        d = self.root / "examples/one"
        d.mkdir(parents=True, exist_ok=True)
        (d / "plugin.toml").write_text("")
        # Two bytes a letter: a check that counted characters would pass it.
        (d / "README.md").write_bytes("я".encode() * (size // 2) + b"." * (size % 2))

    def registry(self, line):
        d = self.root / "reg/bot/lib"
        d.mkdir(parents=True, exist_ok=True)
        (d / "assets.mjs").write_text(line + "\n")
        return self.root / "reg"

    def test_the_limit_is_in_bytes_and_inclusive(self):
        self.page(C.MAX_README_BYTES)
        self.assertEqual(C.problems(self.root), [])
        self.page(C.MAX_README_BYTES + 1)
        self.assertIn("examples/one/README.md", C.problems(self.root)[0])

    def test_a_moved_or_missing_limit_in_the_registry(self):
        self.page(10)
        same = self.registry("export const MAX_README_BYTES = 16 * 1024;")
        self.assertEqual(C.problems(self.root, same), [])
        self.assertIn("8192", C.problems(self.root, self.registry("export const MAX_README_BYTES = 8 * 1024;"))[0])
        self.assertIn("is not where", C.problems(self.root, self.registry("const OTHER = 1;"))[0])

    def test_a_moved_or_missing_limit_in_the_cli(self):
        self.page(10)
        self.cli("pub const MAX_README_BYTES: usize = 8 * 1024;")
        self.assertIn("warns at 8192", C.problems(self.root)[0])
        self.cli("const OTHER: usize = 1;")
        self.assertIn("is not where", C.problems(self.root)[0])

    def test_reading_nothing_is_not_a_pass(self):
        self.assertIn("read nothing", C.problems(self.root)[0])


if __name__ == "__main__":
    unittest.main()
