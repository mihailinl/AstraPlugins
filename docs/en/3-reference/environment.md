# What Astra tells a plugin's process

Astra starts a plugin with a clean environment: it passes on a short list of the
user's own variables and adds a few of its own. A variable that is on neither list
is not there, whatever the user has set.

## Where the plugin runs

Since Astra 0.2.9 a plugin can tell which Astra started it.

| Variable | Values |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` or `steam`: where this Astra came from |
| `ASTRA_EDITION` | `intl` (minice.ai) or `ru` (knice.tech) |

**Leave out an offer to buy where `ASTRA_DISTRIBUTION` is `steam`,** and the link to
a page that sells it. The rest of the plugin can stay the same.

Treat a missing variable as an older Astra, and a value you do not know as a place
you have not prepared for: the plugin should still start.

<!-- doctest: python-plugin -->
```python
import os

# Offer the subscription only where it may be sold.
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

<!-- doctest: ts-plugin -->
```ts
// Offer the subscription only where it may be sold.
export const maySell = (process.env.ASTRA_DISTRIBUTION ?? "website") !== "steam";
```

## What else Astra sets

| Variable | Meaning |
|---|---|
| `ASTRA_PLUGIN_DIR` | the folder the plugin is installed in, which is also its working directory |
| `ASTRA_PLUGIN_CAPABILITIES` | the capabilities from `plugin.toml`, as Astra read them |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | always `require`: refuse a call that arrives without the plugin's token. The SDKs do this for you |

A Python plugin also gets `PYTHONUNBUFFERED=1` and `PYTHONIOENCODING=utf-8`.

## Keep what must survive outside the plugin's folder

**An update replaces the plugin's folder**, and removing the plugin deletes it.
Astra carries over the plugin's settings and nothing else: a sign-in, a history or a
database you saved there is gone after the next update. The same goes for a file you
write with a relative path, because the plugin runs in that folder.

Keep such data in a folder of your own among the user's data:

<!-- doctest: python-plugin -->
```python
import os
import sys
from pathlib import Path


def data_dir(plugin_id: str) -> Path:
    if sys.platform == "win32":
        base = Path(os.environ["APPDATA"])
    elif sys.platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    else:
        base = Path.home() / ".local" / "share"
    folder = base / plugin_id
    folder.mkdir(parents=True, exist_ok=True)
    return folder
```

No `XDG_DATA_HOME` is passed on, so on Linux build the path from `HOME`.

## What is passed on from the user

**Everywhere:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux and macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

Anything else is dropped. `ASTRA_PLUGIN_LOG_LEVEL`, which the Rust SDK reads, is
therefore only useful when you start the plugin yourself; a plugin started by Astra
listens to `RUST_LOG`. Settings and secrets belong in
[the plugin's settings](config-fields.md), not in the environment.
