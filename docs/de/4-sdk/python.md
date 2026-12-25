> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../../en/4-sdk/python.md) maßgeblich.

# Das Python-SDK

`astra-plugin-sdk` auf PyPI. `Plugin` ableiten, Methoden dekorieren,
starten.

<!-- doctest: illustrative reason="a requirements.txt fragment; the scaffold that contains it is what the python-plugin blocks below are executed against" -->
```
astra-plugin-sdk>=0.6,<0.7
grpcio>=1.60.0
grpcio-tools>=1.60.0
protobuf>=4.25.0
```

Ein Python-Plugin wird als **`noarch`** verpackt: ein Bundle für jede
Plattform. Sein `[entry]` ist `command = "python"`,
`args = ["-m", "src.plugin"]`, `runtimes = ["python"]`.

## Die Form eines Plugins

<!-- doctest: python-plugin -->
```python
"""Timer — an Astra plugin."""

from astra_plugin_sdk import BadArguments, Plugin, TriggerTypeDef, tool


class Timer(Plugin):
    """Start countdowns from chat."""

    @tool("Start a countdown. Use it when the user asks to be reminded in N minutes.")
    async def start_timer(self, minutes: int, label: str = "") -> str:
        # The signature IS the schema. `minutes` is required because it has no
        # default; `label` is optional because it has one; the type hints become
        # the JSON types the model is shown.
        if minutes <= 0:
            raise BadArguments("give me at least a minute")
        await self.log_info(f"timer for {minutes}m")
        await self.fire_trigger("timer_started", {"minutes": minutes, "label": label})
        return f"timer set for {minutes} minutes"

    async def get_trigger_types(self) -> list[TriggerTypeDef]:
        return [TriggerTypeDef(type="timer_started", label="Timer started")]


if __name__ == "__main__":
    Timer().run()


# ── tests ─────────────────────────────────────────────────────────────────────
# Plain `def test_*` functions: the harness is synchronous on purpose, so a
# plugin's test suite needs no pytest-asyncio, no event-loop fixture and no
# "coroutine was never awaited" to decode.

def test_it_starts_a_timer():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=5)
        assert result.unwrap() == "timer set for 5 minutes"

        fired = h.host.fired_triggers("timer_started")
        assert len(fired) == 1
        assert fired[0].payload["minutes"] == 5


def test_zero_minutes_is_a_bad_argument():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=0)
        assert not result.success
        assert result.code == "BAD_ARGUMENTS", result.code


def test_the_tool_is_registered_under_the_name_the_daemon_uses():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        assert h.tool_names() == ["start_timer"]
        h.assert_schema_accepts("start_timer", "minutes", "label")
```

## Decorators

| | |
|---|---|
| `@tool("description")` | Eine Funktion, die das Modell aufrufen darf. Parameter werden zum Schema |
| `@action("label", icon_svg="…")` | Ein Schritt im Befehlseditor, und das Glyph, das er dort trägt |
| `@trigger("label", icon_svg="…")` | Ein Trigger-Typ, und sein Glyph |
| `@ui_call` | Eine Methode, die das eigene UI-iframe des Plugins aufrufen darf |
| `@ui_page` · `@ui_slot` · `@ui_effect` · `@ui_overlay` · `@ui_inject` | **Klassen**-Decorators. Registrieren eine UI-Contribution, ausgeliefert aus dem `ui/`-Verzeichnis des Bundles oder von einer URL, die das Plugin bedient |
| `Field(...)` | Verfeinert das Schema eines Parameters — Beschreibung, Bereich, Enum |

**Das Glyph, das ein Schritt trägt.** `icon_svg` an `@action` oder `@trigger`
ist das, was auf der Arbeitsfläche, in der Palette und in der
Konfigurationskopfzeile des Schritts zu sehen ist. Übergeben Sie vollständiges
SVG-Markup, keine Pfadzeichenkette: Geben Sie ihm eine `viewBox` und kein
`width`/`height` (Astra bestimmt die Größe, und diese drei Flächen sind nicht
gleich groß) und zeichnen Sie mit `currentColor`, damit es der Einfärbung folgt,
die jede Fläche ihren Symbolen gibt. Das Markup wird vor dem Rendern bereinigt —
Skripte, Ereignis-Handler und externe Verweise werden entfernt statt abgelehnt
—, halten Sie es also bei einer einfachen Strichzeichnung. Lassen Sie es weg,
und der Schritt wird trotzdem gezeichnet: Er fällt auf das eigene Symbol Ihres
Plugins zurück und dann auf eine allgemeine Plugin-Markierung.

