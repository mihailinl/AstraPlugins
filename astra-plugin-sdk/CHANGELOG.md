# Changelog — `astra-plugin-sdk` (Rust)

All notable changes to this crate. Format roughly follows
[Keep a Changelog](https://keepachangelog.com/), versions follow
[SemVer](https://semver.org/).

This crate is published to crates.io by the release train in
`.github/workflows/release-sdks.yml`, which runs on a single
`sdk-v<VERSION>` git tag and publishes all three SDKs together.

**Deprecation policy** — `docs/en/versioning.md`. Nothing is deprecated for less
than two minors and one quarter; a deprecation note names its replacement; and a
**removal appears under a `BREAKING` heading in this file**, naming what went and
what replaced it. Deprecations live under `### Deprecated`, with the release they
are removable in.

## [0.7.8] — unreleased

Proto re-synced to Astra `721a3182b` (on Astra's `main`, in no Astra release yet). Between `sdk-v0.7.7` and this release the protocol gained 11 fields on
8 messages that already existed, 4 new messages and 0 new rpcs (`tools/check-protocol-counts.py --count sdk-v0.7.7`).
All of it is the app's own: the weather and info cards in a reply (`AssistantCardEvt`), fields the
app's settings read, and whether a file from the person's phone is on the PC. No SDK code uses it.

### BREAKING

- **`ConfigService.DetectLocation` is gone upstream**, and `DetectedLocationResponse` with it: from
  Astra 0.2.9 the person chooses the city for the weather, and nothing looks a place up from the IP
  address. No SDK function wrapped it; it could be reached only through the generated
  `ConfigServiceClient`. Code that calls `detect_location` or names `DetectedLocationResponse` no
  longer compiles, and a plugin already built gets `UNIMPLEMENTED` from Astra 0.2.9 on. Nothing
  replaces it: ask the person for the place in your plugin's own settings.

## [0.7.7] — 2026-12-18

**No 0.7.6 was published.** The `sdk-v0.7.6` tag exists, but its release run stopped at gate 5
(`proto (upstream drift)`) before any publish job, and a pushed tag is not moved: what was to ship
as 0.7.6 ships under this number, with astra-plugin-macros at the same one. Python stays at 0.6.6
and TypeScript at 0.7.5: the train is named by this crate's version, and neither of those reached
its registry.

Proto re-synced to Astra `3884c76b0` (on Astra's `main`, in no Astra release yet). Between `sdk-v0.7.5` and this release the protocol gained 75 fields on
42 messages that already existed, 41 new messages and 14 new rpcs (`tools/check-protocol-counts.py --count sdk-v0.7.5`).
Seven fields went upstream. Six are on the app's own messages, none on a message `PluginHostService` or
`PluginCapabilityService` carries: `tainting_plugins` on `SubmitUserMessageRequest` (11),
`RegenerateAssistantMessageRequest` (5), `EditUserMessageRequest` (8), `SetVoicePendingImagesRequest` (2)
and `SetPushToTalkRequest` (4), and `SafetySettings.confirmation_timeout_seconds` (5). The seventh is on a
message a plugin does receive: `core_state` on `PluginDaemonInfoResponse` (5), what `get_daemon_info()`
answers. A struct literal of one of these that names the field no longer compiles; `..Default::default()`
still does.

### Added

- **Model hints: `max_output_tokens` and `reasoning_efforts`, and an opt-in to `max_tokens` 0**
  (Astra's `PluginAiModelHints` fields 4 and 5, `PluginRegisterRequest.max_tokens_zero_is_default`).
  `AiModelHints::with_max_output_tokens(n)` is the most the model writes in one reply; Astra never
  asks for more. `with_reasoning_efforts(&[AiReasoningEffort::Low, …])` lists the levels the person
  can pick for it, in the words `AiRequest::reasoning_effort` carries (`Off`, `Low`, `Medium`,
  `High`, `Max`; a `Copy` set, `AiReasoningEfforts`, so `AiModelHints` stays `Copy`); a model that
  cannot reason lists just `Off`, and none listed leaves it to Astra, which decides from the model's
  name as before. A new hook, `ai_max_tokens_zero_is_default()`, `false` by default: a plugin whose
  `ai_complete` leaves `max_tokens` out of the upstream request when it is `0` answers `true`, and
  is then sent `0` ("use your provider's default limit") instead of 4096 when the person set no
  limit, so a long reply (a whole file written through a tool call) is no longer cut at 4096 tokens.
  The SDK never opts in for you, so a plugin that forwards `max_tokens` as it is keeps receiving a
  number; an OpenAI-style API answers `max_tokens: 0` with a 400. Under `#[astra::plugin]` it is
  `#[hook] fn ai_max_tokens_zero_is_default(&self) -> bool { true }` (astra-plugin-macros 0.7.7).
  Read by no Astra release yet: the change is on Astra's `main` and ships with its next
  release. An Astra that predates the three fields
  ignores them and keeps sending 4096.
- **Native widgets** (`[capabilities] native_widgets`, `[[native_widgets]]`): widgets Astra
  draws on its taskbar and island from trees of GPUI's building blocks, with clicks and wheel
  turns coming back. `astra_plugin_sdk::native_widget`: `div`, `text`, `img`, `icon`, `canvas`,
  `progress`, `clock`, the style methods with GPUI's names, `relative`, `linear_gradient`,
  `Widget` (one tree per format, pictures as bytes) and `NativeWidgetPublisher` (publish the
  whole set; the latest goes to every subscriber). Hooks `native_widgets()` and
  `native_widget_action(ctx, WidgetAction)`. One tree is written the same way by all three
  SDKs (`testdata/native-widget/kitchen-sink.json`). Formats: `bar.s` / `bar.m` / `bar.l` (the taskbar), `island.s` / `island.m` / `island.l` (2 × 2, 4 × 2 and 4 × 4 cells of the island's Home grid) and `flyout`. Astra reads the trees from its `main`, in no Astra release yet; they ship with its next release.
- **`AstraEvent.character_wardrobe_changed`** (`CharacterWardrobeChangedEvent`, field 58): the
  worn character's wardrobe moved. A doorbell like `character_library_changed`: a plugin gets the
  `generation` alone (`0` means "refetch"), never a part, outfit or garment name. No typed hook;
  it reaches `on_event` as `character_wardrobe_changed`. Astra `9c4080508`, on Astra's `main`, in
  no Astra release yet.

### Changed (Astra `28c5682b3` — #782, no SDK change needed)

**The snapshot and `core_state` are from Astra 0.2.9.** On 0.2.8 the stream starts
silent — wait for events — and `core_state` is absent (it reads as `""`). A plugin that
needs the snapshot can set `min_astra_version = "0.2.9"`.

- **A subscription opens with what is true now.** `SubscribeEvents` used to say
  nothing until something changed, so a plugin waiting for "the core is ready and
  Astra is unlocked" waited for ever: with the microphone idle nothing changes,
  and without a passcode `lock_state_changed` never comes. It now begins with a
  snapshot — first `lock_state_changed` (`locked`, `passcode_set`), then
  `state_changed` with `previous` **equal to** `current` — and begins with one
  again after every reconnect. The snapshot passes the same filters as a live
  event: the granted `types`, the plugin's own filter and the lock filter, so
  while Astra is locked only the lock event arrives. **A `state_changed` whose
  two states are equal is not a transition**, and `on_state_changed` now runs
  once at start: a handler that acts on every call acts on the snapshot too.
  `lock_state_changed` has no typed hook and reaches `on_event`.
- **`GetDaemonInfo.core_state` (field 5) is the voice core's state**, in
  `state_changed`'s words: `stopped`, `ready`, `listening`, `capturing`,
  `processing`, `speaking`, `error`. It is empty unless the plugin is granted
  `state_changed` in its `subscribe_events` types, and empty while Astra is
  locked — the stream's own rule. `state` is the daemon process and is always
  `"running"`; it never was the voice core's, and a plugin that read it as such
  now finds `running` for ever.
- **`ready` is not "idle".** While the microphone is on and waiting, the core is
  in `listening`: Astra starts in `ready` and moves to `listening` when its
  microphone opens, so a plugin that waits for `ready` to mean "idle, waiting
  for the user" is waiting for the wrong word. This is not new in #782 — Astra
  0.2.8 already behaves so — and is written down now because the snapshot hands
  a plugin the core's state the moment it subscribes.
- Documented in [`docs/en/3-reference/permissions.md`](../docs/en/3-reference/permissions.md),
  the SDK pages and the docstrings of `get_daemon_info`, `subscribe_events` and
  `on_state_changed`.

## [0.7.5] — 2026-11-14

Proto re-synced to Astra `c42d091b2` (on Astra's `main`, in no Astra release yet). Between `sdk-v0.7.4` and this release the protocol gained 69 fields on
33 messages that already existed, 40 new messages and 13 new rpcs (`tools/check-protocol-counts.py --count sdk-v0.7.4`);
nothing was removed, retyped or changed in place.

**What the powers do, as Astra's `main` enforces them (Astra PR #190, 2026-11-14).** `fire_trigger` fires only the calling plugin's own triggers, a bare name meaning its own `plugin__<id>__<name>`, and a built-in type (`text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, `random_result`) or another plugin's trigger is refused; a command offered with `propose_commands` and kept never runs at the person's own full trust — Astra asks before each dangerous action it takes, and its AI steps are not trusted automation; `request_settings_change` cannot ask for `ai.system_prompt`, and its card shows every value whole, a value over 2,000 characters being refused before any card. The protocol itself did not change in that PR.

### Added

- `Host::get_ai_settings()` / `HostClient::get_ai_settings()` — the user's chat
  provider, model and endpoint (`proto::PluginAiSettings`: `provider`, `model`,
  `api_base_url`, `is_loopback`), never a key. Needs the new `read_ai_settings`
  permission (not high-risk, not refused to a local import). For a plugin that
  calls the user's model itself, so it never reads Astra's files for it. An
  Astra older than the call answers `UNIMPLEMENTED`. `testing::RecordingHost`
  answers `set_ai_settings(..)`'s value; `MockDaemon` answers a loopback Ollama.
  Additive (a 0.7.x release): `Host::get_ai_settings` is a DEFAULT method, like
  `fire_trigger_caused_by`, so a `Host` written before it compiles unchanged and
  answers "this Host does not implement GetAiSettings". Every `Host` in this
  crate overrides it, and a test fails for a forwarding wrapper that forgets to.
- **An AI provider's model list is asked for again, with hints.** Astra (from
  `17587566b`) calls `AiGetModels` when the plugin starts and on the AI page's
  refresh, and offers the list in its model picker; the chosen model arrives on
  `AiRequest::model` (`""` = your default). New: `AiModelHints` (builders
  `new()`, `with_tool_loading(AiToolLoading::All)` / `all_tools()`,
  `with_images(bool)` / `accepts_images()`, `with_context_window(n)`; the type
  and `AiToolLoading` are `#[non_exhaustive]`), `AiModelInfo::with_hints`, the
  default trait method `PluginCapability::ai_provider_hints()` for every model
  without hints of its own (also a `#[hook]` name in `astra-plugin-macros`), and
  `AiImage` (= `proto::PluginImage`) — the pictures on `AiMessage::images`.
  **Hints change only Astra's turns on that model, and only in a daemon built
  with the `plugin-provider-slots` feature**; any other daemon drives the model
  like every other one.
- **The capability server receives messages up to
  `limits::PLUGIN_MAX_MESSAGE_BYTES` (64 MiB)**, where tonic's default was
  4 MiB. A model whose hints say `accepts_images` is sent up to
  `limits::PLUGIN_IMAGE_REQUEST_MAX_BYTES` (20 MiB) of pictures in one
  `AiComplete`; with the default, the plugin would refuse the very request its
  own hint asked for, as `RESOURCE_EXHAUSTED`. Both numbers are new rows of
  `spec/limits.yaml`.
- **A plugin can speak in Astra's voice** (Astra `d6fc58808`):
  `Host::speak(text)` / `HostClient::speak(text)` → `proto::PluginSpeakResponse`,
  whose `outcome()` is `PluginSpeechOutcome::Spoken`, `Stopped` (silence was
  asked for — **not an error**) or `NotSpoken` with `error: Some(PluginError)`
  saying why: `PluginErrorBadArguments` (empty, or longer than
  `limits::SPEAK_TEXT_MAX_CHARS` = 300 characters — refused, never cut),
  `PluginErrorRateLimited` with `retry_after_ms` (450 characters of airtime at
  once, then 3 a second, each call costing at least 20), `PluginErrorUnavailable` (voice off, Astra locked, no
  voice). The call lasts as long as the speech. `Host::stop_speaking()` stops
  everything this plugin queued. Both need the new **`speak`** permission —
  **high-risk**, its own consent checkbox, not refused to a local import — and
  `Speak` also an account that opens Astra and the person's reply voice on. The
  SDK checks no limit itself; the daemon is the authority.
- **`Host::get_user_identity()` / `HostClient::get_user_identity()`** →
  `proto::PluginUserIdentity` (`install_id`, `signed_in`, `authorized`,
  `account_id`): pseudonyms for this installation and the signed-in account,
  made for this plugin alone — never the account's own id, a name, an email or a
  hardware serial. Needs the new `read_user_identity` permission (not
  high-risk, not refused to a local import).
- All three are **DEFAULT** `Host` methods, like `get_ai_settings`, so a `Host`
  written before them compiles unchanged and answers "this Host does not
  implement …". The scoping wrapper a handler's `ctx.host()` is, `HostClient`
  and both testing hosts override them; `tests::the_scoping_wrapper_forwards_speech_and_identity`
  and `…every_in_repo_host_answers_speech_and_identity_without_the_default` fail
  for one that forgets. An Astra older than the calls answers `UNIMPLEMENTED`.
- Testing: `RecordingHost::set_speak_response(..)` (heard by default),
  `set_user_identity(..)` and `spoken()`; `Recorded::spoken()`;
  `MockDaemon::set_speak_response(..)`, `set_user_identity(..)` (signed in, with
  pseudonyms, by default) and `spoken()`, and revoking `speak` on it refuses
  `StopSpeaking` too, as the daemon does. `HOST_RPCS` gained `speak`,
  `stop_speaking` and `get_user_identity`.
- **A tool can receive the pictures the person attached** (Astra `4b5d3081f`;
  **in no Astra release yet** — the daemon sends them only when built with the
  `plugin-provider-slots` build feature). A tool declares it with
  `#[tool(wants_attachments)]` (also `= true` / `= false`) or
  `ToolDef::new(..).with_attachments(true)` — the new public field
  `ToolDef::wants_attachments`, sent as `PluginToolDef.wants_attachments` in
  `ListTools` — and its handler reads `PluginContext::attachments()` →
  `&[AiImage]` (`mime_type`, `data`, `filename`): the pictures on the new
  `PluginCallToolRequest.attachments`, empty on every other hook and call.
  Astra sends them only to a tool that declared the flag, of a plugin granted
  the new permission **`receive_attachments`** — **high-risk**, its own consent
  checkbox, not refused to a local import — on a call made while answering a
  message the person sent in a conversation; only that message's pictures, at
  most `limits::IMAGE_INPUT_MAX_IMAGES` (4, new in `spec/limits.yaml`) and
  20 MiB, the newest kept, each under its bare file name. When some were not
  sent, the model is told, after the result; the plugin just gets fewer. Today
  Astra's chat composer scales every attached picture to at most 768 px JPEG,
  keeping the original file name. Testing: `call_tool_with_attachments(name,
  args, conversation, attachments)` on a started `Harness` (`testing::Running`)
  and `WireHarness::call_tool_with_attachments(name, args_json, conversation,
  attachments)`. `astra-plugin-macros` changed with this (the
  `wants_attachments` key on `#[tool]`), so it ships at this version.
- **A plugin can draw pictures: the `image_provider` capability** (Astra
  `21790d761`, branch `feat/plugin-api-gaps`; **in no Astra release yet** — the
  daemon asks only when built with the `plugin-provider-slots` build feature).
  Two new `PluginCapability` hooks, both default methods, so an existing plugin
  compiles unchanged: `image_generate(ctx, ImageRequest)` →
  `anyhow::Result<ImageResponse>` (`ImageGenerate`, the required one) and
  `image_models(ctx)` → `anyhow::Result<(Vec<ImageModelInfo>, String)>`
  (`ImageGetModels`, optional: the default answers `UNIMPLEMENTED`, "no list").
  New types: `ImageRequest` (`prompt`, `aspect_ratio: Option<String>`, `model`,
  `input_images: Vec<AiImage>`; `#[non_exhaustive]`, built in a test with
  `ImageRequest::new(..)` and `.with_aspect_ratio` / `.with_model` /
  `.with_input_image`), `ImageResponse` (`drawn(bytes)`, its type read from the
  bytes by `ImageResponse::mime_type_of`, then `.with_caption(..)` /
  `.with_mime_type(..)`; `refuse(ImageErrorCode::…, message)` and
  `.with_retry_after(secs)`), `ImageErrorCode` (`Quota`, `RateLimited`,
  `NotConfigured`, `Unavailable`, `Refused`) and `ImageModelInfo`
  (`#[non_exhaustive]`; `new(id, name)`, `.accepts_input_images()`). A refusal
  is an answer in `error_code`, as `web_search`'s is: `Refused` (the prompt was
  declined) ends the call, the other four let Astra try the person's own image
  provider; an `Err` is a status, which Astra reads as a broken plugin. Astra
  asks for ONE picture per call, checks it by its bytes (PNG, JPEG or WEBP), and
  sends `input_images` only to a model the list marks `accepts_input_images`.
  It asks a plugin that is the chat's AI provider first, and one the person
  chose as the image provider (`plugin__<id>`). `#[hook] image_generate` /
  `image_models` declare `image_provider` (`astra-plugin-macros`). Testing:
  `image_generate(..)` and `image_models()` on a started `Harness`. Guide:
  `docs/en/image-provider-plugins.md`.

- **A plugin can ask the person to change a setting** (Astra `8c36a7033`,
  branch `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built
  with the `plugin-requests` build feature takes requests, a newer one without it
  answers `Refused` with the code `not_compiled`, and an older one fails the call
  with `UNIMPLEMENTED`):
  `Host::request_settings_change(changes, reason)` /
  `HostClient::request_settings_change(..)` → `proto::PluginSettingsChangeResponse`.
  `changes` is `&[proto::PluginSettingChange]`, built with the new
  `PluginSettingChange::new(path, value)` — any `impl Into<serde_json::Value>`,
  serialised into `value_json`. Only the settings the assistant itself may change
  can be asked for; the person sees a card naming the plugin, each setting as it
  is and as it would be, and `reason`, and all of them change or none. Read
  `outcome()`: `PluginSettingsChangeOutcome::Applied`, `Unchanged` (nobody was
  asked), `Declined` (now, or before — do not ask again unasked), `TimedOut`, or
  `Refused` with `code` (`not_compiled`, `locked`, `invalid`, `too_many`,
  `reason_too_long`, `busy`, `rate_limited`, `not_assistant_editable`,
  `invalid_value`, `unknown_choice`, `needs_api_key`, `needs_stt_provider`,
  `provider_unreachable`, `stale`, `stopped`, `write_refused`), `refused_path`
  and `error: Some(PluginError)` — `retry_after_ms` with `rate_limited` (a burst of two
  requests, then one every two minutes). The current values are never
  returned. **The call lasts until the person answers or the card expires**
  (Astra's confirmation timeout, at least 30 s, 120 s by default); the SDK puts
  no deadline on it. At most `limits::SETTINGS_CHANGE_MAX_CHANGES` (8) changes
  and a reason of `limits::SETTINGS_CHANGE_REASON_MAX_CHARS` (140) characters,
  both new rows of `spec/limits.yaml` — the SDK checks neither; the daemon is the
  authority, refuses past them and never cuts. Needs the new
  **`request_settings_change`** permission (not high-risk, not refused to a local
  import: each request is a card the person answers) and an account that opens
  Astra. A DEFAULT `Host` method, like `speak`: the scoping wrapper, `HostClient`
  and both testing hosts override it, and
  `tests::the_scoping_wrapper_forwards_settings_requests` /
  `…every_in_repo_host_answers_settings_requests_without_the_default` fail for
  one that forgets. Testing: `RecordingHost::set_settings_change_response(..)`
  (applied by default) and `settings_change_requests()`;
  `Recorded::settings_change_requests()`;
  `MockDaemon::set_settings_change_response(..)` and `settings_change_requests()`.
  `HOST_RPCS` gained `request_settings_change`.

- **A plugin can offer the person a command to keep** (Astra `c42d091b2`, branch
  `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built with the
  `plugin-requests` build feature takes offers, a newer one without it answers
  `Refused` with the code `not_compiled`, and an older one fails the call with
  `UNIMPLEMENTED`): `Host::propose_command(key, command_json, reason)` /
  `HostClient::propose_command(..)` → `proto::PluginProposeCommandResponse`.
  `command_json` is ONE portable command as JSON, read by the Workshop's own
  reader (strict JSON, known action and trigger types, the local members
  dropped) and allowed to use Astra's built-in actions and triggers and this
  plugin's own — never another plugin's (`foreign_plugin`); `key` is the
  plugin's own name for it (1-64 of `a-z A-Z 0-9 . _ -`), and the same key
  offered again updates the same command. The person sees a card naming the
  plugin and the command with `reason`, and keeps it only from Astra's Workshop
  sheet — every trigger and step shown, an Enable switch. Read `outcome()`:
  `PluginProposeCommandOutcome::Saved` (with `enabled`: whether the command is
  on after it was kept), `Unchanged` (what is kept under the key came from this
  very offer, also after the person edited it; nobody was asked), `Declined`
  (now, or this very command before, until Astra restarts — record it and do not
  offer it again unasked), `TimedOut`, or `Refused` with `code` (`not_compiled`,
  `locked`, `invalid_key`, `reason_too_long`, `too_large`, `invalid_command` —
  its `error.message` usually leads with the Workshop's `E_COMMAND_*` code —,
  `foreign_plugin`, `busy`, `rate_limited`, `stopped`, `stale`, `write_refused`)
  and `error: Some(PluginError)` — `retry_after_ms` with `rate_limited` (a burst
  of two offers, then one every two minutes; an offer that asks nobody spends
  nothing). **The call lasts until the person answers or the card expires**; the
  SDK puts no deadline on it. Offer one command at a time: a second offer while
  one waits is `busy`. At most `limits::PROPOSE_COMMAND_MAX_BYTES` (1 MiB) of
  JSON and a reason of `limits::PROPOSE_COMMAND_REASON_MAX_CHARS` (140)
  characters, both new rows of `spec/limits.yaml` — the SDK checks neither; the
  daemon is the authority, refuses past them and never cuts. Needs the new
  **`propose_commands`** permission (**high-risk**: its own consent checkbox,
  because a kept command runs later, on its triggers, never at the person's own full trust: Astra asks before each dangerous action it takes (a shell command, say); not refused
  to a local import — the sheet is the decision) and an account that opens
  Astra. A DEFAULT `Host` method, like `request_settings_change`: the scoping
  wrapper, `HostClient` and both testing hosts override it, and
  `tests::the_scoping_wrapper_forwards_command_offers` /
  `…every_in_repo_host_answers_command_offers_without_the_default` fail for one
  that forgets. New helper **`commands_from_astra_file(text)`** →
  `Vec<serde_json::Value>`: the commands of a `.astra` file Astra exported
  (`"astra-commands"` or `"astra-group"`, `version` a number), each without
  `source_id` and the portable command's local members (`id`, `created_at`,
  `updated_at`, `group_id`, `enabled`, `marketplace_source`, `catalogue_source`,
  `plugin_source`); any other shape is an error naming what is wrong. Held to
  `testdata/astra-file/vectors.json`, which the Python and TypeScript SDKs read
  too. Testing: `RecordingHost::set_command_offer_response(..)` (saved and
  switched on by default) and `command_offers()`; `Recorded::command_offers()`;
  `MockDaemon::set_command_offer_response(..)` and `command_offers()`.
  `HOST_RPCS` gained `propose_command`.

### Changed (Astra `d6fc58808`, no SDK change needed)

- **`auth_changed` is narrowed.** A plugin granted the event used to receive the
  account's own id, the person's display name and their plan. It now gets
  `authenticated`, `authorized`, `timestamp` and `account_id` — this plugin's
  pseudonym for the account, the value `get_user_identity()` answers, and `""`
  unless the plugin holds `read_user_identity` and the account opens Astra.
  `user_id` and `user_name` arrive as `null` and `subscription_tier` as `""`,
  so a parser written for the old shape keeps parsing; none carries a value.

### Deprecated

- **`DaemonClient`** (`#[deprecated(since = "0.7.5")]`), removable in **0.9.0**
  at the earliest. It has done nothing since SDK 0.5.0: Astra accepts a plugin's
  session token on `PluginHostService` only, so every call it makes is refused.
  Use `ctx.host()` — `send_chat_message`, `speak`, `get_user_identity`, and
  `subscribed_events()` for the event stream. Nothing is removed; the runner
  still builds it for a `client` plugin, so `ctx.daemon()` is unchanged.
- **`Host::speak` / `Host::stop_speaking` share their names with `Daemon`'s.**
  Calls through `ctx.host()` and `ctx.daemon()` are unaffected; a type of your
  own that implements BOTH traits and calls `x.speak(..)` on the concrete type
  is now ambiguous (E0034) — write `Host::speak(&x, ..)`.

### Changed (BREAKING for a struct literal — a pre-1.0 minor break)

- `AiModelInfo` gained a public field, `hints: Option<AiModelHints>`, so code
  that builds one with a struct literal (`AiModelInfo { id, name }`) no longer
  compiles: add `hints: None`, or use `AiModelInfo::new(id, name)`, which is
  unaffected. Nothing was removed or renamed, and no trait method changed.
- `ToolDef` gained a public field, `wants_attachments: bool`, for the same
  reason: a `ToolDef { name, description, parameters_json }` literal no longer
  compiles. Add `wants_attachments: false`, or use `ToolDef::new(name,
  description).with_schema(..)`, which `#[tool]` expands to and which is
  unaffected.

### Un-deprecated

- `AiGetModels` / `ai_models()` — deprecated in 0.6 with removal planned for
  0.8, because no daemon asked. Astra asks now; the deprecation is withdrawn
  (`spec/hooks.yaml`: `routing: live`), and nothing is removed in 0.8.

## [0.7.4] — 2026-10-24

Generated code only: the protocol slice is re-synced with Astra's
microphone-check screen and the M5 reshape of the edition move
(RU_MOVE_PLAN.md §12.11), a second resync inside this same unreleased window,
Astra main `4eac0f5fc` — per-conversation permission modes and the
image-generation model picker — a third, Astra main `cdd9bf6d3` — the
Workshop door's retry state and the edition's legal-page links — and a
fourth, Astra main `489bb03be` — the Stop button on a delegated agent's own
card and that run's token cost once it finishes — a fifth: the reset
button on a Voice settings section (`ConfigService.ResetSettingsGroup`), the
wake chime's volume and a catalogue listing's star histogram — and a sixth,
Astra main `3dc097c5e` (`origin/release/0.2.7-final`) — the native overlay's
build-selected backend and the companion music sensor's per-source
music/not-music rules. Nothing in this crate's hand-written surface changed.

Between `sdk-v0.7.3` and this release the protocol gained 32 fields on 12
messages that already existed, 18 new messages and 9 new rpcs.

Nothing in the authoring API was removed, narrowed or renamed, so this is the
patch slot per [`docs/en/versioning.md`](../docs/en/versioning.md): *minor may
break source compatibility, patch is bug fixes and additions only*. Code
written against 0.7.3 compiles unchanged unless it does one of two things,
both in the generated `astra_plugin_sdk::proto` module and neither of them in
anything `astra-plugin new` writes:

- **An exhaustive struct literal of `MoveOfferResponse`.** It gained six
  fields — `title`, `body`, `button`, `linux_line`, `linux_command`,
  `download_url` — replacing the ask mode's `mode` / `offer_text` /
  `consent_text` / `problem` / `pressed_at` / `offer_sha256` /
  `consent_sha256` (now `reserved`, never to be revived with a different
  meaning). A literal that lists every field and has no
  `..Default::default()` fails with `E0063 missing fields`; the form
  `astra-plugin new` writes is unaffected. `MoveOfferResponse` is
  Astra-internal — the edition-move screen's own message — and no example or
  test in this crate constructs or destructures one.
- **A call to `CoreServiceClient::accept_move` / `::stay_in_edition`, or a
  hand-written implementation of the generated `CoreService` server trait
  that relied on either.** Astra's edition move is now automatic and only
  TOLD (a notice, one button), so `AcceptMove`, `StayInEdition` and their
  messages `AcceptMoveRequest` / `MoveActionResponse` are gone from the
  protocol. Grepped all three SDKs for `accept_move` / `AcceptMove` /
  `stay_in_edition` / `StayInEdition` before the sync: no hit outside the
  generated client/stub methods themselves — neither rpc was ever wrapped by
  this SDK's `DaemonClient`, so the drop reaches no plugin's source. The
  protocol integer stays `1` for the same reason: it bumps when the plugin
  contract changes in a way an SDK must notice, and this one does not.

### Added
- **`VoiceService` gained three rpcs for the microphone-check screen** —
  `StartMicCheck`, `GetMicLevel`, `StopMicCheck` — with `MicCheckResponse` /
  `MicLevelResponse`. They measure the same capture listening uses (AstraAudio
  + echo cancellation + noise suppression) without changing the listening
  state; the check is leased and stops itself when unpolled. Generated-type
  changes only — this crate wraps no new hook for them.
- **`ChatService` gained three rpcs for a conversation's permission mode** —
  `GetConversationPermissions`, `SetConversationPermissionMode`,
  `RevokePermissionGrant` — with `ConversationPermissionsRequest`/`Response`,
  `SetConversationPermissionModeRequest`, `RevokePermissionGrantRequest`,
  `PermissionModeOption` and `PermissionGrant`. A pinned mode overrides the
  global one for one conversation; an empty mode clears the pin and inherits
  it again. `ConversationEventMsg` gained a matching
  `ToolPermissionEvaluatedEvt` oneof event, plus `AutomationToolTraceEvt` and
  `AssistantImageEvt` (a bounded preview of a picture the assistant drew,
  display-only — the cross-turn history rebuild skips it).
  `ToolConfirmationRequestedEvt` gained `arguments` (the admitted arguments
  after scope/path/shell binding). Generated-type changes only — this crate
  wraps no new hook for any of them.
- **`ConfigService` gained `GetImageModels`** for the image-generation model
  picker, with `GetImageModelsRequest`/`Response` and `ImageModelInfo`.
  `AiSettings` gained `approval_provider`/`approval_model` and
  `image_provider`/`image_model`, all four `optional` so a client built before
  this sync leaves them alone instead of writing `""` over a saved choice.
  `SafetySettings` gained `permission_mode`; `TestAiProviderResponse` gained
  `is_active_config`. Generated-type changes only.
- **`PluginBrowseResponse` gained `access`/`access_retry_after_ms`** for the
  Workshop door's catalogue-refusal state (`""` open, `"sign_in"`,
  `"not_owner"`) and the Retry button's one-per-minute renewal backoff in
  milliseconds. `CoreStateResponse` gained `legal_pages`, the edition's
  `OpenSitePage` names for Settings → About (`["eula","privacy","offer"]` in
  the RU edition, empty in INTL). `MoveOfferResponse` gained `more_label`,
  the move notice's "more about the move" link text. Generated-type changes
  only — this crate wraps no new hook for any of them.
- **`ChatService` gained `StopAgentRun`** — the Stop button on one delegated
  agent run's own card, independent of `StopGeneration`: a run outlives the
  turn that started it, so the turn's Stop never reaches it. New messages
  `StopAgentRunRequest`/`StopAgentRunResponse`. `SubagentActivityEvt` gained
  `run_id` (what the card's Stop sends), `label` (the run's short title) and,
  on `phase="finished"` only, its measured cost —
  `input_tokens`/`output_tokens`/`cached_input_tokens`/`reasoning_tokens`/
  `rounds_measured` (`rounds_measured = 0` means unmeasured). `phase` also
  gained the value `"queued"` (doc comment only — still a plain string on the
  wire). Generated-type changes only — this crate wraps no new hook for any
  of them.
- **`CoreStateResponse` gained `overlay_backend`** — the native overlay's
  build-selected implementation (`"slint"` in ordinary builds, `"island"`
  only with the explicit island build feature), independent of the user's
  overlay enable setting. `CompanionMusicSettings` gained `source_rules`
  (a `map<string, string>` of source key -> `"music"`/`"not_music"`, written
  only by the UI; absent means `"auto"`) and `seen_sources` (the players
  that have actually played while the sensor listened, written only by the
  daemon), with the new message `CompanionMusicSource`. Generated-type
  changes only — this crate wraps no new hook for any of them.

## [0.7.3] — 2026-10-16

Additive: the `music_provider` and `web_search` capabilities, a knob for
provider settings fields, and desktop-widget UI calls now carry their
instance context. All four landed on master directly, without a version bump
or a CHANGELOG entry — couplings C4 caught it.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.7.2 compiles unchanged.

Between `sdk-v0.7.2` and this release the protocol gained 38 fields on 19
messages that already existed, 34 new messages and 11 new rpcs and removed or
renumbered nothing.

### Added
- **`PluginCapability::handle_widget_ui_call`**, with a `WidgetContext`
  (`widget_id`, `instance_id`, `format_id`, `view_id`, `preview`, `active`,
  `width`, `height`, `config_json`) naming which desktop-widget instance made
  the call. `handle_ui_call` (no context) is still the default a plugin
  overrides for its own UI iframe; `handle_widget_ui_call` defaults to calling
  it, so an existing handler keeps working unchanged. The new
  `PluginUiCallRequest.widget_context` field (proto field 3) is `None` for a
  caller that predates it.
- **The `music_provider` capability** (`astra_plugin_sdk::music`). Return a
  `MusicPublisher` from `PluginCapability::music_publisher` and `publish` the
  whole set of services and sessions whenever it changes; the runner serves
  `MusicSubscribe` from it (at once, on every publish, every
  `MUSIC_SNAPSHOT_HEARTBEAT_SECS`). The answering hooks are `music_control`
  (required), `music_get_queue`, `music_search` and `music_play`; an `Err`
  that downcasts to `MusicRefusal` travels in the response body. A session key the plugin never published is answered `not_found` before the hook runs.
  The macro infers `music_provider` from any of them.
- **The `web_search` capability: `PluginCapability::web_search`.** A plugin
  can be a web search provider the user picks for the assistant's
  `web_search` tool (Astra 0.2.7; set `min_astra_version`). The hook takes a
  `WebSearchRequest` (`query`, `count` clamped to `1..=10`, a
  `WebSearchFreshness`, `country` and `language` as `Option`s) and returns
  `anyhow::Result<WebSearchResponse>`: `WebSearchResponse::hits(..)` of
  `WebSearchHit`s, or `WebSearchResponse::refuse(WebSearchErrorCode::…, msg)`
  (`.with_retry_after(secs)` for `RateLimited`). A refusal travels in the
  response body, never as a status, so the daemon can fall back on `Quota`
  instead of reading the plugin as broken; the SDK cuts hits to `count`. The
  default answers `UNIMPLEMENTED`, `#[hook] web_search` is in the macro's hook
  table (it infers `web_search`), and the testing `Harness` gained
  `web_search(req)`. Guide: `docs/en/web-search-plugins.md`. The protocol slice
  is re-synced with Astra for it, which also brings the island-presence,
  clipboard-history, shelf and battery messages the daemon added since 0.7.2.
- **`FieldDef::with_advanced()`** marks a provider settings field as a tuning
  knob, and Astra's Voice page folds it behind *Advanced settings*. The wire
  field (`FieldDefinitionMsg.advanced`, 18) has existed since the daemon learned
  to fold built-in knobs; no SDK offered a way to set it, so a plugin's provider
  fields were always drawn in full.
- The protocol slice is re-synced once more: `CoreStateResponse.island_compiled_in`
  (the `island` build feature), `ConfigService.SaveWidgetPanel` with
  `WidgetPanelSettings`/`SaveWidgetPanelRequest`, and weather forecast fields
  (`CurrentWeatherResponse.apparent_temperature`,
  `DayForecastEntry.precipitation_mm`/`sunrise`/`sunset`,
  `WeatherForecastResponse.today`) — generated-type changes only, nothing in
  this crate's hand-written surface.

## [0.7.2] — 2026-10-04

Two additions, a fix, Kazakh plurals, and the protocol re-synced with the
daemon. The re-sync retypes one method on a generated client that no plugin can
call; it is under *Changed (breaking, generated code only)* below.

Nothing in the authoring API was removed, narrowed or renamed, so this is the
patch slot per [`docs/en/versioning.md`](../docs/en/versioning.md): *minor may
break source compatibility, patch is bug fixes and additions only*. Code written
against 0.7.1 compiles unchanged unless it does one of three things, all in the
generated `astra_plugin_sdk::proto` module, and none of them in anything
`astra-plugin new` writes:

- **An exhaustive struct literal of a generated message.** Between `sdk-v0.7.1`
  and this release the protocol gained 49 fields on 26 messages that already
  existed, 25 new messages and 11 new rpcs; it retyped 1 rpc and removed or
  renumbered nothing. A literal that lists every field of one of those 26
  messages and has no `..Default::default()` fails with `E0063 missing fields`.
  `FieldDef` is one of them: it is the generated `FieldDefinitionMsg`, and it
  gained `advanced`. The same literal with `..Default::default()` compiles, and
  it is the form `astra-plugin new` writes. [`docs/en/versioning.md`,
  *Generated protocol types*](../docs/en/versioning.md#generated-protocol-types)
  says why a new proto field is an addition and not a break, and the scaffold's
  `astra-plugin-sdk = "0.7"` pin goes on accepting this release.
- **A hand-written implementation of a generated server trait for
  `CoreService`, `ConfigService` or `VoiceService`.** Those three gained the 11
  rpcs, and an implementation without them fails with `E0046`. They are the
  daemon's own services and a plugin is never their server, so only a mock
  daemon in somebody's tests would have one.
- **A call to `PluginServiceClient::update_plugin`**, which is retyped. See
  below.

### Changed (breaking, generated code only)
- **`PluginService.UpdatePlugin` takes an `UpdatePluginRequest` and answers an
  `UpdatePluginResponse`** (Astra CLIENT-97, taken in `40c32ee`). It was
  `UpdatePlugin(PluginIdRequest) returns (PluginStatusMsg)`. So
  `proto::plugin_service_client::PluginServiceClient::update_plugin` now takes
  `UpdatePluginRequest { plugin_id, acknowledged_unreviewed_version }` and
  returns `UpdatePluginResponse { plugin, not_reviewed_version }`. Code that
  passed a `PluginIdRequest` or read a `PluginStatusMsg` back no longer
  compiles, and neither does an implementation of the generated
  `PluginService` server trait. The request is wire-compatible, because its
  field 1 is still `plugin_id`. The response is not: its field 1 was
  `PluginStatusMsg.id`, a string, and is now the embedded `PluginStatusMsg
  plugin`. The daemon applies an update to a release Astra moderators have not
  reviewed only when `acknowledged_unreviewed_version` names that version.
  Otherwise it sets `not_reviewed_version` and touches nothing.

  `docs/en/versioning.md` files a retyped generated type under *minor*. This one
  ships in a patch anyway, for two reasons. No plugin can call `PluginService`:
  the daemon refuses a plugin's identity on every path outside
  `/astra.PluginHostService/` (the firehose fix below is that same refusal), and
  nothing in this repository calls `UpdatePlugin`. And the old signature
  describes a wire that the daemon on Astra main no longer speaks, so a 0.7.1
  client calling that daemon would misread the answer anyway.

### Fixed
- **The chat firehose retried a refusal that cannot change, every two seconds,
  for the life of the plugin.** The daemon registers every plugin as a plugin
  client and refuses that identity on any gRPC path outside
  `/astra.PluginHostService/`, so `on_conversation_event`'s stream answered
  `PERMISSION_DENIED` on every reconnect and wrote the same line into the log
  pane a user opens to find out what is wrong. The runner now says so once,
  names the path that does work (`Host::send_chat_message`, permission
  `send_chat_message`), and stops; `UNIMPLEMENTED` stops it too. Every other
  code is still retried, `UNAUTHENTICATED` included. The predicate reads the
  gRPC code, never the daemon's wording (`00624d4`).

### Which conversation called you

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md). Code written against 0.7.1
compiles unchanged.

#### Added
- **`Invocation`**, re-exported from the crate root and the `prelude`, reached
  through **`PluginContext::invocation()`**. Inside a tool call or an action
  that a conversation's assistant turn made, `.conversation()` on it is a UUID
  you MAY store — across restarts — and pass back as `send_chat_message`'s
  `conversation_id` to answer in that same chat, as yourself. `#[non_exhaustive]`,
  because a second per-invocation fact is already planned upstream.
- **`Harness::call_tool_from` / `execute_action_from`** and
  **`WireHarness::call_tool_from` / `execute_action_from`**, so a test can send
  a conversation the way the daemon does. The wire pair puts a real
  `PluginInvocation` on a real request; the level-1 pair scopes the context
  directly. Passing `None` sends the invocation-that-names-nothing, a shape no
  ordinary call site can produce.

#### Changed
- `Host::send_chat_message`'s documentation retracts *"do not store one and send
  it back later"* and names the deadlock that replaces it: **never await a send
  into the conversation that is calling you, from inside that call.** That
  conversation is still running the turn waiting for your answer, so your
  message queues behind it and the call times out. `tokio::spawn` and return —
  `examples/dice-roller`'s `roll_and_announce` is the shipped idiom.
  The four gone-conversation answers are written down there too.
- A sentence about where a fired trigger's output lands said "the conversation
  the user is actually looking at". It says "the conversation that made the
  call", which is the claim the daemon's lease actually supports — and the
  difference matters now that a plugin can be told a conversation that is not on
  screen.

#### Notes
- **`None` is the ordinary answer, and never a cue to guess.** It covers a call
  no conversation made, a call whose cause the daemon holds no lease for (a
  nested sub-agent, or a command's *send to AI* step), and a daemon older than
  the field. All three arrive identically. There is no "the conversation the
  user is looking at" API, on purpose.
- An empty `conversation_id` normalises to `None` at the boundary. `""` is how a
  daemon spells "not from a conversation" in a message it still sends.
- `protocol` stays **1**. The field is additive and the number is a handshake,
  not a behaviour switch.

#### Notes (event vocabulary)
- **`update_state_changed` is accepted in a `subscribe_events` allowlist and
  never delivered.** It is a real member of the event enum, so naming it passes
  every gate on this side, and then nothing arrives — the plugin waits for ever
  with no error to say why. It is the doorbell for the update block of
  `GetState`, and a plugin token cannot call `GetState`, so the ring would carry
  only the timing of somebody's sign-in and button presses. Withheld on purpose.
  Nothing here can warn you: `types` is free-form strings on this side and the
  vocabulary lives in the daemon. See
  [`docs/en/3-reference/permissions.md`](../docs/en/3-reference/permissions.md).

### Action and trigger types are built the way everything else here is

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.7.1 compiles unchanged, and the scaffold's `astra-plugin-sdk = "0.7"` pin
goes on accepting this one.

`ActionTypeDef` and `TriggerTypeDef` are re-exported prost structs, so every
field was always reachable — with a struct literal and `..Default::default()`,
which is what the examples showed and therefore what everybody wrote. Nothing
was ever offered by autocompletion, and one field in particular went unnoticed
for it: `icon_svg`, the glyph the step wears in the user's command editor. A
plugin that never set it contributed steps that drew nothing at all.

Astra now falls back to the plugin's own icon, and then to a generic plugin
mark, so no step is blank any more. This is the other half: making the field
findable.

#### Added
- `ActionTypeDef::new`, `.with_icon_svg`, `.with_fields`, `.with_ai`,
  `.with_platforms` and `.unfinished`, matching the builders `UiContribution`
  and `FieldDef` already had.
- `TriggerTypeDef::new`, `.with_icon_svg` and `.with_fields`.

`with_icon_svg` takes whole SVG markup, not a path string. Give it a `viewBox`
and no `width`/`height` — Astra sizes it, and the three surfaces it is drawn on
are not the same size — and paint with `currentColor` so it follows whatever
each surface tints its icons. The markup is sanitised before it renders, so
scripts, event handlers and external references are stripped rather than
refused: keep it a plain line drawing.

The struct literal still works and is not deprecated. `#[action(icon = "…")]`
is unchanged and has carried an icon since 0.7.0.

### Kazakh plurals

- **`plural` knows `kk`** (`bc0e075`). Astra main accepts Kazakh as a UI
  language, so a daemon built from it may tell a plugin `"kk"` through
  `PluginContext::language()` and `on_language_changed`, and `locales/kk.json`
  is a locale like any other. `plural::category("kk", n)` is `"one"` for exactly
  1 and `"other"` for everything else, zero included: CLDR's rule, the same
  shape as German. `plural::categories("kk")` is `["one", "other"]` and
  `plural::is_declared("kk")` is `true`. In 0.7.1 `kk` was undeclared, so
  `I18n::tn` resolved every Kazakh count, 1 included, to `<key>.other`, and
  `I18n::load_errors()` reported a `locales/kk.json` as a file nothing would
  ever select. Give a Kazakh plural key a `.one` and an `.other`.
  `plural::SPEC_SHA256` changes with the table.

### The protocol, re-synced with the daemon

`proto/plugin.proto` is the daemon's plugin-facing slice, and this crate
compiles all of it into `astra_plugin_sdk::proto`. Nine commits re-synced it
after `sdk-v0.7.1`, from `0d3174b` to `d72aa0a`; two of them changed only
comments. `protocol` stays **1**, and the 35 hooks in `spec/hooks.yaml` did not
move.

The counts above come from parsing `proto/plugin.proto` at the tag and in this
tree. A field is keyed by its number within its message and a message by
its name, and map-entry types are left out. protoc's own descriptors give the
same numbers at every one of those commits. `python3
tools/check-protocol-counts.py --count sdk-v0.7.1` prints them, and coupling
C39 fails when the sentence above stops matching the proto.

**What reaches a plugin.** These are the changes to messages that
`PluginHostService` and `PluginCapabilityService` carry:
- `PluginInvocation`, as field 3 of `PluginCallToolRequest` and
  `PluginExecuteActionRequest`. *Which conversation called you*, above, is built
  on it.
- `FieldDefinitionMsg.advanced = 18`, which this crate re-exports as
  `FieldDef`. A config or action field can set `advanced: true` to say it is a
  tuning knob, and the client then folds it behind its *Advanced settings*
  disclosure while the user's `general.hide_advanced_settings` is on.
- `SttLoadRequest.model_id = 3` and `language = 4`: the catalogue id of a
  downloadable voice bundle, and the recognition language the daemon resolved.
  **This SDK does not pass them on yet.** `PluginCapability::stt_load` receives
  the crate's own `SttLoadRequest`, which still carries only `model_path` and
  `use_gpu`, as in every release so far.

**Everything else is on the daemon's own services:** `CoreService`,
`ChatService`, `VoiceService`, `CommandService`, `ConfigService` and
`PluginService`. A plugin's token cannot call them. They are listed here so
that a reader of `astra_plugin_sdk::proto` knows what the new types are.
- **The review mark** (Astra CLIENT-97, `40c32ee`). `review` on
  `PluginRegistryEntry` (23), `PluginUpdateInfo` (6) and `PluginStatusMsg` (22,
  with `update_review` 23) is `"reviewed"`, `"not_reviewed"`, or `""` when the
  catalogue carries no mark. Also
  `ResolvePendingUpdateRequest.acknowledged_unreviewed_version = 4`, and
  `UpdatePlugin`'s new request and response (above).
- **An install is pinned to the release its consent sheet showed**
  (`8b02ce4`). When `InstallPluginRequest.expected_version = 5` is set, the
  daemon refuses the install if the catalogue now offers another release.
- **Downloadable voice models and wake-word providers** (`d72aa0a`). Seven
  `VoiceService` rpcs: `GetVoiceModels`, `DownloadVoiceModel`,
  `DeleteVoiceModel`, `GetVoiceModelDownloadProgress`,
  `CancelVoiceModelDownload`, `SetVoiceModel` and `GetWakewordProviders`. Their
  nine messages are `VoiceModelsRequest`, `VoiceModelRequest`,
  `VoiceModelManagerRequest`, `VoiceModelSelectionRequest`, `VoiceModelInfo`,
  `VoiceModelsResponse`, `WakewordProviderInfo`, `WakewordProvidersResponse` and
  `StatusResponse`. Also `VoiceSettings.wake_word_listen_secs = 30` and
  `triggered_silence_until_first_word = 31`, `SttProviderInfo.config_source =
  7`, and `ReportPluginResponse.report_page_url = 5`. **A wake-word plugin uses
  none of these.** It declares `wakeword = true` in `[capabilities]` and
  answers `status`, `process-audio` and `reset-audio` through `CallFromUi`,
  which in this crate is `handle_ui_call` or `#[ui_call]` methods. No hook was
  added for it. [`docs/en/wakeword-plugins.md`](../docs/en/wakeword-plugins.md)
  has the three request and response shapes.
- **Companion settings** (`c496fa5`, `fa4dcdb`). `SettingsResponse` gained
  `companion_animation`, `companion_music` and `companion_app_icon` (19 to 21),
  with `CompanionAnimationSettings`, `AnimationRuleMsg`,
  `CompanionMusicSettings` and `CompanionAppIconSettings`.
- **The 0.2.6 update arc** (`121081d`). Fifteen `update_*` fields on
  `CoreStateResponse` (9 to 23), and `AstraEvent.update_state_changed` with its
  empty `UpdateStateChangedEvent`. That event is accepted in a
  `subscribe_events` allowlist and never delivered; see *Notes (event
  vocabulary)* above.
- **The rest** (`0d3174b`, `c496fa5`). `CoreService.CollectLogs` and
  `GetLogLocation` (`LogBundleResponse`, `LogLocationResponse`);
  `ConfigService.StartIndexer` and `RescanIndex` (`StartIndexerResponse`);
  `AiSettings.custom_models` (`CustomAiModelMsg`);
  `GeneralSettings.hide_advanced_settings`; `AstraEvent.companion_status_changed`
  and `conversation_deleted` (`CompanionStatusChangedEvent`,
  `ConversationDeletedEvent`); `ConversationEventMsg.context_load` and
  `history_compacted` (`ContextLoadEvt`, `HistoryCompactedEvt`);
  `FirehoseEventMsg.backlog`; `code` on `ErrorEvt` and `NotificationEvent`;
  `Conversation.is_generating`;
  `SubmitUserMessageResponse.replaced_conversation_id`; `priority` on
  `CommandDefinition`, `CreateCommandRequest` and `UpdateCommandRequest`; and
  `VoiceSettings.wake_chime_enabled`.

## [0.7.1] — 2026-08-24

Additive. A plugin can now translate its own runtime strings, and mark the ones
the daemon renders, without hand-rolling either.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.7.0 compiles unchanged.

### Added
- **`astra_plugin_sdk::key`**, re-exported from the crate root, the `prelude`
  and `compat`. It marks a string the DAEMON renders — an action label, a
  config-field title, a `[ui]` label — as a `$key` reference into your
  `locales/`. `ctx.i18n()` is the other plane and resolves in your process; the
  two are not interchangeable and [the reference
  page](../docs/en/3-reference/localisation.md) is the table of which surface
  resolves from which daemon.
- **`PluginContext::i18n`** — this plugin's `locales/`, read once on first use
  and kept on the context's current language. `set_language` now moves it too,
  so a handler never has to call `I18n::set_language` itself and a plugin that
  never heard of `OnLanguageChanged` still follows the user.
- **`I18n::discover`** — find `locales/` from `ASTRA_PLUGIN_DIR`
  (`i18n::PLUGIN_DIR_ENV`) or the executable's directory, rather than from
  whatever the process's cwd happens to be.
- **`I18n::load_errors` and `I18n::source_dir`** — `load` still never fails, but
  a locale file that would not parse is now nameable instead of silently absent.
- **`I18n::has`** — is this key translated in the active language or in English.
- **`I18n::ta`** — named placeholders, `{name}`. A name with no argument is left
  standing, because a half-formatted sentence is easier to see than a blank.
- **`I18n::tn`** — CLDR plurals. Resolves `<key>.<category>` for the active
  language, then `<key>.other`, then `<key>`. `{n}` is **not** substituted for
  you: a count that formats itself is a count you cannot localise.
- **`I18n::count_prefixed`** — how many distinct keys begin with a prefix,
  across the union of every loaded locale. Union and not the active language, so
  a half-translated locale cannot change a count your own logic depends on.
- **`astra_plugin_sdk::plural`** — the generated CLDR cardinal categories for
  the ten codes Astra accepts: `categories`, `is_declared`, `category`,
  `CATEGORIES`, and `SPEC_SHA256` of the `spec/i18n.yaml` they came from.
- **`i18n::PLUGIN_DIR_ENV`** — the `ASTRA_PLUGIN_DIR` name as a constant, so
  nobody spells it a second time.

### Changed
- `I18n::tf` now replaces **every** occurrence of `{0}`, not the first. Russian
  and Ukrainian repeat a noun in two cases routinely; the TypeScript SDK left
  the second on screen as the literal `{0}`, and this documents the Rust
  behaviour the fix aligned all three on.
- `HostClient::send_chat_message`'s `conversation_id` is documented rather than
  changed: empty means this plugin's own durable thread, an id is only ever one
  you were handed in the same exchange, and a stored id eventually names a
  conversation that is gone.

### Compatibility

`PROTOCOL_VERSION` is unchanged at `1`. A plugin that ships no `locales/`
directory is unaffected: `I18n::discover` finds nothing, `has_locales` is
`false`, and `t` returns the key exactly as before.

## [0.7.0] — 2026-08-16

A trigger a plugin fires from inside a call now names the call that caused it.

A plugin action runs inside a command run the user started by typing. When the
plugin fires a trigger, that starts a second run — and until now the second run
had no idea what caused it, so its output was filed into a fresh conversation
the user never saw. With two chats driving one plugin at once, nothing on the
wire told them apart.

The daemon mints a lease when it calls into a plugin and carries it as
`x-astra-cause`; the SDK echoes it back when the plugin fires. Nothing here
invents a value, and nothing sends the key when it was not handed one.

### Changed (breaking)
- **`CommandTriggeredEvent::trigger_text` is gone**, because the daemon no
  longer sends it. It was the phrase the user typed or spoke — or, for a
  plugin's own fire, the whole payload it sent — delivered to every plugin that
  declared `command_triggered`. Asking to hear that commands run is not asking
  to hear what the user said, so the daemon narrows this event now and the
  field has no place on the wire to ride in. Keeping the struct field would
  have deserialized `""` on every event forever, which is the same "looks like
  an answer" failure `variables` had before it.
- **`CommandTriggeredEvent::command_name` is now `""` unless YOUR fire started
  the command.** A command's name is the user's own writing. The key is always
  present, so the shape you deserialize does not depend on who is reading.
- **`CommandCompletedEvent::command_name` is now `""` for everybody.** That
  event carries nothing that says whose fire it was, so there is no reader the
  daemon can safely give the name to. Correlate on `command_id`.

### Added
- `CommandTriggeredEvent::trigger_type` — WHICH doorbell rang, as a machine
  identifier: `text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, or
  `plugin__<id>__<event>` for a plugin's own trigger.
- `CommandTriggeredEvent::run_id` — the run the fire started, so it can be
  joined to the later `command_completed`.
- `CommandTriggeredEvent::fired_by` — `Some(id)` only when the fire was yours,
  so it never enumerates the plugins installed on the machine.
- `Host::fire_trigger_caused_by`, defaulted, so an impl written before leases
  existed keeps compiling.
- `PluginContext::scoped_host` and `for_invocation`, which wrap the host in a
  `CausalHost`. The cause rides inside the `Arc<dyn Host>` rather than in a
  task-local, because the shipped idiom clones the host into a `tokio::spawn`
  and a task-local does not cross that.
- Generated limits for the invocation lease.

### Compatibility

Breaking for one payload, non-breaking on the wire. `PROTOCOL_VERSION` is unchanged at `1` — a
bump would make the daemon refuse every already-published plugin. Existing
code compiles and runs untouched: `examples/dice-roller` does not change by one
character. A plugin built against an older SDK simply drops the cause, and the
daemon treats absent, unknown, expired and exhausted the same way — the event
becomes a root event rather than an error. **Correct but unattributed, never
wrong.**

Retiring next release, named here so nobody meets it as silence: the event
types `tts_request`, `tts_stream_start`, `tts_stream_chunk`, `tts_stream_end`
and `stop_speaking`. The daemon validates a manifest's `event_types` at
registration against the live set and answers a retired one by name.

## [0.6.0] — 2026-08-11

Breaking. **Every 0.5.0 plugin is broken against the current daemon** — the
0.5.0 `HostClient` sends no `x-session-token`, and the daemon answers
`unauthenticated` to every host RPC except `Register`. Upgrade is not
optional, which is why this is a new minor rather than a patch on 0.5.0.

### Changed (breaking)
- `HostClient` can no longer be constructed directly. Registration is a
  two-step handshake the types enforce:
  `HostClient::connect_bootstrap()` → `BootstrapHostClient` (exposes
  `register` and nothing else) → `register()` consumes it and returns an
  authenticated `HostClient`. No un-upgraded, tokenless client is reachable.
- `register()` now returns `Err` when the daemon issues an empty
  `client_session_token` instead of handing back a client whose every call
  would fail `unauthenticated`.
- The runner gates `DaemonClient` creation and the chat firehose on
  `PluginCapability::is_client()`, not on the token being non-empty — the
  daemon issues a session token to *every* plugin now (SECURITY(B1)), so the
  token no longer says anything about capability. Trigger-only plugins used to
  open a `DaemonClient` they had no permission to use and reconnect it every
  2 s forever.

### Added
- **A trigger fired while handling a daemon call names the call that caused
  it.** `PluginContext::host()` now hands out a host scoped to the invocation
  the runner is dispatching, and a trigger fired through it carries that
  invocation's lease as gRPC metadata (`spec/wire.yaml`'s `x-astra-cause`).
  The daemon redeems the lease to decide which conversation the trigger's
  output belongs in — today it lands in a freshly auto-created chat the user
  never sees, and with two chats driving one plugin at once nothing on the
  wire even distinguishes them.

  **Nothing to do, and nothing to change.** The cause rides inside the
  `Arc<dyn Host>`, so the shipped idiom — clone the host, `tokio::spawn`, fire
  from the detached task — carries it with no author involvement. Rust gets a
  scoped handle rather than a task-local precisely because a
  `tokio::task_local!` does not cross that `spawn`. `ctx()`, a host stashed at
  `on_start`, or a raw `std::thread` gets the unscoped host and its fires are
  root events, which is the honest answer.

  **Inert until a daemon issues leases.** No daemon in the field does, so every
  fire today is a root event exactly as before.
- `Host::fire_trigger_caused_by`, defaulted. Plugin authors never call it; it is
  the seam the scoped host uses. An existing `Host` impl — a test double, a fake
  in another crate — keeps compiling and drops the cause, which degrades to a
  root event rather than to an error.
- `wire` module: the gRPC metadata keys, generated from `spec/wire.yaml`.
  `x-session-token` and `x-plugin-token` used to be spelled by hand in fifteen
  places across the three SDKs and the CLI. A metadata key is a map entry, so a
  misspelling is not an error — it is an absence, and absence is legal for all
  three. The typo silently removes authentication, or attribution, and says
  nothing.
- `limits`: `LEASE_TTL_SECS`, `LEASE_FIRE_GRACE_SECS`, `LEASE_MAX_FIRES` — the
  bounds the daemon enforces on a lease.
- `testing::FiredTrigger` records `caused_by`, so a plugin's own tests can
  assert *where* a trigger's output was going to land and not only that it
  fired. The struct is now `#[non_exhaustive]`: it is a record of what a plugin
  did, so a test reads its fields and never builds one.
- `auth` module: `SessionInterceptor` attaches `x-session-token` to every
  `HostClient` *and* `DaemonClient` call; `CapabilityInterceptor` checks the
  spawn-time token back on the plugin's own `PluginCapabilityService`
  (`x-plugin-token`), staged via `CapabilityAuth` /
  `ASTRA_PLUGIN_CAPABILITY_AUTH`.
  **The daemon now ships its half**: it presents the token on every call into a
  plugin and sets `ASTRA_PLUGIN_CAPABILITY_AUTH=require` on every spawn, so a
  plugin enforces with nothing to configure. Nothing here changes for an author
  — the default stays `Warn`, which is what a daemon too old to send the header
  leaves a plugin in, and that daemon has no way to say so. `astra-plugin test`
  sets the same variable and presents the same token, so a capability server
  that would refuse the real daemon fails locally instead.
- `run_with(RunConfig)` alongside `run()` — `#[non_exhaustive]` `RunConfig`
  carries `init_tracing`, `argv`, `bind_addr`, `capability_auth` and
  `capabilities`.
- The SDK filters argv down to the daemon's own flags (`--daemon-addr`,
  `--plugin-id`, `--auth-token`, `--capabilities`), so a plugin may define its
  own CLI without `Args::parse()` aborting the process.
- A failed host RPC now carries its **kind**, not just a sentence.
  `HostClient` used to `.context("FireTrigger RPC failed")` a `tonic::Status`,
  and `From<anyhow::Error> for ToolError` only looked for a `ToolError` — so
  `ctx.host().fire_trigger(..).await?` turned a daemon `PERMISSION_DENIED` into
  `ToolError::Internal`, telling the AI loop to retry a call that can never
  succeed, and put tonic's `Display` (`details: []`,
  `MetadataMap { headers: {} }`) into the text the model reads. The conversion
  now chains `ToolError` → `tonic::Status` → `Internal`, and `HostClient` maps
  the status itself, so the same line yields `UNAUTHORIZED` and one sentence.
  This is the first failure most authors meet: `[permissions]` is default-deny.

### Fixed
- **The 0.5 compatibility shim could skip `set_host` entirely**, leaving a
  legacy plugin with no host and every tool call answering whatever that plugin
  says when its host is missing. The shim delivers `set_host` once per (plugin,
  context) pair and remembered which pairs it had done in a global set keyed by
  the two *addresses*. Nothing removes from that set, so its entries outlive the
  objects they name — and the allocator hands the same blocks straight back: in a
  200-cycle build-and-drop probe the plugin/host address pair repeated **199
  times**, one distinct pair in all. So a test binary that builds one harness,
  drops it, and builds another matched the dead record and skipped the live
  plugin's delivery. The third key component is now a per-context counter, which
  cannot be recycled. Only a process that constructs more than one plugin or
  context was affected — a plugin's own test suite, and `astra-plugin test`.

### Changed (breaking) — daemon events
- `CommandTriggeredEvent::variables` is gone, replaced by `trigger_text`. The
  daemon's `AstraEvent::CommandTriggered` carries `command_id`, `command_name`
  and `trigger_text` and has never carried a variables map
  (`astra-core/src/event.rs`); `variables` was `#[serde(default)]`, so it
  deserialized to an empty map on every event and a plugin that read it read
  `{}` forever. A field that cannot be populated is worse than an absent one,
  because it looks like an answer. Read `trigger_text` instead — it is the
  utterance that matched the trigger.

### Added — the mock daemon answers for itself
- `Recorded::unauthenticated_calls()` and `MockDaemon::unauthenticated_calls()`:
  every host RPC that arrived without a valid `x-session-token`, in order.
  `astra-plugin test` asserts the list is empty over a real plugin process, so
  a host client that stops authenticating can no longer pass conformance while
  every inbound hook still answers.

### Changed (breaking) — the authoring API

Phase 5a rebuilt the surface an author actually writes against. Every 0.5 trait
impl needs edits; all of them are mechanical, and `docs/en/migration-0.6.md`
walks through them in the order the compiler reports them.

**They do not all have to happen today.** `astra_plugin_sdk::compat` is the 0.5
surface — the trait, `ToolResult` / `ActionResult` / `UiCallResult`, and
`HostClient` / `DaemonClient` as `Arc<dyn Host>` / `Arc<dyn Daemon>` aliases —
forwarded onto the 0.6 trait by a blanket impl. Changing one import line,
`prelude::*` → `compat::*`, builds an 0.5 plugin against 0.6 with deprecation
warnings and nothing else: verified on the 255-line 0.5 dice-roller, whose tools
answer and whose `set_host`-stored host still fires triggers. It is removed in
0.8. See `### Deprecated` below.

What changed and why:

- **Handlers take a `&PluginContext`.** `set_host(Arc<Mutex<HostClient>>)` and
  `set_daemon_client(Arc<Mutex<DaemonClient>>)` are **gone**. The context is
  cheap to clone, is never `None`, and carries `plugin_id`, `language`,
  `active_triggers`, `host: Arc<dyn Host>` and `daemon: Option<Arc<dyn Daemon>>`.
  From a place a parameter cannot reach, `astra_plugin_sdk::ctx()`.

  This removes a real defect, not just boilerplate. dice-roller kept the host in
  a `Mutex<Option<Arc<Mutex<HostClient>>>>` and reached it with
  `self.host.try_lock().ok().and_then(..)`; when a second tool call held the
  lock, that returned `None`, logged "host client not available yet", and fired
  no triggers at all. `Arc<dyn Host>` has no lock to lose.

  **`Host` and `Daemon` are traits.** Every method takes `&self` — the real
  implementations clone their tonic client per call, which is what tonic clients
  are for. Being traits is what makes the task-5.6 test harness possible: a
  handler can be run against a recording fake with no daemon and no socket.

- **Handlers return `Result`.** `call_tool`, `execute_action` and
  `handle_ui_call` return `Result<String, ToolError>`; `ToolResult`,
  `ActionResult` and `UiCallResult` are deleted. `ToolError` is
  `BadArguments` / `NotFound` / `NotConfigured{field}` / `Unauthorized` /
  `RateLimited{retry_after}` / `Unavailable` / `Timeout` / `Internal`, plus
  `with_doc_url`. `From` impls make `?` work on `serde_json::Error`,
  `std::io::Error`, `tonic::Status`, `anyhow::Error` and the parse errors — and
  each conversion is a claim about *which* kind the failure is, so
  `serde_json::from_str(args)?` inside `call_tool` means BAD_ARGUMENTS, which is
  the one failure the model can fix by retrying. `ActionError = ToolError`.

  Per-call failures travel **in band**: the response carries `success = false`,
  the new structured `error_detail` (`PluginError` with `config_field`,
  `retry_after_ms`, `doc_url`) *and* the old `error` string, so a pre-0.6 peer
  still gets a sentence and the AI loop still gets text to read. gRPC `Status`
  is reserved for transport and for hook absence.

  Both ends are now wired. The daemon reads `error_detail` on the tool path and
  on the UI path (`PluginManager::call_tool` /
  `call_plugin_from_ui` → `PluginCallFailure`), so the model is told the code,
  the hint and the `retry_after_ms`, and `CallPluginFromUiResponse.error_detail`
  carries `config_field` to the panel that turns it into a link to that exact
  settings field. Until that landed, everything above was populated and read by
  nobody.

- **Config is typed, and the associated type is required.**
  `type Config: DeserializeOwned` with `NoConfig` for plugins that have none —
  deliberately not an associated type default, which is unstable Rust and would
  not compile on this crate's stable edition-2024 toolchain. Implement
  `on_config(&self, ctx, cfg: Self::Config)`; `on_config_changed` defaults to
  parse-then-delegate and reports a payload that does not fit at `WARN` **and**
  as a `PluginLog` the user can see, keeping the previous config rather than
  running on half of a new one. `Config<T>` wraps `ArcSwap` for lock-free reads.

  bad-apple's twenty lines of `v.get("opacity").and_then(|n| n.as_f64())` — one
  arm per field, each silently skipping a field of the wrong type — became a
  `#[derive(Deserialize)]` and a two-line `on_config`.

- **Capabilities come from the daemon, not from introspection.**
  `discover_capabilities` is deleted. The daemon states the manifest's
  `[capabilities]` in **`ASTRA_PLUGIN_CAPABILITIES`** (comma-separated, always
  set, empty included), because `plugin.toml` is not reliably next to the
  executable — in a packaged bundle it sits at the install root while the binary
  is under `bin/`. Falls back to `RunConfig::capabilities` (which
  `#[astra::plugin]` will fill in) only when the variable is *absent*, which is
  what an Astra older than §5.4 looks like; a variable that is set-but-empty is
  the daemon saying this manifest declares none, and is obeyed.
  `--print-capabilities` prints the binary's own list and exits 0, with no
  daemon needed.

  It travelled briefly on argv as `--capabilities=a,b,c`, and that was a
  compatibility bug: the only Python SDK ever published (PyPI 0.4.0) parses argv
  with `argparse.parse_args()`, which exits 2 on an unrecognised argument before
  the plugin binds its port. Every Python plugin already installed would have
  stopped starting on daemon upgrade. An SDK still honours an explicit
  `--capabilities` if some harness passes one.

  The old behaviour inferred capabilities from which trait methods happened to
  return a non-empty vector at startup, so a plugin's advertised capability set
  could silently disagree with the manifest the user consented to.

- **Startup order is fixed:** bind → register → build ctx → `on_config` →
  `on_language_changed` → `on_start` → serve. `on_start` is new; returning
  `Err` **aborts startup** and the process exits non-zero, instead of leaving a
  plugin the daemon believes is healthy and that fails every call the same way.

- `source_id()` is deprecated — the daemon stopped filtering by source id.
- `ActiveTriggers::contains` / `update` are now synchronous (`ArcSwap`, not
  `tokio::RwLock`), and `update` is renamed `set`.
- The shutdown grace is now `limits::PLUGIN_STOP_GRACE_SECS` rather than a
  private `5`, so it cannot drift past the daemon's own grace.

### Added — hooks that had no Rust binding

- `ai_complete` (streaming), `tts_synthesize_stream`, `tts_activate`,
  `stt_load`, `stt_unload`, `stt_load_state`. A Rust plugin can now be an AI
  provider and stream TTS. The streaming hooks answer `UNIMPLEMENTED` when not
  overridden — the SDK waits for the first chunk before opening the response, so
  "this plugin has no such hook" is still expressible after the call starts.
- `HostClient::send_chat_message` and `set_theme_contribution`. `SendChatMessage`
  was bound by **no** SDK in any language, which made `client` a capability
  nobody could implement.
- `stt_transcribe` / `stt_transcribe_stream` receive `SttOptions` (the daemon's
  per-utterance language hint and wake-word bias, carried on the first audio
  chunk); `ai_complete` receives `reasoning_effort` and `show_reasoning`. All
  three were on the wire and reachable from no SDK.
- `ToolDef::new`/`with_schema`, `VoiceInfo::new`, `AudioChunk`, `AiChunk`,
  `SttLoadState`, `TtsRequest`, `SttLoadRequest` — small constructors that
  replace five-field struct literals in every example.
- `PluginContext::new` / `with_daemon` / `with_language` and `install_context`
  are public, so a harness can build one around a fake host.
- Dependency: `arc-swap`.

### Added — `astra-plugin-macros`, and a plugin that is one dependency

The §3.1 target is a plugin whose `Cargo.toml` lists **one** dependency and
whose `src/main.rs` is **12 lines**. `astra-plugin new p --lang rust` now emits
exactly that, and it builds.

- **New sibling crate `astra-plugin-macros`,** re-exported as
  `astra_plugin_sdk::astra`. It is a non-optional dependency of this crate and
  is published to crates.io from the same `sdk-v<VERSION>` tag, at the same
  version — **it must go up before `astra-plugin-sdk`**, because the SDK depends
  on it by version and `cargo publish` resolves that from the registry. The
  release workflow does this in order and waits for the index.
  - `#[astra::plugin]` on an inherent impl emits `impl PluginCapability` plus
    `impl DeclaredCapabilities`. `#[tool]` / `#[action]` / `#[ui_call]` inside it
    become the list-and-dispatch arms; `#[hook]` moves a named trait method
    across verbatim.
  - `astra::main!(P::default())` writes the tokio runtime and feeds
    `DeclaredCapabilities::CAPS` into `RunConfig::capabilities`.
  - `#[derive(PluginConfig)]` implements `json_schema()`; `#[astra::args]`
    supplies `Deserialize` + `JsonSchema` for a tool-argument struct.
  - The expansion is exactly the trait impl an author would have written, and
    every path it emits is rooted at `::astra_plugin_sdk::` — which is what lets
    the author's crate not depend on tokio, serde, serde_json, anyhow,
    async-trait or schemars. Both properties are asserted by tests in
    `astra-plugin-macros/tests/`.
- **`#[astra::args]`, and why it exists.** §3.1 writes tool-argument types as
  `#[derive(Deserialize, JsonSchema)]`. That cannot work at one dependency:
  `serde_derive` emits `extern crate serde as _serde`, which resolves only
  through the extern prelude and cannot be reached through a re-export, so a
  crate depending on `astra-plugin-sdk` alone gets ``can't find crate for
  `serde` ``. `#[astra::args]` is those two derives pointed at the SDK's copies
  of both crates, and is the form the docs should use.

  **The prelude no longer re-exports serde's derives.** It used to, twenty lines
  below a doc comment correctly explaining that a re-export cannot make them
  work — so pasting §3.1's own sample produced `` can't find crate for `serde` ``
  pointing at a Cargo.toml line the scaffold says not to add, and rustc's canned
  suggestion (`#[derive(serde::Deserialize)]`) looped back to the same note.
  `prelude::Deserialize` / `prelude::Serialize` are now placeholders that fail
  with a sentence naming `#[astra::args]` and `#[astra::config]`.
  **Migration:** either mark the type `#[astra::args]` (one line, no new
  dependency), or add `serde` to your own `Cargo.toml` and write
  `use serde::Deserialize;` — an explicit import shadows a glob one, so that
  path is unchanged.

- **`#[astra::config]`** — `#[astra::args]` plus `#[serde(default)]` at the
  container level plus `#[derive(PluginConfig)]`. A required field is right for
  tool arguments and wrong for settings: the daemon's *first* config payload to
  a freshly installed plugin is `{}`, a config type with a required field
  rejects it, and `on_config` was then never called even once — the plugin ran
  on `Config::default()` with an empty API key and failed later somewhere that
  named nothing useful. With `#[astra::config]` the empty payload always parses
  and "not configured" becomes a value you test for and answer with
  `ToolError::not_configured("api_key")`, which carries the field the UI turns
  into a link. `on_config_changed`'s warning now tells a fresh install apart
  from a malformed edit instead of claiming it is "keeping the previous config"
  when there is no previous config.

- **`#[tool]` / `#[action]` / `#[ui_call]` check the return type**, on the
  author's own `->`. Writing `-> String` — the most common signature mistake,
  because returning the string is what the handler feels like it *does* — used
  to be reported as `expected Result<String, ToolError>, found String` **on the
  `#[astra::plugin]` attribute**, eleven lines above the mistake, with a
  suggestion to wrap the attribute in `Ok(..)`. The dispatcher's type annotation
  and its JSON parse are now emitted with the handler's own spans, so the
  residue that only the compiler can catch (`anyhow::Result<String>`, a missing
  `Deserialize` on the argument type) lands on the signature too.
- **New default-on `schema` feature**, gating an optional `schemars`
  dependency. `default-features = false` drops it and turns `#[tool]` on a typed
  argument, `#[derive(PluginConfig)]` and `#[astra::args]` into compile errors
  that name the flag to flip. Nothing else changes.
- `astra_plugin_sdk::schema` (`schemars` re-export, `of` / `of_config`),
  `DeclaredCapabilities`, `PluginConfig`, `ConfigShape`, and prelude re-exports
  of `anyhow` / `tokio` / `serde_json` / `schemars`.
- The hidden `--print-capabilities` flag answers before argv is parsed and exits
  0 with no daemon, so tooling can ask a built binary what it declares. It is
  only truthful for a plugin that goes through `astra::main!`; a plugin calling
  `astra_plugin_sdk::run(P)` directly prints nothing, which tooling must read as
  "this binary does not answer", not as "this binary declares nothing".

### Added — `astra_plugin_sdk::testing`, both levels

Not feature-gated, deliberately: a `testing` feature would force a second
`[dev-dependencies] astra-plugin-sdk = { …, features = ["testing"] }` line into
every plugin's `Cargo.toml`, which breaks the one-dependency bar above. A
release build's dead-code pass removes it.

- **Level 1, in process.** `Harness::new(plugin).with_config(json!(…))
  .with_language(..).with_active_triggers(..).with_host(..).with_daemon(..)
  .start()` runs the runner's real startup order — `on_config` →
  `on_language_changed` → `on_start` — and returns a `Running<P>` exposing every
  hook the way the daemon calls it: `call_tool`, `execute_action`, `ui_call`,
  `stt_transcribe`, `stt_stream` (channel sized from `spec/limits.yaml`),
  `tts_stream`, `ai_complete`, `config_changed`, `fuzz_config`,
  `language_changed`, `active_triggers`, `event` (through the runner's own
  `dispatch_event`), `conversation_events`, `health`, `shutdown`, plus
  `wait_for_triggers` for hooks that fire from a spawned task.
- `RecordingHost` implements `Host` with `fired_triggers()` / `logs()` /
  `variables()` / `ui_pushes()` / `chat_messages()` and failure injection
  (`deny`, `fail`, `fail_next`, `fail_times`, `clear_failures`) that builds the
  error exactly as `host_client::rpc_failed` does, so a handler's `?` recovers
  the same `ToolError` kind. Injection names are validated against the host RPC
  list — a typo panics instead of arming nothing and passing.
- `h.schema("roll_dice")` returns a `ToolSchema` with `properties()` /
  `required()` / `description_of()` / `assert_is_a_parameters_object()` /
  `assert_matches::<T>()`, and `h.assert_schema_matches::<T>("roll_dice")`.
  It takes a tool NAME: a plugin declares many tools and the zero-argument form
  has no way to say which one it means.
- **Level 2, over the wire.** `MockDaemon` serves the real `PluginHostService`
  on loopback and enforces what the daemon enforces — Register is the only
  auth-exempt path, everything else needs `x-session-token`, and each rpc is
  gated on its `spec/hooks.yaml` permission, so `revoke("fire_trigger")` yields
  `PERMISSION_DENIED`. `WireHarness::start(plugin)` spawns the *actual*
  `run_with` against it and connects a client carrying the spawn token, so
  handler registration, the interceptor, descriptor mismatch and 500-slot
  back-pressure are all on the path. `registration()` is the only place a
  capability list, protocol version and SDK name are observable at all.
- **Fixtures.** Golden 16 kHz f32-LE PCM in the daemon's 1600-sample batches:
  `pcm(n)`, `utterance()`, `wake_seed_burst()` (~8 s of wake pre-roll) and
  `channel_saturating_burst()`, sized by reading
  `limits::STT_AUDIO_CHANNEL_CAPACITY` rather than a literal.
  `firehose_events()` is one complete assistant turn; `firehose_error_turn()`
  adds an error turn and an event whose oneof is empty (a daemon newer than this
  SDK). `config_fuzz()` is 15 payloads the daemon actually produces, starting
  with `{}` — a fresh install — and including the two that are not JSON.

### Added — structured logs and panic containment (§5.10)

- **`logging::layer()`** is a `tracing_subscriber` Layer forwarding events to
  the daemon as `PluginLog`; `run_with` composes it with the `EnvFilter` and
  `fmt` layers at init, and `logging::attach(host)` plugs the host client in
  right after registration. `tracing`'s five levels map to the daemon's four,
  INFO-and-above by default, overridable with `ASTRA_PLUGIN_LOG_LEVEL`. Three
  guards against the log → RPC → log loop: a task-local set for the shipper
  task, a target denylist (h2/hyper/tonic/tower/rustls/tokio/mio, matched on
  `::` boundaries so `h2o_plugin` still ships), and a bounded 256-slot queue
  with `try_send` and a `dropped()` counter — a busy handler drops lines rather
  than waiting on the daemon.
- **`panics::catch(hook, fut)`** wraps every `CapabilityServiceImpl` handler.
  `call_tool` / `execute_action` / `handle_ui_call` answer in band with a coded
  error; the discovery and lifecycle hooks answer `INTERNAL`; `health_check`
  answers `(false, "…panicked: …")`; `on_start` aborts startup with a sentence
  naming the hook and the line. Never `UNIMPLEMENTED`, which the daemon reads as
  "hook absent" and stops calling. `panics::install_hook()` runs first in
  `run_with`, chains the previous hook, and reports payload, location and
  backtrace at error level — which, once logging is attached, is a `PluginLog`
  in the user's pane.
- **`panic = "abort"` turns all of this off** and must not be set in a plugin
  profile: with it, a panicking tool takes the process down instead of returning
  an error.

### Deprecated

Everything here is removed in **0.8.0** — two minors and one quarter, the
minimum window `docs/en/versioning.md` promises. Each carries a
`#[deprecated(since = "0.6.0", note = …)]` whose note names what to use instead,
so the compiler tells you at the use site and `cargo build` still succeeds.

- **`astra_plugin_sdk::compat`** — the whole 0.5 authoring surface:
  - `compat::PluginCapability`, the 0.5 trait, with
    `impl<T: compat::PluginCapability> PluginCapability for T` forwarding every
    hook onto the 0.6 one. Replacement: the 0.6 `PluginCapability`.
  - `compat::ToolResult` / `ActionResult` / `UiCallResult`. Replacement:
    `Result<String, ToolError>`. A legacy `err(..)` becomes `ToolError::Internal`
    carrying the same sentence — 0.5 had one failure and it was a string, and
    `Internal` is the kind that promises the model nothing.
  - `compat::HostClient` / `compat::DaemonClient`, aliases for `Arc<dyn Host>`
    and `Arc<dyn Daemon>`, so a field typed `Arc<Mutex<HostClient>>` and a call
    written `host.lock().await.fire_trigger(..)` both still compile.
    Replacement: `ctx.host()` / `ctx.daemon()`.
  - `compat::*` re-exports the rest of the 0.5 prelude unchanged, so the whole
    migration is one import line. It is a **replacement** for `prelude::*`, not
    an addition: both globs in scope makes `impl PluginCapability` ambiguous
    (E0659).
  - Two things the shim deliberately does not do. `set_host` /
    `set_daemon_client` are delivered once, from whichever 0.6 hook carrying a
    context runs first — the 0.5 runner delivered them at line 223 and called
    `on_config_changed` at line 300, so the ordering an 0.5 plugin can observe is
    preserved, but a plugin that assumed the host existed before *any* of its
    code ran should read `ctx.host()`. And hooks 0.5 never had — `ai_complete`,
    `tts_activate`, `stt_load`/`stt_unload`/`stt_load_state` — stay
    `UNIMPLEMENTED` rather than answering something plausible, because the
    daemon's idle-unload timer reads `stt_load_state` and a shim that answered
    `NotNeeded` would tell it a resident model is not resident.
  - Covered by seven harness tests written *against the 0.5 trait*
    (`src/capability.rs`, `mod compat::tests`). The one that earns its keep is
    `a_streaming_0_5_recognizer_keeps_emitting_partials`: forwarding 0.6's
    `stt_transcribe_stream` to 0.5's *non-streaming* `stt_transcribe` compiles,
    passes a naive test, and silently discards every partial a real streaming
    backend emits.
- **`PluginCapability::source_id()`** — the daemon stopped filtering by source
  id; every client sees every event. Replacement: pass the id to
  `Host::send_chat_message`, or delete the override.
- **`AiGetModels` / `ai_models()`** — implemented in all three SDKs and called by
  nobody; `all_ai_providers` hardcodes `supports_model_discovery=false`, so the
  picker never asks. No replacement: nothing in the daemon asks a plugin what
  models it has, and `AiComplete` carries the chosen model on the request.
  Recorded as `deprecated_in: "0.6"` / `removed_in: "0.8"` in `spec/hooks.yaml`,
  where `tools/parity/spec.py` enforces the window on every CI run.

### Fixed
- **`SttProcess` no longer swallows the STT hook's failure.** The plugin task's
  `Err` — including the SDK's own `unimplemented("stt_transcribe")` default —
  was `warn!`ed and the response stream closed normally, so a Rust plugin that
  declared `stt` and implemented no `stt_transcribe` answered `SttProcess` with
  **OK and zero events**, where Python and TypeScript both answered
  `UNIMPLEMENTED`. Phase 1 fixed `Unimplemented` to mean *the hook is absent*,
  and this was the one language that could not say it. The failure now travels
  on the stream, mapped by `hook_status` — so does a genuine mid-utterance
  recognizer error, which used to be a moving waveform, no text ever, and
  nothing in the daemon log.
- `OnActiveTriggers` now updates `ctx.active_triggers()` **before** dispatching
  to the hook. `ActiveTriggers` previously had no writer at all: every
  `contains()` answered false, so the "is anyone listening" check the type
  exists for could never be true.
- STT audio channel capacity raised from 32 to 500 chunks, in lockstep with
  the daemon — a streaming STT backend dropped audio under load.

## [0.5.0] — 2026-05-24

### Added
- `PluginCapability::tts_config_fields()` and `stt_config_fields()` hooks
  (default `vec![]`). A plugin's TTS/STT provider can declare extra
  Voice-settings fields that the daemon renders generically via its
  `DynamicField` component — no per-plugin frontend code. Backed by
  new RPCs `TtsGetConfigFields` / `SttGetConfigFields` on
  `PluginCapabilityService`, returning `PluginConfigFieldsResponse`.

### Daemon compatibility
- Requires the data-driven Voice settings work landed in
  `astra-rs:refactor/voice-architecture` (Wave 4.2g-5). Older daemons
  silently ignore the new RPCs — plugins still register and run, they
  just won't see their config fields on the Voice page.

## [0.4.0] — unreleased

### Added
- `PluginCapability::stt_transcribe_stream(audio_rx, events_tx,
  sample_rate)` — true streaming STT hook. The default implementation
  buffers and forwards to the non-streaming `stt_transcribe` (so
  existing plugins are unchanged), but a streaming backend (Vosk,
  Deepgram, an echo-stt-style live plugin) can override it to consume
  chunks as they arrive.

### Examples
- `echo-stt` — plays every captured audio chunk back through the
  daemon's playback path in real time; demonstrates the streaming hook.

## [0.3.0] — unreleased

### Added
- `PluginCapability::stt_transcribe(audio, sample_rate)` —
  non-streaming STT hook (default `bail!("STT not implemented")`).
  The SDK accumulates every `PluginAudioChunk` the daemon streams over
  `SttProcess` until `is_last`, then calls this once with the
  concatenated PCM payload. Yields one `SttEvent` per utterance.
- `SttEvent` helper type with `transcript(...)` / `partial(...)`
  constructors and `with_confidence` / `with_language` chainable
  setters.

## [0.2.0] — 2025

Earlier development; see git history.

[0.6.0]: https://github.com/mihailinl/AstraPlugins/compare/rust-v0.5.0...HEAD
[0.5.0]: https://github.com/mihailinl/AstraPlugins/compare/rust-v0.4.0...rust-v0.5.0
[0.4.0]: https://github.com/mihailinl/AstraPlugins/compare/rust-v0.3.0...rust-v0.4.0
[0.3.0]: https://github.com/mihailinl/AstraPlugins/compare/rust-v0.2.0...rust-v0.3.0
[0.2.0]: https://github.com/mihailinl/AstraPlugins/releases/tag/rust-v0.2.0
