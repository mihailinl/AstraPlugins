# The Python SDK

`astra-plugin-sdk` on PyPI. Subclass `Plugin`, decorate methods, run it.

<!-- doctest: illustrative reason="a requirements.txt fragment; the scaffold that contains it is what the python-plugin blocks below are executed against" -->
```
astra-plugin-sdk>=0.6,<0.7
grpcio>=1.60.0
grpcio-tools>=1.60.0
protobuf>=4.25.0
```

A Python plugin packages as **`noarch`**: one bundle for every platform. Its
`[entry]` is `command = "python"`, `args = ["-m", "src.plugin"]`,
`runtimes = ["python"]`.

## The shape of a plugin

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
| `@tool("description")` | A function the model may call. Parameters become the schema |
| `@action("label", icon_svg="…")` | A step in the command editor, and the glyph it wears there |
| `@trigger("label", icon_svg="…")` | A trigger type, and its glyph |
| `@ui_call` | A method the plugin's own UI iframe may call |
| `@ui_page` · `@ui_slot` · `@ui_effect` · `@ui_overlay` · `@ui_inject` | **Class** decorators. Register a UI contribution served from the bundle's `ui/` directory or from a URL the plugin serves |
| `Field(...)` | Refine one parameter's schema — description, range, enum |

**The glyph a step wears.** `icon_svg` on `@action` or `@trigger` is what the
user sees on the canvas, in the palette and in the step's config header. Pass
whole SVG markup, not a path string: give it a `viewBox` and no `width`/`height`
(Astra sizes it, and those three surfaces are not the same size) and paint with
`currentColor`, so it follows whatever each surface tints its icons. The markup
is sanitised before it renders — scripts, event handlers and external references
are stripped rather than refused — so keep it a plain line drawing. Omit it and
the step still draws, falling back to your plugin's own icon and then to a
generic plugin mark.

**A tool that reads the person's pictures** is `@tool("…",
wants_attachments=True)` (or `ToolDef(..., wants_attachments=True)` from a
hand-written `list_tools`), and its method reads `current_attachments()` — the
pictures attached to the message being answered, as `AiImage`s, beside
`current_invocation()`. It needs the high-risk `receive_attachments`
permission, and no Astra release sends pictures yet:
[Permissions](../3-reference/permissions.md#receiving-the-pictures-the-person-attached)
has the conditions. A test sends them with `h.call_tool(name, "conv-id",
[AiImage(...)])` — `_attachments=` by keyword — and `WireHarness.call_tool`
takes the same two keywords (there `_conversation_id=None` sends no invocation
at all, where `Harness` sends one naming `""`).

Everything else is an override on `Plugin`: `tts_synthesize`, `tts_list_voices`,
`tts_config_fields`, `stt_transcribe`, `stt_transcribe_stream`,
`stt_get_languages`, `stt_load` / `stt_unload` / `stt_load_state`,
`ai_complete`, `web_search`, `image_generate`, `image_get_models`, `get_action_types`, `execute_action`, `get_trigger_types`,
`get_ui_contributions`, `handle_ui_call`, `on_config_changed`,
`on_language_changed`, `on_active_triggers`, `on_shutdown`, `health_check`.

## Calling out to Astra

Convenience methods on `Plugin` — `self.log_info`, `self.log_warn`,
`self.log_error`, `self.fire_trigger(type, payload_dict)`,
`self.push_to_ui(event, payload_dict)` — and everything else on `self.host`:

| `self.host.…` | Permission |
|---|---|
| `log(level, message)` · `get_config()` · `get_daemon_info()` | none |
| `get_ai_settings()` — the chat's provider, model and endpoint, never a key | `read_ai_settings` |
| `speak(text)` — say it aloud in Astra's voice; answers once it was said, stopped or refused | `speak` (high-risk) |
| `stop_speaking()` — stop everything this plugin asked to be said | `speak` |
| `get_user_identity()` — pseudonyms for this installation and the signed-in account | `read_user_identity` |
| `request_settings_change(changes, reason)` — ask the person to change some of Astra's settings, on a card they answer | `request_settings_change` |
| `propose_command(key, command, reason)` — offer the person a command to keep, from Astra's Workshop sheet | `propose_commands` (high-risk) |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope="session")` | `set_variable` |
| `subscribe_events(types, exclude_source_id="")` | `subscribe_events` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(text, …)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`get_daemon_info()` returns the daemon's `PluginDaemonInfoResponse`: `version`,
`state`, `grpc_port`, `language` and `core_state`. **`state` is the daemon
process and is always `"running"`; the voice core's state is `core_state`** —
`"listening"` while the microphone is on and waiting, not `"ready"`. It is empty
unless the plugin is granted `state_changed` in its `subscribe_events` `types`,
and empty while Astra is locked, so `""` means "not told", never "stopped". `core_state` is from Astra 0.2.9; on 0.2.8 the field is absent and reads as `""`.

