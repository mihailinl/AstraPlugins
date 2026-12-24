#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
"""C41: the page of every example plugin fits into what the catalogue keeps of it,
and the CLI warns authors at the same number.

    python3 tools/check-example-pages.py                          # the couplings job
    python3 tools/check-example-pages.py --registry-dir _registry # proto-upstream: the number too
    python3 tools/check-example-pages.py --root DIR               # another tree (the test suite)

THE BUG. telegram-client 0.6.2 told people, at the end of its README, to replace
a bot token that older versions could have written into their log. The registry
keeps the first 16 KiB of a README (`MAX_README_BYTES`, bot/lib/assets.mjs) and
puts "read the rest on GitHub" under the cut; the README had 22 KB. The release
was green, the version was in the catalogue, and nobody in Astra saw the notice.

The bytes counted are the file's. The registry counts after its own rewriting,
which can add a little where a picture is linked, so a page close to the limit
is worth a look with the registry's `rewriteReadme`.

`astra-plugin check` warns an author about their own README with a constant of
its own (`CLI_SOURCE`); it is held to the number here, and the number here to
the registry's.
"""

import argparse
import pathlib
import re
import sys

#: astra-registry's `MAX_README_BYTES`. `--registry-dir` compares the two.
MAX_README_BYTES = 16 * 1024
CLI_SOURCE = "astra-plugin-cli/src/commands/author_warnings.rs"


def pages(root):
    return sorted(p.parent / "README.md" for p in root.glob("examples/*/plugin.toml")
                  if (p.parent / "README.md").is_file())


def cli_limit(root):
    source = root / CLI_SOURCE
    if not source.is_file():
        return None
    m = re.search(r"^pub const MAX_README_BYTES: usize = (\d+) \* (\d+);$",
                  source.read_text(encoding="utf-8"), re.M)
    return int(m[1]) * int(m[2]) if m else None


def registry_limit(registry):
    text = (registry / "bot/lib/assets.mjs").read_text(encoding="utf-8")
    m = re.search(r"^export const MAX_README_BYTES = (\d+) \* (\d+);$", text, re.M)
    return int(m[1]) * int(m[2]) if m else None


def problems(root, registry=None):
    found = pages(root)
    out = [] if found else ["no examples/*/README.md beside a plugin.toml: this check read nothing"]
    for page in found:
        size = len(page.read_bytes())
        if size > MAX_README_BYTES:
            out.append(f"{page.relative_to(root)} is {size} bytes and the catalogue keeps the first "
                       f"{MAX_README_BYTES}: the end of the page is not shown in Astra. Move detail "
                       "into a file beside it and link that.")
    warned_at = cli_limit(root)
    if warned_at is None:
        out.append(f"MAX_README_BYTES is not where this check reads it in {CLI_SOURCE}")
    elif warned_at != MAX_README_BYTES:
        out.append(f"the CLI warns at {warned_at} bytes of a README and this check says {MAX_README_BYTES}")
    if registry is not None:
        limit = registry_limit(registry)
        if limit is None:
            out.append("MAX_README_BYTES is not where this check reads it in the registry's bot/lib/assets.mjs")
        elif limit != MAX_README_BYTES:
            out.append(f"the registry keeps {limit} bytes of a README and this check says {MAX_README_BYTES}")
    return out


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parent.parent)
    ap.add_argument("--registry-dir", type=pathlib.Path)
    a = ap.parse_args(argv)
    bad = problems(a.root, a.registry_dir)
    for line in bad:
        print(f"::error::C41 {line}")
    if not bad:
        print(f"ok    C41 {len(pages(a.root))} example page(s) fit into {MAX_README_BYTES} bytes"
              + ("" if a.registry_dir else "; the registry's own number was not compared here"))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