Alles andere ist ein Override auf `Plugin`: `tts_synthesize`,
`tts_list_voices`, `tts_config_fields`, `stt_transcribe`,
`stt_transcribe_stream`, `stt_get_languages`,
`stt_load` / `stt_unload` / `stt_load_state`, `ai_complete`,
`get_action_types`, `execute_action`, `get_trigger_types`,
`get_ui_contributions`, `handle_ui_call`, `on_config_changed`,
`on_language_changed`, `on_active_triggers`, `on_shutdown`, `health_check`.

## Astra ansprechen

Komfortmethoden auf `Plugin` — `self.log_info`, `self.log_warn`,
`self.log_error`, `self.fire_trigger(type, payload_dict)`,
`self.push_to_ui(event, payload_dict)` — und alles andere auf `self.host`:

| `self.host.…` | Permission |
|---|---|
| `log(level, message)` · `get_config()` · `get_daemon_info()` | keine |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope="session")` | `set_variable` |
| `subscribe_events(types, exclude_source_id="")` | `subscribe_events` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(text, …)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`get_daemon_info()` liefert die `PluginDaemonInfoResponse` des Daemons: `version`,
`state`, `grpc_port`, `language` und `core_state`. **`state` ist der Daemon-Prozess und
immer `"running"`; der Zustand des Sprachkerns ist `core_state`** — `"listening"`,
solange das Mikrofon an ist und wartet, nicht `"ready"`. Es ist leer, solange das
Plugin `state_changed` nicht in den `types` von `subscribe_events` erhalten hat, und
leer, solange Astra gesperrt ist; `""` heißt also „nicht gesagt“, nie „gestoppt“. `core_state` gibt es ab Astra 0.2.9; auf 0.2.8 fehlt das Feld und liest sich als `""`.

**Ein Event-Stream beginnt mit einer Momentaufnahme, nicht mit Stille.** **Ab Astra 0.2.9; auf 0.2.8 beginnt der Stream still — warte auf Events.** Führe deine
Typen in `subscribed_events()` auf, und das SDK abonniert und verbindet für dich neu.
Jede Subscription — die erste und jeder Reconnect — beginnt mit `lock_state_changed`
(`locked`, `passcode_set`), dann einem `state_changed`, dessen `previous` **gleich**
`current` ist: dem Zustand des Sprachkerns jetzt. Beide bestehen dieselben Filter wie
ein Live-Event, brauchen also jeweils ihren Namen in `types`, und solange Astra
gesperrt ist, kommt nur das Sperr-Event. `on_state_changed(event)` läuft deshalb beim
Start einmal mit einem Zustand, der *kein Übergang* ist — prüfe
`event["previous"] != event["current"]`, bevor du ihn als einen behandelst —, und
`lock_state_changed`, das keinen typisierten Hook hat, erreicht `on_event`.
[Permissions](../3-reference/permissions.md#argumente) hat den Rest.

> **`DaemonClient` funktioniert heute für kein Plugin.** Der Daemon
> registriert jedes Plugin als `ClientType::PluginClient`, und sein
> Auth-Interceptor lehnt diese Identität auf jedem Pfad außerhalb von
> `/astra.PluginHostService/` mit
> `permission_denied("plugin session tokens are scoped to PluginHostService")`
> ab — `client = true` ändert daran nichts. Also scheitern
> `submit_user_message`, `subscribe_chat_events`, `speak` und
> `get_settings` alle zur Laufzeit. Die Daemon-seitige Hälfte ist ungebaut,
> nicht kaputt.
>
> **`host.send_chat_message` ist der einzige funktionierende Weg, einen
> AI-Turn auszulösen.**

Für wenn die Daemon-Seite ankommt: Es ist **`submit_user_message`**, nicht
`send_message`, auf dem `DaemonClient`. Der vollständige Client wird an
`on_daemon_client_ready(client)` übergeben, und nur an Plugins, die
`client = true` deklarieren und `True` von `is_client()` zurückgeben.

## Dateien, die ein Update überstehen

Ein Update ersetzt den Ordner des Plugins, und der ist zugleich sein Arbeitsverzeichnis.
Eine Anmeldung, ein Verlauf oder eine Datenbank darin ist mit der nächsten Version weg.
Lege solche Dateien in `self.data_dir()` ab: Der Ordner ist vorhanden, gehört nur diesem
Plugin, und Updates lassen ihn in Ruhe.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tests/test_data_dir.py." -->
```python
(self.data_dir() / "history.json").write_text(json.dumps(history))
```

Astra nennt den Ordner in `ASTRA_PLUGIN_DATA_DIR`. Ein älteres Astra nennt keinen; dann
ist es `astra-plugin-data/<Plugin-ID>` in den lokalen Daten des Benutzers, und was dort
liegt, zieht um, sobald Astra einen nennt. Wird das Plugin entfernt, kann der Ordner
gelöscht werden. Ein Dokument, um das jemand gebeten hat, gehört deshalb dorthin, wo die
Person es haben will. Im Test beginnt `testing.Harness` mit einem leeren Ordner.

## Wohin die Ausgabe eines ausgelösten Triggers geht

Ein Trigger, den Sie während der Bearbeitung eines Aufrufs von Astra auslösen,
wird diesem Aufruf zugeordnet. Alles, was er bewirkt — ein Befehlslauf, eine
gesprochene Zeile, eine Chat-Nachricht — landet damit in genau dem Gespräch, das
die Person gerade vor sich hat. **Sie schreiben dafür nichts.** Das SDK trägt
eine undurchsichtige Lease vom eingehenden Aufruf bis zum ausgehenden
`FireTrigger` für Sie:

<!-- doctest: illustrative reason="a method fragment, not a plugin: it needs the enclosing `class(Plugin)` the python-plugin block at the top of this page already executes. The behaviour it claims is executed by tests/test_causality.py, which drives a real plugin over a real socket." -->
```python
@tool("Roll dice")
async def roll_dice(self, count: int = 1):
    results = self.roll(count)
    await self.fire_trigger("on_roll_value", {"value": results[0]})  # attributed
    return f"rolled {results}"