**An event stream opens with a snapshot, not with silence.** **From Astra 0.2.9; on 0.2.8 the stream starts silent — wait for events.** List your types in
`subscribed_events()` and the SDK subscribes and reconnects for you. Every
subscription — the first, and each reconnect — begins with `lock_state_changed`
(`locked`, `passcode_set`), then a `state_changed` whose `previous` **equals**
`current`: the voice core's state right now. Both pass the filters a live event
passes, so each needs its name in `types`, and while Astra is locked only the
lock event arrives. So `on_state_changed(event)` runs once at start with a state
that is *not a transition* — check `event["previous"] != event["current"]`
before treating it as one — and `lock_state_changed`, which has no typed hook,
reaches `on_event`. [Permissions](../3-reference/permissions.md#arguments) has
the rest.

`speak` returns the daemon's `PluginSpeakResponse`. Its `outcome` is
`PLUGIN_SPEECH_OUTCOME_SPOKEN`, `…_STOPPED` (silence was asked for — **not an
error**; do not say it again unasked) or `…_NOT_SPOKEN`, whose `error` is the
same `PluginError` a chat chunk's `error_detail` carries — `code`, `message`,
and `retry_after_ms` with `PLUGIN_ERROR_RATE_LIMITED`. It needs an account that
opens Astra and the person's reply voice on, and the daemon refuses a text over
`limits.SPEAK_TEXT_MAX_CHARS` (300) characters rather than cut it.
[Permissions](../3-reference/permissions.md#speaking-in-astras-voice) has the
whole table. In a test, `RecordingHost.speak_response` and `.user_identity`
stage the answers and `spoken()` lists what your plugin asked to say.

`request_settings_change({"ai.model": "gpt-4.1"}, "why")` — a dict, or
`(path, value)` pairs, each value any JSON value — asks the person to change
settings the assistant itself may change (never `ai.system_prompt`), on a card that
shows each setting, whole, as it is and as it would be, and your reason; all of them change, or none. It returns
the daemon's `PluginSettingsChangeResponse`: `outcome` is
`PLUGIN_SETTINGS_CHANGE_OUTCOME_APPLIED`, `…_UNCHANGED` (nobody was asked),
`…_DECLINED` (**do not ask again unasked**), `…_TIMED_OUT`, or `…_REFUSED` with
`code` (`rate_limited`, `busy`, `not_assistant_editable`, …), `refused_path` and
`error.retry_after_ms`. **The call lasts until the person answers; there is
no timeout** — the card also ends when your plugin stops or disconnects, the
account changes or Astra stops — and the SDK puts no deadline on it, so never
await it on a path that must answer quickly. A value JSON cannot hold
(`NaN`) raises before anything is sent; nothing else is checked client-side — at
most `limits.SETTINGS_CHANGE_MAX_CHANGES` (8) changes and a reason of
`limits.SETTINGS_CHANGE_REASON_MAX_CHARS` (140) characters, and the daemon refuses
more. **No Astra release answers it yet**: an Astra built without the
`plugin-requests` feature answers `…_REFUSED` / `not_compiled`, and one older
than 2026-11-13 — every release today — fails the call with `UNIMPLEMENTED`, an
error, not an outcome.
[Permissions](../3-reference/permissions.md#asking-the-person-to-change-a-setting)
has the whole contract. In a test, `RecordingHost.settings_change_response`
stages the answer and `settings_change_requests()` lists what was asked for.

`propose_command("morning", command, "why")` offers the person one portable
command to keep under your plugin's own `key` (1-64 of `a-z A-Z 0-9 . _ -`; the
same key again updates the same command). They keep it only from Astra's
Workshop sheet, which shows every trigger and step. The command may use Astra's
built-in actions and triggers — a shell command, key presses, file operations —
and your plugin's own, never another plugin's (`foreign_plugin`); once kept, it runs on its own triggers, but never at the person's own full trust: Astra asks the person before each dangerous action it takes (a shell command, say), and its AI steps are not trusted automation. `command` is a
dict, or a str that is already its JSON; build the command in Astra, export it,
ship the `.astra` file, and split it with `commands_from_astra_file(text)` (from
`astra_plugin_sdk`) — each command comes back as a dict without the members that
belong to one installation (`id`, `enabled`, the folder, the provenance); a file
of another shape raises `ValueError`. It returns the daemon's
`PluginProposeCommandResponse`: `outcome` is
`PLUGIN_PROPOSE_COMMAND_OUTCOME_SAVED` (with `enabled`: whether the command is
on after it was kept), `…_UNCHANGED` (what is kept under the key came from this
very offer, also after the person edited it; nobody was asked), `…_DECLINED`
(record it; **do not offer it again unasked**), `…_TIMED_OUT`, or `…_REFUSED`
with `code` (`foreign_plugin`, `invalid_command`, `rate_limited`, `stopped`, …) and
`error.retry_after_ms`. **The call lasts until the person answers; there is no
timeout** — the card also ends when your plugin stops or disconnects, the account
changes, Astra stops or a newer offer from your plugin replaces it — and the SDK
puts no deadline on it. A newer offer replaces the one that is waiting, and the
replaced call answers `REFUSED` with `stopped`. A dict JSON cannot hold (`NaN`) raises
before anything is sent; nothing else is checked client-side — at most
`limits.PROPOSE_COMMAND_MAX_BYTES` (1 MiB) of JSON and a reason of
`limits.PROPOSE_COMMAND_REASON_MAX_CHARS` (140) characters, and the daemon
refuses more. **No Astra release answers it yet**: an Astra built without the
`plugin-requests` feature answers `…_REFUSED` / `not_compiled`, and one older
than 2026-11-13 — every release today — fails the call with `UNIMPLEMENTED`, an
error, not an outcome.
[Permissions](../3-reference/permissions.md#offering-the-person-a-command) has
the whole contract. In a test, `RecordingHost.command_offer_response` stages the
answer and `command_offers()` lists what was offered.

> **`DaemonClient` is deprecated** (0.6.5; constructing one warns) **because it
> does not work today, for any plugin.** The daemon registers
> every plugin as `ClientType::PluginClient` and its auth interceptor rejects
> that identity on any path outside `/astra.PluginHostService/` with
> `permission_denied("plugin session tokens are scoped to PluginHostService")` —
> `client = true` changes nothing about this. So `submit_user_message`,
> `subscribe_chat_events`, `speak` and `get_settings` all fail at run time. The
> daemon-side half is unbuilt, not broken.
>
> **`host.send_chat_message` is the only working way to drive an AI turn.**

For when the daemon side lands: it is **`submit_user_message`**, not
`send_message`, on the `DaemonClient`. The full client is handed to
`on_daemon_client_ready(client)`, and only for plugins that declare
`client = true` and return `True` from `is_client()`.

## Files that survive an update

An update replaces the plugin's folder, which is also its working directory. A sign-in,
a history or a database written there is gone with the next version. Keep such files in
`self.data_dir()`: that folder exists, belongs to this plugin, and updates leave it
alone.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tests/test_data_dir.py." -->
```python
(self.data_dir() / "history.json").write_text(json.dumps(history))
```

Astra names the folder in `ASTRA_PLUGIN_DATA_DIR`. An older Astra names none; then it is
`astra-plugin-data/<plugin id>` among the user's local data, and what was saved there
moves over once Astra names one. Removing the plugin can delete the folder, so a
document the person asked for belongs where they said. In a test, `testing.Harness`
starts with an empty one.

## Where a fired trigger's output goes

A trigger you fire while handling a call from Astra is attributed to that call,
so whatever it causes — a command run, a spoken line, a chat message — lands in
the conversation that made the call. **You write nothing for this.**
The SDK carries an opaque lease from the inbound call to the outbound
`FireTrigger` for you:

<!-- doctest: illustrative reason="a method fragment, not a plugin: it needs the enclosing `class(Plugin)` the python-plugin block at the top of this page already executes. The behaviour it claims is executed by tests/test_causality.py, which drives a real plugin over a real socket." -->
```python
@tool("Roll dice")
async def roll_dice(self, count: int = 1):
    results = self.roll(count)
    await self.fire_trigger("on_roll_value", {"value": results[0]})  # attributed
    return f"rolled {results}"
```

A trigger fired from anywhere else is a **root event**: the daemon files it in
this plugin's own automation thread rather than guessing at a conversation. That
covers a background task started at `on_start`, a timer, a callback from a C
extension, and anything on a thread you made yourself. It is the correct answer,
not a degraded one — the wrong conversation is worse than none.

The mechanism is a `contextvars.ContextVar`, so it follows `await`,
`asyncio.create_task` and `asyncio.gather`. **`loop.run_in_executor` does not
copy the context**, so work handed to a thread pool loses the attribution:

<!-- doctest: illustrative reason="three lines out of the middle of a coroutine; there is no `loop` or `work` here to bind. The workaround is executed by test_a_context_copied_across_the_executor_carries_the_cause, so this cannot become a rumour." -->
```python
loop = asyncio.get_running_loop()
ctx = contextvars.copy_context()
await loop.run_in_executor(None, lambda: ctx.run(work))   # keeps it
```

Fire from the coroutine where you can; copy the context across where you cannot.

Your own tests can check any of this: `FiredTrigger.caused_by` is `None` for a
root event, and `WireHarness.lease("...")` issues a call the way the daemon
will.

## Errors

Raise them; the SDK maps them to the same wire codes as the other two SDKs.

`BadArguments` · `NotFound` · `NotConfigured` · `Unauthorized` · `RateLimited` ·
`Unavailable` · `Timeout` · `InternalError`, all subclasses of `PluginError`,
with `ErrorCode` as the enum. See [`reference/errors.md`](../reference/errors.md).

## Capability types are dataclasses

`ToolDef`, `VoiceInfo`, `AiModelInfo`, `FieldDef`, `DropdownOption`,
`FieldCondition`, `ActionTypeDef`, `TriggerTypeDef`, `UiContribution`.

**An AI provider's model list** is `ai_get_models`: Astra asks when the plugin
starts and whenever the AI page refreshes, and offers the list in its model
picker. Return an `AiModelList(models=[AiModelInfo(id, name, hints=…)],
default_model=…, provider_hints=…)` — or the `(models, default_model)` tuple the
hook has always taken. The model the person picks arrives on
`AiCompleteRequest.model`, and an empty one means `default_model`.
`AiModelHints(accepts_images=True)` sends that model the conversation's pictures
(on `AiMessage.images`, as `AiImage`s), `tool_loading="all"` puts every tool in
the request instead of Tool Search while they fit a quarter of the window and
32k tokens, and `context_window` sizes the history. `max_output_tokens` is the
most the model writes in one reply (Astra never asks for more), and
`reasoning_efforts=["low", "high"]` lists the levels the person can pick for it,
in the words `AiCompleteRequest.reasoning_effort` carries (`REASONING_EFFORTS`:
`"off"`, `"low"`, `"medium"`, `"high"`, `"max"`); a model that cannot reason lists
just `"off"`, and none listed leaves it to Astra, which decides from the model's
name. `provider_hints` covers every model without hints of its own. **Hints
change only Astra's turns on that model, and only in a daemon built with the
`plugin-provider-slots` feature.** `AiCompleteRequest.max_tokens` is the
person's own limit, else 4096. A plugin whose `ai_complete` leaves the field out
upstream when it is `0` says so by returning `True` from
`ai_max_tokens_zero_is_default()` (an `async def` is awaited; any answer but
`True` itself is read as no), and is then sent `0` — "use your provider's
default limit" — when the person set no limit, so a long reply is not cut at
4096 tokens. **Never send `0` upstream**: an OpenAI-style API answers
`max_tokens: 0` with a 400. The SDK never opts in for you. The opt-in and both
hints are new in 0.6.6 and read by no Astra release yet; an Astra that predates
them ignores them. A
request to a model that reads pictures carries up to 20 MiB of them, so the
SDK's capability server receives messages up to `limits.PLUGIN_MAX_MESSAGE_BYTES`
(64 MiB) since 0.6.5, where gRPC's default is 4 MiB.

**An image provider** (`image_provider`, since 0.6.5) overrides
`image_generate`: one picture per call, `ImageResponse.drawn(data)` or a
refusal, `ImageResponse.refuse(code, message)` — an answer, never a raise.
`image_get_models` is optional and answers an `ImageModelList` of
`ImageModelInfo(id, name, accepts_input_images=…)`; only a model marked
`accepts_input_images` is sent the pictures to edit, on
`ImageRequest.input_images`. **No Astra release asks yet** — only a daemon
built with `plugin-provider-slots`. The contract, the refusal codes and a
worked plugin: [Image provider plugins](../image-provider-plugins.md).

Returning a raw `dict` where a dataclass is expected still works and emits a
`DeprecationWarning`: deprecated in 0.5.0, removable from 0.7.0. Gate it in CI
with `python -W error::DeprecationWarning`.

## Testing

| | |
|---|---|
| `testing.Harness` | The plugin in this process, through the real capability servicer |
| `testing.WireHarness` | The plugin as a process, over gRPC |
| `testing.RecordingHost` | What your plugin told Astra: `fired_triggers()`, `logs()`, `variables()`, `ui_pushes()`, `chat_messages()`, plus `fail_next` / `fail_always` |
| pytest fixtures | `astra_harness` and `astra_wire`, if you use pytest |

`h.call_tool("name", **args)` takes the tool name **positionally** — the `/` in
the signature is load-bearing, because a tool whose own parameter is called
`name` would otherwise be uncallable.

The harness calls the real servicer, so it covers what calling the method
directly does not: that the tool is registered under the name the daemon will
use, that its schema parses, that arguments survive `json.dumps` →
`json.loads`, that the return value serialises, and that a raised error becomes
the code the daemon acts on.

## What this SDK cannot do yet

- **`DaemonClient` is non-functional.** The daemon scopes every plugin's session
  token to `PluginHostService`, so every daemon-side service answers
  `permission_denied` — `client = true` plugins included. Use
  `host.send_chat_message`.
- **No `stdout` of your own.** The SDK reconfigures stdout to line buffering
  because the daemon's supervisor reads it to learn the plugin is alive; block
  buffering made the supervisor reap the process at the start timeout. Use the
  logging bridge (`install_logging_bridge`) rather than `print`.
- **Startup is slower than the other two** — interpreter plus `grpcio` import.
  The daemon's budget is 20 s to the first line of output, which is generous,
  but a plugin that imports a large ML stack at module scope can miss it. Import
  lazily in the hook that needs it.
- **`tts_synthesize_stream` is bound and unrouted** — no daemon call site.
- **The Python SDK is on PyPI**, and the scaffold's pin at the top of this page
  resolves from it in a fresh project. Which version PyPI serves is README's
  [Publication state](../../../README.md#publication-state), which CI holds to
  `https://pypi.org/pypi/astra-plugin-sdk/json`. Never relax the pin below
  0.5.0: that is the first release that attaches the `x-session-token` the
  daemon requires on every host RPC but `Register`, and anything older answers
  `unauthenticated` on every log line and every host call.

## See also

[Hook table for Python](../hooks/python.md) ·
[parity](../reference/parity.md) · [errors](../reference/errors.md) ·
[versioning](../versioning.md)
