# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""The folder for what a plugin saves: :meth:`astra_plugin_sdk.Plugin.data_dir`.

An update replaces the plugin's own folder, which is also its working
directory, so a sign-in or a history written there is gone with the next
version. Astra names a folder that updates leave alone in
``ASTRA_PLUGIN_DATA_DIR``. An Astra that predates it names none, and then the
folder is ``astra-plugin-data/<plugin id>`` among the user's local data:

* Windows: ``%LOCALAPPDATA%\\astra-plugin-data\\<id>``
* macOS: ``~/Library/Application Support/astra-plugin-data/<id>``
* Linux: ``~/.local/share/astra-plugin-data/<id>`` (Astra passes no
  ``XDG_DATA_HOME`` on)

What was saved in that place moves over on the first start under an Astra that
names a folder. All three SDKs do the same, with the same paths.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

#: Environment variable naming the folder Astra keeps for this plugin.
PLUGIN_DATA_DIR_ENV = "ASTRA_PLUGIN_DATA_DIR"


def resolve(plugin_id: str) -> Path:
    """The folder, there and ready to be written to."""
    named = os.environ.get(PLUGIN_DATA_DIR_ENV, "")
    if not os.path.isabs(named):
        own = _own_place(plugin_id)
        make(own)
        return own
    given = Path(named)
    make(given)
    try:
        own = _own_place(plugin_id)
    except (ValueError, RuntimeError):  # no such name, no home: nothing was saved there
        return given
    return given if own == given else _move_over(own, given)


def _move_over(own: Path, given: Path) -> Path:
    """Bring what was saved in `own` to `given`, and say which of the two to use.

    The whole folder in one rename, so there is never half of it in each. Only
    into an empty one: files already in `given` are the newer ones. If it cannot
    be moved (another disk, a file held open on Windows), the plugin goes on
    with the folder that has its data, and the next start tries again.
    """
    if _is_empty(own) or not _is_empty(given):
        return given
    try:
        given.rmdir()
        own.rename(given)
    except OSError:
        make(given)  # the empty folder goes back: Astra made it
        return own
    return given


def _is_empty(folder: Path) -> bool:
    """Nothing in it, or not there."""
    try:
        with os.scandir(folder) as entries:
            return next(entries, None) is None
    except OSError:
        return True


def make(folder: Path) -> None:
    """Create `folder` if it is missing, for this user alone."""
    if not folder.is_dir():
        folder.parent.mkdir(parents=True, exist_ok=True)
        folder.mkdir(mode=0o700, exist_ok=True)


def _own_place(plugin_id: str) -> Path:
    if plugin_id in ("", ".", "..") or any(c in plugin_id for c in "/\\:\0"):
        raise ValueError(f"no folder can be named after the plugin id {plugin_id!r}")
    return _local_data() / "astra-plugin-data" / plugin_id


def _local_data() -> Path:
    if sys.platform == "win32":
        named = os.environ.get("LOCALAPPDATA", "")
        return Path(named) if os.path.isabs(named) else Path.home() / "AppData" / "Local"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support"
    return Path.home() / ".local" / "share"