```

Ein Trigger, der von irgendwo sonst ausgelöst wird, ist ein **Wurzelereignis**:
Der Daemon legt ihn im eigenen Automatisierungsstrang dieses Plugins ab, statt
ein Gespräch zu erraten. Das gilt für eine Hintergrundaufgabe, die bei
`on_start` gestartet wurde, für einen Timer, für einen Rückruf aus einer
C-Erweiterung und für alles auf einem selbst erzeugten Thread. Das ist die
richtige Antwort, keine abgeschwächte — das falsche Gespräch ist schlimmer als
gar keines.

Der Mechanismus ist eine `contextvars.ContextVar`, folgt also `await`,
`asyncio.create_task` und `asyncio.gather`. **`loop.run_in_executor` kopiert den
Kontext nicht**, sodass an einen Thread-Pool übergebene Arbeit die Zuordnung
verliert:

<!-- doctest: illustrative reason="three lines out of the middle of a coroutine; there is no `loop` or `work` here to bind. The workaround is executed by test_a_context_copied_across_the_executor_carries_the_cause, so this cannot become a rumour." -->
```python
loop = asyncio.get_running_loop()
ctx = contextvars.copy_context()
await loop.run_in_executor(None, lambda: ctx.run(work))   # keeps it
```

Lösen Sie dort aus, wo Sie in der Koroutine sind; kopieren Sie den Kontext
hinüber, wo Sie es nicht können.

Ihre eigenen Tests können all das prüfen: `FiredTrigger.caused_by` ist `None`
für ein Wurzelereignis, und `WireHarness.lease("...")` stellt einen Aufruf so
aus, wie der Daemon es tun wird.

## Fehler

Wirf sie; das SDK bildet sie auf dieselben Wire-Codes ab wie die beiden
anderen SDKs.

`BadArguments` · `NotFound` · `NotConfigured` · `Unauthorized` ·
`RateLimited` · `Unavailable` · `Timeout` · `InternalError`, alle
Unterklassen von `PluginError`, mit `ErrorCode` als Enum. Siehe
[`reference/errors.md`](../reference/errors.md).

## Capability-Typen sind Dataclasses

`ToolDef`, `VoiceInfo`, `AiModelInfo`, `FieldDef`, `DropdownOption`,
`FieldCondition`, `ActionTypeDef`, `TriggerTypeDef`, `UiContribution`.

Ein rohes `dict` zurückzugeben, wo eine Dataclass erwartet wird,
funktioniert weiterhin und gibt eine `DeprecationWarning` aus: als veraltet
markiert in 0.5.0, entfernbar ab 0.7.0. In CI absichern mit
`python -W error::DeprecationWarning`.

## Testen

| | |
|---|---|
| `testing.Harness` | Das Plugin in diesem Prozess, über den echten Capability-Servicer |
| `testing.WireHarness` | Das Plugin als Prozess, über gRPC |
| `testing.RecordingHost` | Was dein Plugin Astra mitgeteilt hat: `fired_triggers()`, `logs()`, `variables()`, `ui_pushes()`, `chat_messages()`, plus `fail_next` / `fail_always` |
| pytest-Fixtures | `astra_harness` und `astra_wire`, falls du pytest benutzt |

`h.call_tool("name", **args)` nimmt den Tool-Namen **positional** — das `/`
in der Signatur ist tragend, weil ein Tool, dessen eigener Parameter
`name` heißt, sonst nicht aufrufbar wäre.

Der Harness ruft den echten Servicer auf, deckt also ab, was der direkte
Aufruf der Methode nicht abdeckt: dass das Tool unter dem Namen registriert
ist, den der Daemon verwenden wird, dass sein Schema parst, dass Argumente
`json.dumps` → `json.loads` überstehen, dass sich der Rückgabewert
serialisieren lässt, und dass ein geworfener Fehler zu dem Code wird, nach
dem der Daemon handelt.

## Was dieses SDK noch nicht kann

- **`DaemonClient` ist funktionsunfähig.** Der Daemon begrenzt das
  Session-Token jedes Plugins auf `PluginHostService`, sodass jeder
  Daemon-seitige Dienst mit `permission_denied` antwortet — `client = true`
  Plugins eingeschlossen. Benutze `host.send_chat_message`.
- **Kein eigenes `stdout`.** Das SDK konfiguriert stdout auf
  zeilenweise Pufferung um, weil der Supervisor des Daemons es liest, um
  zu erfahren, dass das Plugin lebt; Block-Pufferung ließ den Supervisor
  den Prozess beim Start-Timeout abräumen. Benutze die Logging-Bridge
  (`install_logging_bridge`) statt `print`.
- **Der Start ist langsamer als bei den anderen beiden** — Interpreter plus
  `grpcio`-Import. Das Budget des Daemons beträgt 20 s bis zur ersten
  Ausgabezeile, was großzügig ist, aber ein Plugin, das im Modulbereich
  einen großen ML-Stack importiert, kann es verpassen. Importiere träge
  (lazy), im jeweils benötigten Hook.
- **`tts_synthesize_stream` ist gebunden und ungeroutet** — keine
  Aufrufstelle im Daemon.
- **Das Python-SDK ist auf PyPI**, und das Pinning des Scaffolds oben auf
  dieser Seite löst sich in einem frischen Projekt von dort auf. Welche Version
  PyPI ausliefert, steht im
  [Publication state](../../../README.md#publication-state) des README, den CI
  gegen `https://pypi.org/pypi/astra-plugin-sdk/json` prüft. Lockere das
  Pinning nie unter 0.5.0: das ist das erste Release, das den
  `x-session-token` anhängt, den der Daemon bei jedem Host-RPC außer
  `Register` verlangt, und alles Ältere antwortet bei jeder Log-Zeile und
  jedem Host-Aufruf mit `unauthenticated`.

## Siehe auch

[Hook-Tabelle für Python](../hooks/python.md) ·
[Parität](../reference/parity.md) · [Fehler](../reference/errors.md) ·
[Versionierung](../versioning.md)
</content>
