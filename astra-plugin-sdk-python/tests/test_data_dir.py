# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""`Plugin.data_dir()`: the folder an update of the plugin leaves alone."""

import os
import stat
import sys
import tempfile
from pathlib import Path

import pytest

from astra_plugin_sdk import Plugin, data_dir
from astra_plugin_sdk.testing import Harness


@pytest.fixture
def home(tmp_path, monkeypatch):
    """A home folder of the test's own, and an Astra that names no folder."""
    monkeypatch.setattr(Path, "home", classmethod(lambda cls: tmp_path))
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "local"))
    monkeypatch.delenv(data_dir.PLUGIN_DATA_DIR_ENV, raising=False)
    return tmp_path


def _own(home: Path) -> Path:
    base = {"win32": "local", "darwin": "Library/Application Support"}
    return home / base.get(sys.platform, ".local/share") / "astra-plugin-data" / "my-plugin"


def _plugin() -> Plugin:
    plugin = Plugin()
    plugin._astra_plugin_id = "my-plugin"  # what `_run_async` does
    return plugin


@pytest.mark.parametrize("named", [None, "", "relative/dir"])
def test_without_a_named_folder_it_is_among_the_users_data(home, monkeypatch, named):
    if named is not None:
        monkeypatch.setenv(data_dir.PLUGIN_DATA_DIR_ENV, named)
    folder = _plugin().data_dir()
    assert folder == _own(home) and folder.is_dir()
    if os.name == "posix":
        assert stat.S_IMODE(folder.stat().st_mode) == 0o700


def test_what_was_saved_before_moves_to_the_named_folder_once(home, monkeypatch):
    (_plugin().data_dir() / "state.json").write_text("chats")
    given = home / "plugin-data" / "files"
    given.mkdir(parents=True)
    monkeypatch.setenv(data_dir.PLUGIN_DATA_DIR_ENV, str(given))
    plugin = _plugin()
    assert plugin.data_dir() == plugin.data_dir() == given
    assert (given / "state.json").read_text() == "chats"
    assert not _own(home).exists()
    # The person went back to an older Astra and saved there: the named folder is the one in use.
    _own(home).mkdir(parents=True)
    (_own(home) / "state.json").write_text("older")
    assert (_plugin().data_dir() / "state.json").read_text() == "chats"
    assert (_own(home) / "state.json").read_text() == "older"


def test_what_cannot_be_moved_stays_in_use_where_it_is(home, monkeypatch):
    (_plugin().data_dir() / "state.json").write_text("chats")
    given = home / "files"
    monkeypatch.setenv(data_dir.PLUGIN_DATA_DIR_ENV, str(given))

    def another_disk(self, target):
        raise OSError(18, "Invalid cross-device link")

    monkeypatch.setattr(Path, "rename", another_disk)
    assert _plugin().data_dir() == _own(home)
    assert given.is_dir()
    monkeypatch.undo()  # the next start, when nothing holds it
    monkeypatch.setattr(Path, "home", classmethod(lambda cls: home))
    monkeypatch.setenv("LOCALAPPDATA", str(home / "local"))
    monkeypatch.setenv(data_dir.PLUGIN_DATA_DIR_ENV, str(given))
    assert (_plugin().data_dir() / "state.json").read_text() == "chats"
    assert _plugin().data_dir() == given


@pytest.mark.parametrize("plugin_id", ["", ".", "..", "../x", "a/b", r"a\b", "C:"])
def test_an_id_never_leads_out_of_the_folder(home, monkeypatch, plugin_id):
    with pytest.raises(ValueError):
        data_dir.resolve(plugin_id)
    monkeypatch.setenv(data_dir.PLUGIN_DATA_DIR_ENV, str(home / "files"))
    assert data_dir.resolve(plugin_id) == home / "files"


class _Keeper(Plugin):
    async def on_start(self):
        file = self.data_dir() / "starts"
        file.write_text((file.read_text() if file.exists() else "") + "x")


def test_a_harness_has_a_data_folder_of_its_own(home):
    with Harness(_Keeper()) as one, Harness(_Keeper()) as two:
        first, second = one.plugin.data_dir(), two.plugin.data_dir()
        assert (first / "starts").read_text() == (second / "starts").read_text() == "x"
        assert first.is_relative_to(tempfile.gettempdir())
    assert not first.exists()
    mine = home / "mine"
    for _ in range(2):
        with Harness(_Keeper()).with_data_dir(mine):
            pass
    assert (mine / "starts").read_text() == "xx"
