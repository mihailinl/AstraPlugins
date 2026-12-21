#!/usr/bin/env python3
"""install.sh and install.ps1 against a fixture release served on localhost.

    python3 tools/test_install.py        # what the `couplings` job runs

The ps1 cases run where `pwsh` is installed (GitHub's Ubuntu runners have it)
and are reported as skipped where it is not.
"""
import functools
import hashlib
import http.server
import io
import json
import os
import pathlib
import shutil
import subprocess
import tarfile
import tempfile
import threading
import unittest
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
PWSH = shutil.which("pwsh")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def guess_type(self, path):
        return "application/json" if "page" in str(path) else "application/octet-stream"


def tar_gz(name: str, version: str) -> bytes:
    body = f"#!/bin/sh\necho astra-plugin {version}\n".encode()
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        info = tarfile.TarInfo(f"{name}/astra-plugin")
        info.size, info.mode = len(body), 0o755
        tar.addfile(info, io.BytesIO(body))
    return buf.getvalue()


def zipped(name: str, version: str) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        z.writestr(f"{name}/astra-plugin.exe", f"windows {version}")
    return buf.getvalue()


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = pathlib.Path(tempfile.mkdtemp())
        self.site = self.tmp / "site"
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.site.mkdir()
        server = http.server.ThreadingHTTPServer(
            ("127.0.0.1", 0), functools.partial(Quiet, directory=str(self.site)))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{server.server_address[1]}"
        self.addCleanup(shutil.rmtree, self.tmp)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        # The highest number that is not the CLI's, a prerelease, and a
        # version that sorts wrong as text: none of them is the answer.
        self.releases(["weather-v9.0.0", "cli-v0.9.0", "cli-v0.11.0-rc.1"],
                      ["cli-v0.10.0", "plugin-release/v1"])
        for version in ("0.9.0", "0.10.0"):
            self.publish(version)

    def releases(self, *pages, drafts=(), prereleases=()):
        for n, tags in enumerate([*pages, []], 1):
            (self.site / f"page{n}").write_text(json.dumps(
                [{"tag_name": t, "draft": t in drafts,
                  "prerelease": "-rc" in t or t in prereleases} for t in tags], indent=2))

    def publish(self, version, sums=None):
        out = self.site / f"cli-v{version}"
        out.mkdir(exist_ok=True)
        assets = {}
        for target, make, ext in (("linux-x64-musl", tar_gz, "tar.gz"),
                                  ("macos-arm64", tar_gz, "tar.gz"),
                                  ("windows-x64", zipped, "zip")):
            name = f"astra-plugin-{version}-{target}"
            assets[f"{name}.{ext}"] = make(name, version)
        for name, data in assets.items():
            (out / name).write_bytes(data)
        lines = "".join(f"{hashlib.sha256(d).hexdigest()}  {n}\n" for n, d in assets.items())
        (out / "SHA256SUMS.txt").write_text(lines if sums is None else sums(lines))

    def env(self, **extra):
        env = {k: v for k, v in os.environ.items() if not k.startswith("ASTRA_")}
        env.update(HOME=str(self.home), NO_PROXY="*", no_proxy="*",
                   ASTRA_INSTALL_API=f"{self.url}/page", ASTRA_INSTALL_DOWNLOADS=self.url)
        env.update(extra)
        return env


