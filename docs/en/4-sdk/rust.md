# The Rust SDK

`astra-plugin-sdk`. One dependency, and everything the macros expand to
comes through it.

<!-- doctest: illustrative reason="a Cargo.toml fragment; the scaffold this line comes from is built by every rust-plugin block on this page" -->
```toml
[dependencies]
astra-plugin-sdk = "0.7"
```

0.6 is the first release whose `HostClient` attaches `x-session-token`. Against
0.5 and earlier the daemon answers `unauthenticated` on every host call, so do
not relax that bound.

## The shape of a plugin

<!-- doctest: rust-plugin test=1 -->
```rust
use astra_plugin_sdk::prelude::*;

#[derive(Default)]
struct Timer;

#[astra::plugin]
impl Timer {
    /// Start a countdown. Use it when the user asks to be reminded in N minutes.
    #[tool]
    async fn start_timer(&self, ctx: &PluginContext, a: Minutes) -> Result<String, ToolError> {
        if a.minutes == 0 {
            return Err(ToolError::BadArguments("give me at least a minute".into()));
        }
        ctx.host().log_info(&format!("timer for {}m", a.minutes)).await?;
        Ok(format!("timer set for {} minutes", a.minutes))
    }

    /// Runs from the command editor rather than from the model.
    #[action(label = "Cancel all timers")]
    async fn cancel_all(&self, ctx: &PluginContext) -> Result<String, ActionError> {
        ctx.host().log_info("cancelled").await?;
        Ok("cancelled".into())
    }

    /// A trigger a user can attach a command to.
    #[hook]
    async fn trigger_types(&self) -> Vec<TriggerTypeDef> {
        vec![TriggerTypeDef {
            r#type: "timer_elapsed".into(),
            label: "Timer elapsed".into(),
            ..Default::default()
        }]
    }
}

#[astra::args]
struct Minutes {
    /// How many minutes to wait
    minutes: u32,
}

astra::main!(Timer::default());

#[cfg(test)]
mod tests {
    use super::*;
    use astra_plugin_sdk::testing::Harness;

    #[tokio::test]
    async fn the_manifest_and_the_code_agree() {
        let h = Harness::new(Timer::default()).start().await.unwrap();

        assert_eq!(h.tools().await.len(), 1);
        assert_eq!(h.action_types().await.len(), 1);
        assert_eq!(h.trigger_types().await[0].r#type, "timer_elapsed");

        // The schema is derived from `Minutes`, not hand-written, so it cannot
        // disagree with what the handler parses.
        h.assert_schema_matches::<Minutes>("start_timer").await;
    }
}
```

`#[astra::plugin]` implements `PluginCapability` from the hooks it finds, and
derives the declared capability set from them — so a plugin cannot claim a
capability its code does not serve. `astra-plugin check` compares that against
`plugin.toml`.

**An AI provider** (`ai_provider`) serves `ai_complete`, and lists its models
with `ai_models`: Astra asks when the plugin starts and whenever the AI page
refreshes, and offers the list in its model picker. The model the person picks
arrives on `AiRequest::model`, and an empty one means your default. A model says
how it wants to be driven with `AiModelInfo::with_hints(AiModelHints::new()…)`:
`.accepts_images()` (the conversation's pictures then reach it, on
`AiMessage::images` as `AiImage`s), `.all_tools()` (every tool in the request
instead of Tool Search, while they fit a quarter of the window and 32k tokens),
`.with_context_window(n)` (sizes the history), `.with_max_output_tokens(n)` (the
most it writes in one reply; Astra never asks for more) and
`.with_reasoning_efforts(&[AiReasoningEffort::Low, AiReasoningEffort::High])`
(the levels the person can pick for it, in the words `AiRequest::reasoning_effort`
carries: `Off`, `Low`, `Medium`, `High`, `Max`; a model that cannot reason lists
just `Off`, and none listed leaves it to Astra, which decides from the model's
name); `ai_provider_hints` covers every model without hints of its own. **Hints
change only Astra's turns on that model, and only in a daemon built with the
`plugin-provider-slots` feature** — anywhere else the model is driven like any
other. `AiRequest::max_tokens` is the person's own limit, else 4096. A plugin
whose `ai_complete` leaves the field out upstream when it is `0` says so with
`fn ai_max_tokens_zero_is_default(&self) -> bool { true }` (a `#[hook]` under
`#[astra::plugin]`), and is then sent `0` — "use your provider's default limit"
— when the person set no limit, so a long reply is not cut at 4096 tokens.
**Never send `0` upstream**: an OpenAI-style API answers `max_tokens: 0` with a
400. The SDK never opts in for you. The opt-in and both hints are new in 0.7.7
and read by no Astra release yet; an Astra that predates them ignores them. A
request to a model that reads pictures carries
up to `limits::PLUGIN_IMAGE_REQUEST_MAX_BYTES` (20 MiB) of them, so a plugin that
states `accepts_images` must accept messages that large: the SDK's capability
server receives up to `limits::PLUGIN_MAX_MESSAGE_BYTES` (64 MiB) since 0.7.5,
where gRPC's default is 4 MiB.

