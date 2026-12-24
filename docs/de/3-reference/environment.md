> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/3-reference/environment.md) maßgeblich.

# Was Astra dem Prozess eines Plugins mitteilt

Astra startet ein Plugin mit einer sauberen Umgebung: Es reicht eine kurze Liste
von Variablen des Nutzers weiter und fügt einige eigene hinzu. Eine Variable, die
auf keiner der beiden Listen steht, ist nicht da, egal was der Nutzer gesetzt hat.

## Wo das Plugin läuft

Seit Astra 0.2.9 kann ein Plugin erkennen, welches Astra es gestartet hat.

| Variable | Werte |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` oder `steam`: woher dieses Astra stammt |
| `ASTRA_EDITION` | `intl` (minice.ai) oder `ru` (knice.tech) |

**Lass ein Kaufangebot weg, wo `ASTRA_DISTRIBUTION` gleich `steam` ist,** und ebenso
den Link zu einer Seite, die es verkauft. Der Rest des Plugins kann bleiben.

Fehlt die Variable, ist es ein älteres Astra. Ein unbekannter Wert ist ein Ort, auf
den du dich nicht vorbereitet hast: Das Plugin sollte trotzdem starten.

<!-- doctest: python-plugin -->
```python
import os

# Das Abo nur dort anbieten, wo es verkauft werden darf.
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

## Was Astra außerdem setzt

| Variable | Bedeutung |
|---|---|
| `ASTRA_PLUGIN_DIR` | der Ordner, in dem das Plugin installiert ist; zugleich sein Arbeitsverzeichnis |
| `ASTRA_PLUGIN_CAPABILITIES` | die Capabilities aus `plugin.toml`, so wie Astra sie gelesen hat |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | immer `require`: Lehne einen Aufruf ohne das Token des Plugins ab. Die SDKs tun das für dich |

Ein Python-Plugin bekommt außerdem `PYTHONUNBUFFERED=1` und `PYTHONIOENCODING=utf-8`.

## Was vom Nutzer weitergereicht wird

**Überall:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux und macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

Alles andere wird verworfen. `ASTRA_PLUGIN_LOG_LEVEL`, das das Rust-SDK liest, hilft
deshalb nur, wenn du das Plugin selbst startest; ein von Astra gestartetes Plugin
hört auf `RUST_LOG`. Einstellungen und Geheimnisse gehören in die
[Einstellungen des Plugins](config-fields.md), nicht in die Umgebung.