class Sh(Fixture):
    def install(self, system="Linux", machine="x86_64", script=None, arm64="", **env):
        fake = self.tmp / "fake-bin"
        fake.mkdir(exist_ok=True)
        # `hw.optional.arm64`: 1 on Apple Silicon, whatever the shell runs as.
        (fake / "sysctl").write_text(f"#!/bin/sh\necho {arm64}\n")
        (fake / "sysctl").chmod(0o755)
        (fake / "uname").write_text(
            f'#!/bin/sh\ncase "$1" in -s) echo {system};; -m) echo {machine};; esac\n')
        (fake / "uname").chmod(0o755)
        env = self.env(**env)
        env["PATH"] = f"{fake}{os.pathsep}{env['PATH']}"
        return subprocess.run(["sh"], input=script or (ROOT / "install.sh").read_text(),
                              capture_output=True, text=True, env=env, cwd=self.tmp)

    @property
    def binary(self):
        return self.home / ".local/bin/astra-plugin"

    def installed(self):
        return subprocess.run([str(self.binary)], capture_output=True, text=True).stdout.strip()

    def test_the_highest_stable_cli_release_is_installed(self):
        for system, machine in (("Linux", "x86_64"), ("Darwin", "arm64")):
            done = self.install(system, machine)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(self.installed(), "astra-plugin 0.10.0")
            self.assertIn("is not on your PATH", done.stdout)

    def test_a_release_marked_prerelease_or_draft_is_passed_over(self):
        self.releases(["cli-v0.12.0", "cli-v0.11.0", "cli-v0.10.0", "cli-v0.9.0"],
                      prereleases={"cli-v0.12.0"}, drafts={"cli-v0.11.0"})
        done = self.install()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.installed(), "astra-plugin 0.10.0")

    def test_a_rosetta_shell_gets_the_arm64_build(self):
        done = self.install("Darwin", "x86_64", arm64="1")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.installed(), "astra-plugin 0.10.0")
        self.binary.unlink()
        done = self.install("Darwin", "x86_64")
        self.assertIn("cargo install astra-plugin-cli --locked", done.stderr)
        self.assertFalse(self.binary.exists())

    def test_the_version_can_be_chosen(self):
        for asked in ("0.9.0", "cli-v0.9.0"):
            done = self.install(ASTRA_PLUGIN_VERSION=asked)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(self.installed(), "astra-plugin 0.9.0")

    def test_a_checksum_mismatch_installs_nothing(self):
        self.publish("0.10.0", sums=lambda s: "".join("0" * 64 + l[64:] for l in s.splitlines(True)))
        done = self.install()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("checksum mismatch", done.stderr)
        self.assertFalse(self.binary.exists())

    def test_an_archive_with_no_checksum_line_installs_nothing(self):
        self.publish("0.10.0", sums=lambda s: "")
        done = self.install()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("lists no astra-plugin-0.10.0-linux-x64-musl.tar.gz", done.stderr)
        self.assertFalse(self.binary.exists())

    def test_an_unsupported_platform_is_told_the_cargo_line(self):
        done = self.install("Linux", "aarch64")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("cargo install astra-plugin-cli --locked", done.stderr)

    def test_a_truncated_download_runs_nothing(self):
        text = (ROOT / "install.sh").read_text()
        self.assertTrue(text.endswith('\nmain "$@"\n'))
        for end in range(len(text) // 7, len(text) - len('main "$@"\n'), len(text) // 7):
            self.install(script=text[:end])
            self.assertFalse(self.binary.exists(), f"cut at {end}")


@unittest.skipUnless(PWSH, "pwsh is not installed")
class Ps1(Fixture):
    def install(self, **env):
        env = self.env(OS="Windows_NT", LOCALAPPDATA=str(self.home), **env)
        return subprocess.run([PWSH, "-NoProfile", "-NonInteractive", "-File", str(ROOT / "install.ps1")],
                              capture_output=True, text=True, env=env, cwd=self.tmp)

    @property
    def binary(self):
        return self.home / "Programs/astra-plugin/astra-plugin.exe"

    def test_the_highest_stable_cli_release_is_installed(self):
        done = self.install()
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(self.binary.read_text(), "windows 0.10.0")

    def test_a_checksum_mismatch_installs_nothing(self):
        self.publish("0.10.0", sums=lambda s: "".join("0" * 64 + l[64:] for l in s.splitlines(True)))
        done = self.install()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("checksum mismatch", done.stdout + done.stderr)
        self.assertFalse(self.binary.exists())


if __name__ == "__main__":
    unittest.main()