**An image provider** (`image_provider`, since 0.7.5) serves `image_generate`:
one picture per call, `ImageResponse::drawn(bytes)` or a refusal,
`ImageResponse::refuse(ImageErrorCode::…, message)`, which is an answer and
never an `Err`. `image_models` is optional; only a model it marks
`ImageModelInfo::accepts_input_images()` is sent the pictures to edit, on
`ImageRequest::input_images`. **No Astra release asks yet** — only a daemon
built with `plugin-provider-slots`. The contract, the refusal codes and a
worked plugin: [Image provider plugins](../image-provider-plugins.md).

## The macro layer

| | What it is for |
|---|---|
| `#[astra::plugin]` | On the `impl` block. Turns the members below into the trait |
| `#[tool]` | A function the model may call. The doc comment is its description |
| `#[action(label = "…", icon = "…")]` | A step in the command editor, and the glyph it wears there |
| `#[hook]` | Any other `PluginCapability` method, by name |
| `#[ui_call]` | A method your UI contribution can call back into |
| `#[astra::args]` | On a tool's argument struct |
| `#[astra::config]` | On your settings struct — `args` plus `#[serde(default)]` |
| `astra::main!(Plugin::default())` | The `main` that runs it |

**The glyph a step wears.** An action or trigger type carries an icon, and it is
what the user sees on the canvas, in the palette and in the step's config header
— `icon` on `#[action]`, `with_icon_svg` on a hand-built `ActionTypeDef` or
`TriggerTypeDef`. Pass whole SVG markup, not a path string: give it a `viewBox`
and no `width`/`height` (Astra sizes it, and those three surfaces are not the
same size) and paint with `currentColor`, so it follows whatever each surface
tints its icons. The markup is sanitised before it renders — scripts, event
handlers and external references are stripped rather than refused — so keep it a
plain line drawing. Omit it and the step still draws, falling back to your
plugin's own icon and then to a generic plugin mark.

**Why `#[astra::args]` rather than `#[derive(Deserialize, JsonSchema)]`:**
serde's derive expands to `extern crate serde as _serde`, which resolves in the
extern prelude and cannot be reached through a re-export. The plain derive would
therefore need `serde` in your own `Cargo.toml` — the one thing the one-dependency
promise is about. `#[astra::args]` is those two derives with `crate = "…"`
pointing at the SDK's copies. Adding `serde` yourself still works; then
`use serde::Deserialize;` shadows the prelude's name.

**A tool that reads the person's pictures** is `#[tool(wants_attachments)]` (or
`ToolDef::new(…).with_attachments(true)` by hand), and its handler reads
`ctx.attachments()` — the pictures attached to the message being answered, as
`AiImage`s. It needs the high-risk `receive_attachments` permission, and no
Astra release sends pictures yet:
[Permissions](../3-reference/permissions.md#receiving-the-pictures-the-person-attached)
has the conditions. A test sends them with `call_tool_with_attachments` on a
started `Harness`, or the `WireHarness` method of the same name. `ToolDef`
gained a public field for this, so a `ToolDef { .. }` struct
literal must now name `wants_attachments`; `ToolDef::new` and `#[tool]` are
unaffected.

You can also implement `PluginCapability` by hand. The trait is public, every
method has a default, and the macros produce exactly what you would write.

## `PluginContext`

Every handler is handed a `&PluginContext`. It is never `None`, it is cheap to
clone into a background task, and it means nothing has to live on your struct
behind a lock.

| | |
|---|---|
| `ctx.host()` | `&Arc<dyn Host>` — twelve of the fourteen host RPCs (the runner makes `Register` and `SubscribeEvents`). Always present |
| `ctx.daemon()` | `Option<&Arc<dyn Daemon>>` — **`Some` only for `client` plugins** |
| `ctx.language()` | The Astra UI language, updated by `OnLanguageChanged` |
| `ctx.active_triggers()` | Which of your trigger types a command is currently listening for |
| `ctx.plugin_id()` | Your id |

From a place a parameter cannot reach — a `Drop` impl, a callback from a C
library, a `std::thread` spawned at startup — `astra_plugin_sdk::ctx()` returns
the running plugin's context, and `try_ctx()` the fallible version.

### `Host` — the fourteen calls out

| Method | Permission |
|---|---|
| `log_debug` / `log_info` / `log_warn` / `log_error` / `log` | none |
| `get_config` | none |
| `get_daemon_info` | none |
| `get_ai_settings` — the chat's provider, model and endpoint, never a key | `read_ai_settings` |
| `speak(text)` — say it aloud in Astra's voice; answers once it was said, stopped or refused | `speak` (high-risk) |
| `stop_speaking()` — stop everything this plugin asked to be said | `speak` |
| `get_user_identity()` — pseudonyms for this installation and the signed-in account | `read_user_identity` |
| `request_settings_change(changes, reason)` — ask the person to change some of Astra's settings, on a card they answer | `request_settings_change` |
| `propose_command(key, command_json, reason)` — offer the person a command to keep, from Astra's Workshop sheet | `propose_commands` (high-risk) |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope)` | `set_variable` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(…)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`set_variable` takes **three** arguments — name, value and scope. Event
subscription is not on `Host`: declare `subscribed_events()` and the runner owns
the stream (below).

`get_daemon_info` returns the daemon's `PluginDaemonInfoResponse`: `version`,
`state`, `grpc_port`, `language` and `core_state`. **`state` is the daemon
process and is always `"running"`; the voice core's state is `core_state`** —
`"listening"` while the microphone is on and waiting, not `"ready"`. It is
empty unless the plugin is granted `state_changed` in its `subscribe_events`
`types`, and empty while Astra is locked, so `""` means "not told", never
"stopped". [Permissions](../3-reference/permissions.md#arguments) has the words
it uses. `core_state` is from Astra 0.2.9; on 0.2.8 the field is absent and reads as `""`.

`speak` returns the daemon's answer, `proto::PluginSpeakResponse`: read
`outcome()` — `PluginSpeechOutcome::Spoken`, `Stopped` (silence was asked for;
**not an error**) or `NotSpoken`, whose `error` is the same `proto::PluginError`
a chat chunk's `error_detail` carries (`code()`, `message`, `retry_after_ms`).
`Host::speak`'s own documentation has the example. `speak` needs an account that opens Astra and the person's reply voice on, and
the daemon refuses a text over `limits::SPEAK_TEXT_MAX_CHARS` (300) characters
rather than cut it. [Permissions](../3-reference/permissions.md#speaking-in-astras-voice)
has the whole table. `speak`, `stop_speaking` and `get_user_identity` are
defaulted `Host` methods, so a `Host` of your own written before them still
compiles. `testing::RecordingHost::set_speak_response` / `set_user_identity`
stage the answers, and `spoken()` lists what your plugin asked to say.

`request_settings_change(&[proto::PluginSettingChange::new("ai.model", "gpt-4.1")],
"why")` asks the person to change settings the assistant itself may change (never `ai.system_prompt`), on a
card that shows each setting, whole, as it is and as it would be, and your reason; all of
them change, or none. It returns `proto::PluginSettingsChangeResponse`: read
`outcome()` — `Applied`, `Unchanged` (nobody was asked), `Declined` (**do not ask
again unasked**), `TimedOut`, or `Refused` with `code` (`rate_limited`, `busy`,
`not_assistant_editable`, …), `refused_path` and `error.retry_after_ms`. **The
call lasts until the person answers; there is no timeout** — the card also ends
when your plugin stops or disconnects, the account changes or Astra stops — and
the SDK puts no deadline on it, so never await it on a path that must answer
quickly. `PluginSettingChange::new` serialises any
`serde_json::Value` into `value_json`. At most `limits::SETTINGS_CHANGE_MAX_CHANGES`
(8) changes and a reason of `limits::SETTINGS_CHANGE_REASON_MAX_CHARS` (140)
characters; the daemon refuses more, the SDK checks nothing. **No Astra release
answers it yet**: an Astra built without the `plugin-requests` feature answers
`Refused` / `not_compiled`, and one older than 2026-11-13 — every release today
— fails the call with `UNIMPLEMENTED`, an `Err`, not an outcome.
[Permissions](../3-reference/permissions.md#asking-the-person-to-change-a-setting)
has the whole contract; `RecordingHost::set_settings_change_response` stages the
answer and `settings_change_requests()` lists what your plugin asked for.

`propose_command("morning", &serde_json::to_string(&command)?, "why")` offers
the person one portable command to keep under your plugin's own `key` (1-64 of
`a-z A-Z 0-9 . _ -`; the same key again updates the same command). They keep it
only from Astra's Workshop sheet, which shows every trigger and step. The
command may use Astra's built-in actions and triggers — a shell command, key
presses, file operations — and your plugin's own, never another plugin's
(`foreign_plugin`); once kept, it runs on its own triggers, but never at the person's own full trust: Astra asks the person before each dangerous action it takes (a shell command, say), and its AI steps are not trusted automation. Build the command in Astra, export it, ship the `.astra`
file, and split it with `astra_plugin_sdk::commands_from_astra_file(text)?` —
each command comes back as a `serde_json::Value` without the members that belong
to one installation (`id`, `enabled`, the folder, the provenance); a file of
another shape is an error. It returns `proto::PluginProposeCommandResponse`:
read `outcome()` — `Saved` (with `enabled`: whether the command is on after it
was kept), `Unchanged` (what is kept under the key came from this very offer,
also after the person edited it; nobody was asked), `Declined` (record it; **do
not offer it again unasked**), `TimedOut`, or `Refused` with `code`
(`foreign_plugin`, `invalid_command`, `rate_limited`, `stopped`, …) and
`error.retry_after_ms`. **The call lasts until the person answers; there is no
timeout** — the card also ends when your plugin stops or disconnects, the account
changes, Astra stops or a newer offer from your plugin replaces it — and the SDK
puts no deadline on it. A newer offer replaces the one that is waiting, and the
replaced call answers `Refused` with `stopped`. At most
`limits::PROPOSE_COMMAND_MAX_BYTES` (1 MiB) of JSON and a reason of
`limits::PROPOSE_COMMAND_REASON_MAX_CHARS` (140) characters; the daemon refuses
more, the SDK checks nothing. **No Astra release answers it yet**: an Astra
built without the `plugin-requests` feature answers `Refused` / `not_compiled`,
and one older than 2026-11-13 — every release today — fails the call with
`UNIMPLEMENTED`, an `Err`, not an outcome.
[Permissions](../3-reference/permissions.md#offering-the-person-a-command) has
the whole contract; `RecordingHost::set_command_offer_response` stages the
answer and `command_offers()` lists what your plugin offered.

`Host` is a trait, so a test can substitute `RecordingHost` and assert on what
your plugin told Astra.

### `Daemon` — present in the SDK, refused by the daemon

> **`ctx.daemon()` does not work today, for any plugin.** The daemon-side half
> is not in place. Every plugin — `client = true` or not — is registered as
> `ClientType::PluginClient`, and the daemon's auth interceptor rejects that
> identity on **any** path that does not start `/astra.PluginHostService/`,
> with `permission_denied("plugin session tokens are scoped to
> PluginHostService")`. `DaemonClient` connects with exactly that token
> (`astra-plugin-sdk/src/host_client.rs` hands `client_session_token` to
> `DaemonClient::connect`), so every call below — `submit_user_message`,
> `subscribe_chat_events`, `speak`, `get_settings` — returns
> `permission_denied` at run time. A canary in the daemon's `consistency.rs`
> keeps the scoping check in place, so this is deliberate and not a regression:
> the reverse-auth half is unbuilt, not broken.
>
> **`Host::send_chat_message` is the only working way to drive an AI turn**, and
> it works for any plugin that has been granted `send_chat_message`.
>
> **`DaemonClient` is deprecated since 0.7.5** (`#[deprecated]`, removable in
> 0.9.0 at the earliest) for exactly this reason. Its `speak` is
> `VoiceService.Speak`, which refuses a plugin; `Host::speak` is the one that
> works.

The API surface, for when the daemon side lands: `ctx.daemon()` is `Some` only
when the plugin declares `client = true` and `is_client()` returns true. It
reaches seven services — core, chat, voice, command, config, media, monitor —
with methods including `submit_user_message`, `subscribe_chat_events`,
`stop_generation`, `list_conversations`, `speak`, `start_listening`,
`execute_command`, `get_settings`, `get_system_stats`. It is
`submit_user_message`, not `send_message`.

## Files that survive an update

An update replaces the plugin's folder, which is also its working directory. A sign-in,
a history or a database written there is gone with the next version. Keep such files in
`ctx.data_dir()?`: that folder exists, belongs to this plugin, and updates leave it
alone.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by astra-plugin-sdk/src/data_dir.rs and tests/harness_levels.rs." -->
```rust
let file = ctx.data_dir()?.join("history.json");
std::fs::write(&file, serde_json::to_vec(&history)?)?;
```

Astra names the folder in `ASTRA_PLUGIN_DATA_DIR`. An older Astra names none; then it is
`astra-plugin-data/<plugin id>` among the user's local data, and what was saved there
moves over once Astra names one. Removing the plugin can delete the folder, so a
document the person asked for belongs where they said. In a test, `testing::Harness`
starts with an empty one.

## Where a fired trigger's output goes

A trigger you fire through `ctx.host()` while handling a call from Astra is
attributed to that call, so whatever it causes lands in the conversation that
made the call. **You write nothing for this**, and the shipped
idiom keeps working unchanged:

<!-- doctest: illustrative reason="a fragment from inside a handler: `ctx` and `payload` are the handler's own bindings, and the rust-plugin blocks on this page are what supply them. The behaviour is executed by tests/causality.rs." -->
```rust
let host = ctx.host().clone();          // the cause rides inside the Arc
tokio::spawn(async move {
    host.fire_trigger("on_roll_value", &payload).await   // still attributed
});
```

That is why Rust scopes the *handle* rather than using a task-local: a
`tokio::task_local!` does not cross `tokio::spawn`, and the reference plugin
spawns. Clone `ctx` or `ctx.host()` as freely as you like — both carry it.

A trigger fired from anywhere else is a **root event**: the daemon files it in
this plugin's own automation thread rather than guessing at a conversation.
That covers `astra_plugin_sdk::ctx()`, a host you stored at `on_start`, and a
raw `std::thread`. It is the correct answer, not a degraded one — the wrong
conversation is worse than none.

`testing::FiredTrigger::caused_by` is `None` for a root event, so your own
tests can tell the two apart.

## Errors

Handlers return `Result<_, ToolError>` (`ActionError` is an alias for the same
type). A per-call failure is data the AI loop reads and acts on, so it travels
in the response rather than as a gRPC status.

| Variant | Use it when |
|---|---|
| `BadArguments(String)` | The model can fix this by calling again differently |
| `NotFound(String)` | Unknown id, 404 |
| `NotConfigured { field, message }` | A setting is missing. `field` is a deep-link target |
| `Unauthorized(String)` | Credentials refused, or a permission was not granted |
| `RateLimited { retry_after, message }` | An upstream quota. `None` means unknown, not "immediately" |
| `Unavailable(String)` | A dependency is down; retry later unchanged |
| `Timeout(String)` | Ran out of time |
| `Internal(String)` | A bug. Nothing the model can act on |

`?` works on `serde_json::Error`, `std::io::Error`, `tonic::Status` and
`anyhow::Error`. `with_doc_url(…)` wraps any of them with a page that documents
*that* failure, which the UI renders as a link.

Full taxonomy, including the wire strings and the Python/TypeScript spellings:
[`reference/errors.md`](../reference/errors.md).

## Events

Declare what you want; the runner subscribes, reconnects and dispatches.

<!-- doctest: rust-plugin -->
```rust
use astra_plugin_sdk::prelude::*;

#[derive(Default)]
struct Watcher;

#[astra::plugin]
impl Watcher {
    /// Requires `[permissions] subscribe_events = { types = [...] }` — and the
    /// daemon enforces that allowlist, not this list.
    #[hook]
    fn subscribed_events(&self) -> Vec<String> {
        vec!["command_completed".into(), "state_changed".into()]
    }

    #[hook]
    async fn on_command_completed(
        &self,
        ctx: &PluginContext,
        e: astra_plugin_sdk::events::CommandCompletedEvent,
    ) {
        let _ = ctx
            .host()
            .log_info(&format!("{} finished, success={}", e.command_name, e.success))
            .await;
    }

    /// The catch-all, called for every event as well as the typed handlers.
    #[hook]
    async fn on_event(&self, _ctx: &PluginContext, event_type: &str, _payload_json: &str) {
        let _ = event_type;
    }
}

astra::main!(Watcher::default());
```

Typed events today: `StateChangedEvent`, `CommandTriggeredEvent`,
`CommandCompletedEvent`. Chat events are a different stream —
`on_conversation_event`, fed by the daemon's firehose, for `client` plugins.

**The stream opens with a snapshot, not with silence.** **From Astra 0.2.9; on 0.2.8 the stream starts silent — wait for events.** Every subscription — the
first, and each reconnect the runner makes for you — begins with
`lock_state_changed` (`locked`, `passcode_set`), then a `state_changed` whose
`previous` **equals** `current`: the voice core's state right now. Both pass the
filters a live event passes, so each needs its name in `types`, and while Astra
is locked only the lock event arrives. So `on_state_changed` runs once at start
with a state that is *not a transition* — check `e.previous != e.current` before
treating it as one — and `lock_state_changed`, which has no typed hook, reaches
`on_event`. The core is in `listening`, not `ready`, while the microphone is on
and waiting. [Permissions](../3-reference/permissions.md#arguments) has the rest.

`on_chat_sync` / `ChatSyncEvent` do not exist. The event was retired and no SDK
has the method; if you are porting code that used it, use `is_client()` plus
`on_conversation_event`.

## Testing

Two levels, both shipped with the SDK so your `Cargo.toml` stays at one line.

| | What it drives | What it can see |
|---|---|---|
| `testing::Harness` | the hooks, in process, against a `RecordingHost` | tools, actions, triggers, config, events, UI calls, and every host call you made |
| `testing::WireHarness` | a real process, started the way the daemon starts it | registration, the session token, streaming audio, the things only the wire has |

`RecordingHost` gives you `fired_triggers()`, `logs()`, `variables()`,
`ui_pushes()`, `chat_messages()`, plus `deny(rpc)`, `fail(rpc, err)` and
`fail_next(rpc, err)` to stage the failures your users will hit.

And a level above both: `astra-plugin test` starts your built binary against a
mock daemon and drives every hook your capabilities imply. That one does not
care what language wrote the plugin.

## What this SDK cannot do yet

- **`ctx.daemon()` / `DaemonClient` is non-functional.** The daemon scopes every
  plugin's session token to `PluginHostService`, so all seven services answer
  `permission_denied` — including for `client = true` plugins. Use
  `Host::send_chat_message`. See [`Daemon`](#daemon--present-in-the-sdk-refused-by-the-daemon)
  above.
- **`TtsSynthesizeStream` is bound and unrouted.** The SDK serves it; no daemon
  call site exists. Implement it if you like — nothing will call it until
  [the parity table](../reference/parity.md) says `live`.
- **The 0.5 trait surface lives on as `astra_plugin_sdk::compat`**, deprecated
  in 0.6 and removed in 0.8. See [migrating to 0.6](../migration-0.6.md).
- **`PluginCapability::source_id()`** is deprecated: pass the id to
  `Host::send_chat_message`, since the daemon stopped filtering by source id.
- **The capability server's inbound auth needs no setting.** The daemon presents
  `x-plugin-token` on every call and sets `ASTRA_PLUGIN_CAPABILITY_AUTH=require`,
  so the SDK refuses a call without it. Only a daemon too old to send the header
  leaves you at the `warn` stage; see
  [architecture](../1-orientation/architecture.md).

## See also

[Hook table for Rust](../hooks/rust.md) · [parity](../reference/parity.md) ·
[errors](../reference/errors.md) ·
[versioning and deprecation policy](../versioning.md)
