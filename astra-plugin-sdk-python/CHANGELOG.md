# Changelog — `astra-plugin-sdk` (Python)

All notable changes to this package. Format roughly follows
[Keep a Changelog](https://keepachangelog.com/), versions follow
[SemVer](https://semver.org/).

This package is published to PyPI by the release train in
`.github/workflows/release-sdks.yml`, which runs on a single
`sdk-v<VERSION>` git tag and publishes all three SDKs together. That tag
names the Rust crate's version; this package keeps its own.

**Deprecation policy** — `docs/en/versioning.md`. Nothing is deprecated for less
than two minors and one quarter; a deprecation note names its replacement; and a
**removal appears under a `BREAKING` heading in this file**, naming what went and
what replaced it. Deprecations live under `### Deprecated`, with the release they
are removable in.

## [0.6.7] — unreleased

### Added

- **A folder an update leaves alone: `Plugin.data_dir()`.** An update replaces the plugin's own folder, which is its
  working directory too, so a sign-in or a history saved there was gone with the next version. The new
  folder is the one Astra names in `ASTRA_PLUGIN_DATA_DIR`; an Astra that names none gets
  `astra-plugin-data/<plugin id>` among the user's local data, and what was saved there moves over in one
  rename once Astra names one. What cannot be moved stays in use where it is.
- `testing.Harness.with_data_dir(..)`. Without it a plugin under test gets an empty folder among the temporary
  files, never the developer's own.

## [0.6.6] — 2026-12-18

### Added

- **Model hints: `max_output_tokens` and `reasoning_efforts`, and an opt-in to `max_tokens` 0**
  (Astra's `PluginAiModelHints` fields 4 and 5, `PluginRegisterRequest.max_tokens_zero_is_default`).
  `AiModelHints.max_output_tokens` is the most the model writes in one reply; Astra never asks for
  more. `reasoning_efforts` lists the levels the person can pick for it, in the words
  `AiCompleteRequest.reasoning_effort` carries (`REASONING_EFFORTS`: `"off"`, `"low"`, `"medium"`,
  `"high"`, `"max"`); a model that cannot reason lists just `"off"`, and none listed leaves it to
  Astra, which decides from the model's name as before. The words go on the wire as written: Astra
  reads them case-insensitively and takes a provider's spelling as the nearest level (`"none"`,
  `"minimal"`, `"xhigh"`), and `astra-plugin test` fails on a word it would ignore. A new method,
  `Plugin.ai_max_tokens_zero_is_default()`, `False` by default: a plugin whose `ai_complete` leaves
  `max_tokens` out of the upstream request when it is `0` returns `True`, and is then sent `0`
  ("use your provider's default limit") instead of 4096 when the person set no limit, so a long
  reply (a whole file written through a tool call) is no longer cut at 4096 tokens. The SDK never
  opts in for you, so a plugin that forwards `max_tokens` as it is keeps receiving a number; an
  OpenAI-style API answers `max_tokens: 0` with a 400. Only `True` itself opts in, and an
  `async def` override is awaited first: a coroutine is truthy, so `async def …: return False`
  read as-is would have opted in. `HostClientBootstrap.register` takes it as the keyword
  `max_tokens_zero_is_default`.
  Read by no Astra release yet: the change is on Astra's `main` and ships with its next
  release. An Astra that predates the three fields
  ignores them and keeps sending 4096.
- **Native widgets** (`[capabilities] native_widgets`, `[[native_widgets]]`): widgets Astra
  draws on its taskbar and island from trees of GPUI's building blocks, with clicks and wheel
  turns coming back. `astra_plugin_sdk.native_widget`: `div`, `text`, `img`, `icon`, `canvas`,
  `progress`, `clock`, the style methods with GPUI's names, `relative`, `linear_gradient`,
  `Widget` and `NativeWidgetPublisher`; `Plugin.native_widgets` (publish the whole set) and the
  `native_widget_action(action)` hook; harness `native_widgets()` / `native_widget_action(...)`.
  One tree is written the same way by all three SDKs
  (`testdata/native-widget/kitchen-sink.json`). Formats: `bar.s` / `bar.m` / `bar.l` (the taskbar), `island.s` / `island.m` / `island.l` (2 × 2, 4 × 2 and 4 × 4 cells of the island's Home grid) and `flyout`. Astra reads the trees from its `main`, in no Astra release yet; they ship with its next release.
- **`AstraEvent.character_wardrobe_changed`** (`CharacterWardrobeChangedEvent`, field 58): the
  worn character's wardrobe moved. A doorbell like `character_library_changed`: a plugin gets the
  `generation` alone (`0` means "refetch"), never a part, outfit or garment name. No typed hook;
  it reaches `on_event` as `character_wardrobe_changed`. Astra `9c4080508`, on Astra's `main`, in
  no Astra release yet.

### Changed (Astra `28c5682b3` — #782, no SDK change needed)

**The snapshot and `core_state` are from Astra 0.2.9.** On 0.2.8 the stream starts
silent — wait for events — and `core_state` is absent (it reads as `""`). A plugin that
needs the snapshot can set `min_astra_version = "0.2.9"`.

- **A subscription opens with what is true now.** `subscribe_events` used to say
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
- **`get_daemon_info().core_state` (field 5) is the voice core's state**, in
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

## [0.6.5] — 2026-11-14

**What the powers do, as Astra's `main` enforces them (Astra PR #190, 2026-11-14).** `fire_trigger` fires only the calling plugin's own triggers, a bare name meaning its own `plugin__<id>__<name>`, and a built-in type (`text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, `random_result`) or another plugin's trigger is refused; a command offered with `propose_commands` and kept never runs at the person's own full trust — Astra asks before each dangerous action it takes, and its AI steps are not trusted automation; `request_settings_change` cannot ask for `ai.system_prompt`, and its card shows every value whole, a value over 2,000 characters being refused before any card. The protocol itself did not change in that PR.

### Added

- `HostClient.get_ai_settings()` — the user's chat provider, model and endpoint
  (`PluginAiSettings`: `provider`, `model`, `api_base_url`, `is_loopback`), never
  a key. Needs the new `read_ai_settings` permission. For a plugin that calls the
  user's model itself, so it never reads Astra's files for it. An Astra older
  than the call answers `UNIMPLEMENTED`. `testing.RecordingHost.ai_settings`
  sets what the recording host answers; the wire mock answers a loopback Ollama.
  Additive: Python has no `Host` base class to implement, only the concrete
  `HostClient`, so a new method on it breaks no existing code.
- **An AI provider's model list is asked for again, with hints.** Astra (from
  `17587566b`) calls `AiGetModels` when the plugin starts and on the AI page's
  refresh, and offers the list in its model picker; the chosen model arrives on
  `AiCompleteRequest.model` (`""` = `default_model`). New: `AiModelHints`
  (`tool_loading` `""`/`"all"`, `accepts_images`, `context_window`),
  `AiModelInfo.hints`, `AiModelList(models, default_model, provider_hints)` and
  `AiImage` — the pictures on the new `AiMessage.images`. `ai_get_models` may
  return an `AiModelList`, the `(models, default_model)` tuple it always took,
  or a `(models, default_model, provider_hints)` triple; existing plugins are
  unaffected. **Hints change only Astra's turns on that model, and only in a
  daemon built with the `plugin-provider-slots` feature.** `testing.Harness`
  gained `ai_models()`.
- **The capability server receives messages up to
  `limits.PLUGIN_MAX_MESSAGE_BYTES` (64 MiB)** (`grpc.max_receive_message_length`),
  where gRPC's default was 4 MiB: a model whose hints say `accepts_images` is
  sent up to `limits.PLUGIN_IMAGE_REQUEST_MAX_BYTES` (20 MiB) of pictures in one
  `AiComplete`, which the default would refuse as `RESOURCE_EXHAUSTED`.
- **A plugin can speak in Astra's voice** (Astra `d6fc58808`):
  `HostClient.speak(text)` → `PluginSpeakResponse`, whose `outcome` is
  `PLUGIN_SPEECH_OUTCOME_SPOKEN`, `…_STOPPED` (silence was asked for — **not an
  error**) or `…_NOT_SPOKEN` with `error` (a `PluginError`) saying why:
  `PLUGIN_ERROR_BAD_ARGUMENTS` (empty, or longer than
  `limits.SPEAK_TEXT_MAX_CHARS` = 300 characters — refused, never cut),
  `PLUGIN_ERROR_RATE_LIMITED` with `retry_after_ms` (450 characters of airtime
  at once, then 3 a second, each call costing at least 20), `PLUGIN_ERROR_UNAVAILABLE` (voice off, Astra
  locked, no voice). The call lasts as long as the speech.
  `HostClient.stop_speaking()` stops everything this plugin queued. Both need
  the new **`speak`** permission — **high-risk**, its own consent checkbox, not
  refused to a local import — and `speak` also an account that opens Astra and
  the person's reply voice on. The SDK checks no limit itself.
- **`HostClient.get_user_identity()`** → `PluginUserIdentity` (`install_id`,
  `signed_in`, `authorized`, `account_id`): pseudonyms for this installation and
  the signed-in account, made for this plugin alone — never the account's own
  id, a name, an email or a hardware serial. Needs the new `read_user_identity`
  permission (not high-risk, not refused to a local import). An Astra older than
  any of the three answers `UNIMPLEMENTED`. Additive, as `get_ai_settings` was.
- Testing: `RecordingHost.speak_response` (heard by default),
  `RecordingHost.user_identity`, `spoken()` and `stop_count()`; the wire mock's
  `MockDaemon.speak_response` / `user_identity`, `spoken()` and `stop_count()`,
  and denying `Speak` on it refuses `StopSpeaking` too, as the daemon does.
- **A tool can receive the pictures the person attached** (Astra `4b5d3081f`;
  **in no Astra release yet** — the daemon sends them only when built with the
  `plugin-provider-slots` build feature). A tool declares it with
  `@tool("…", wants_attachments=True)` (keyword-only, default `False`) or
  `ToolDef(..., wants_attachments=True)` — sent as
  `PluginToolDef.wants_attachments` in `ListTools` — and its handler reads
  `astra_plugin_sdk.current_attachments()` → `list[AiImage]` (`mime_type`,
  `data`, `filename`): the pictures on the new
  `PluginCallToolRequest.attachments`, beside `current_invocation()`; an empty
  list everywhere else. Astra sends them only to a tool that declared the flag,
  of a plugin granted the new permission **`receive_attachments`** —
  **high-risk**, its own consent checkbox, not refused to a local import — on a
  call made while answering a message the person sent in a conversation; only
  that message's pictures, at most `limits.IMAGE_INPUT_MAX_IMAGES` (4, new in
  `spec/limits.yaml`) and 20 MiB, the newest kept, each under its bare file
  name. When some were not sent, the model is told, after the result; the
  plugin just gets fewer. Today Astra's chat composer scales every attached
  picture to at most 768 px JPEG, keeping the original file name. Testing:
  `Harness.call_tool(name, conversation_id, attachments, **args)` (the
  `_conversation_id` / `_attachments` parameters) and `WireHarness.call_tool`
  with the same two. Additive: every existing `@tool` and `ToolDef` is
  unchanged.
- **A plugin can draw pictures: the `image_provider` capability** (Astra
  `21790d761`, branch `feat/plugin-api-gaps`; **in no Astra release yet** — the
  daemon asks only when built with the `plugin-provider-slots` build feature).
  Override `image_generate(self, request)` (`ImageGenerate`, the required hook)
  and, optionally, `image_get_models(self)` (`ImageGetModels`; un-overridden it
  answers `UNIMPLEMENTED`, "no list"). New: `ImageRequest` (`prompt`,
  `aspect_ratio`, `model`, `input_images: list[AiImage]`), `ImageResponse`
  (`ImageResponse.drawn(data, mime_type="", caption="")` — the type read from
  the bytes by `image_mime_type` when omitted — and
  `ImageResponse.refuse(code, message, retry_after_secs=0)`, which checks the
  code), `ImageErrorCode` (`QUOTA`, `RATE_LIMITED`, `NOT_CONFIGURED`,
  `UNAVAILABLE`, `REFUSED`), `ImageModelInfo(id, name,
  accepts_input_images=False)`, `ImageModelList(models, default_model)` and
  `IMAGE_ASPECT_RATIOS`. `image_generate` may also return the picture's bytes;
  `image_get_models` may return the `(models, default_model)` tuple. A refusal
  is an answer in `error_code`, as `web_search`'s is: `REFUSED` (the prompt was
  declined) ends the call, the other four let Astra try the person's own image
  provider; raising is a status, which Astra reads as a broken plugin. Astra
  asks for ONE picture per call, checks it by its bytes (PNG, JPEG or WEBP),
  and sends `input_images` only to a model the list marks
  `accepts_input_images`. A plugin that overrides `image_generate` registers
  `image_provider` when no manifest list is passed. Testing:
  `Harness.image_generate(prompt, aspect_ratio=…, model=…, input_images=…)` and
  `Harness.image_models()`. Additive. Guide: `docs/en/image-provider-plugins.md`.

- **A plugin can ask the person to change a setting** (Astra `8c36a7033`,
  branch `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built
  with the `plugin-requests` build feature takes requests, a newer one without it
  answers `REFUSED` with the code `not_compiled`, and an older one fails the call
  with `UNIMPLEMENTED`):
  `HostClient.request_settings_change(changes, reason)` →
  `PluginSettingsChangeResponse`. `changes` is `{path: value}` or `(path, value)`
  pairs, each value any JSON value, serialised into `value_json` by the new
  `host_client.settings_change_request(changes, reason)` — a value JSON cannot
  hold (`NaN`, infinity, an object `json` cannot encode) raises before anything
  is sent. Only the settings the assistant itself may change can be asked for;
  the person sees a card naming the plugin, each setting as it is and as it
  would be, and `reason`, and all of them change or none. `outcome` is
  `PLUGIN_SETTINGS_CHANGE_OUTCOME_APPLIED`, `…_UNCHANGED` (nobody was asked),
  `…_DECLINED` (now, or before — do not ask again unasked), `…_TIMED_OUT`, or
  `…_REFUSED` with `code` (`not_compiled`, `locked`, `invalid`, `too_many`,
  `reason_too_long`, `busy`, `rate_limited`, `not_assistant_editable`,
  `invalid_value`, `unknown_choice`, `needs_api_key`, `needs_stt_provider`,
  `provider_unreachable`, `stale`, `stopped`, `write_refused`), `refused_path`
  and `error` — `retry_after_ms` with `rate_limited` (a burst of two requests, then
  one every two minutes). The current values are never returned. **The call
  lasts until the person answers or the card expires** (Astra's confirmation
  timeout, at least 30 s, 120 s by default); the SDK puts no deadline on it. At
  most `limits.SETTINGS_CHANGE_MAX_CHANGES` (8) changes and a reason of
  `limits.SETTINGS_CHANGE_REASON_MAX_CHARS` (140) characters, both new rows of
  `spec/limits.yaml` — the SDK checks neither; the daemon is the authority,
  refuses past them and never cuts. Needs the new **`request_settings_change`**
  permission (not high-risk, not refused to a local import: each request is a
  card the person answers) and an account that opens Astra. Testing:
  `RecordingHost.settings_change_response` (applied by default) and
  `settings_change_requests()`; `MockDaemon.settings_change_response` and
  `settings_change_requests()`. Additive.

- **A plugin can offer the person a command to keep** (Astra `c42d091b2`, branch
  `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built with the
  `plugin-requests` build feature takes offers, a newer one without it answers
  `REFUSED` with the code `not_compiled`, and an older one fails the call with
  `UNIMPLEMENTED`): `HostClient.propose_command(key, command, reason)` →
  `PluginProposeCommandResponse`. `command` is ONE portable command — a dict,
  serialised compactly by the new `host_client.propose_command_request(..)` (a
  value JSON cannot hold, `NaN` or infinity, raises before anything is sent), or
  a str that is already its JSON, sent as it is. The daemon reads it with the
  Workshop's own reader and allows Astra's built-in actions and triggers and
  this plugin's own — never another plugin's (`foreign_plugin`); `key` is the
  plugin's own name for it (1-64 of `a-z A-Z 0-9 . _ -`), and the same key
  offered again updates the same command. The person keeps it only from Astra's
  Workshop sheet — every trigger and step shown, an Enable switch. `outcome` is
  `PLUGIN_PROPOSE_COMMAND_OUTCOME_SAVED` (with `enabled`: whether the command is
  on after it was kept), `…_UNCHANGED` (what is kept under the key came from
  this very offer, also after the person edited it; nobody was asked),
  `…_DECLINED` (now, or this very command before, until Astra restarts — record
  it and do not offer it again unasked), `…_TIMED_OUT`, or `…_REFUSED` with
  `code` (`not_compiled`, `locked`, `invalid_key`, `reason_too_long`,
  `too_large`, `invalid_command`, `foreign_plugin`, `busy`, `rate_limited`,
  `stopped`, `stale`, `write_refused`) and `error` — `retry_after_ms` with
  `rate_limited` (a burst of two offers, then one every two minutes). **The call
  lasts until the person answers or the card expires**; the SDK puts no deadline
  on it. Offer one command at a time: a second offer while one waits is `busy`.
  At most `limits.PROPOSE_COMMAND_MAX_BYTES` (1 MiB) of JSON and a reason of
  `limits.PROPOSE_COMMAND_REASON_MAX_CHARS` (140) characters, both new rows of
  `spec/limits.yaml` — the SDK checks neither. Needs the new
  **`propose_commands`** permission (**high-risk**: its own consent checkbox,
  because a kept command runs later, on its triggers, never at the person's own full trust: Astra asks before each dangerous action it takes (a shell command, say); not refused
  to a local import) and an account that opens Astra. New helper
  **`commands_from_astra_file(text)`** (exported from `astra_plugin_sdk`) → a
  list of dicts: the commands of a `.astra` file Astra exported
  (`"astra-commands"` or `"astra-group"`, `version` a number), each without
  `source_id` and the portable command's local members; any other shape raises
  `ValueError`. Held to `testdata/astra-file/vectors.json`, shared with the Rust
  and TypeScript SDKs (`tests/test_command_offer.py`). Testing:
  `RecordingHost.command_offer_response` (saved and switched on by default) and
  `command_offers()`; `MockDaemon.command_offer_response` and
  `command_offers()`. Additive.
### Changed (Astra `d6fc58808`, no SDK change needed)

- **`auth_changed` is narrowed.** A plugin granted the event used to receive the
  account's own id, the person's display name and their plan. It now gets
  `authenticated`, `authorized`, `timestamp` and `account_id` — this plugin's
  pseudonym for the account, the value `get_user_identity()` answers, and `""`
  unless the plugin holds `read_user_identity` and the account opens Astra.
  `user_id` and `user_name` arrive as `null` and `subscription_tier` as `""`,
  so a parser written for the old shape keeps parsing; none carries a value.

### Deprecated

- **`DaemonClient`**, removable in **0.8.0** at the earliest: constructing one
  now emits a `DeprecationWarning`. It has done nothing since SDK 0.5.0 — Astra
  accepts a plugin's session token on `PluginHostService` only, so every call it
  makes is refused. Use `self.host`: `send_chat_message`, `speak`,
  `subscribe_events`, `get_user_identity`. Nothing is removed; the SDK still
  builds `self.daemon` for a `client` plugin and silences its own construction's
  warning (and only that one).

### Un-deprecated

- `ai_get_models` — called "deprecated" because no daemon asked. Astra asks
  now; the hook stays (the dict form of its models is still the deprecated
  `dict`-for-a-dataclass path, removable from 0.7.0).

## [0.6.4] — 2026-10-24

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
music/not-music rules. Nothing in this package's hand-written surface
changed.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.6.3 runs unchanged: Python message classes take keyword arguments, so a
dropped field is simply absent from the ones you can pass, and nothing here
ever called `CoreServiceStub.AcceptMove` / `StayInEdition` — grepped the whole
package before the sync, no hit outside the generated stub itself.

### Added
- **`VoiceServiceStub` gained three rpcs for the microphone-check screen** —
  `StartMicCheck`, `GetMicLevel`, `StopMicCheck` — with `MicCheckResponse` /
  `MicLevelResponse`. They measure the same capture listening uses (AstraAudio
  + echo cancellation + noise suppression) without changing the listening
  state; the check is leased and stops itself when unpolled.
  `plugin_pb2{,_grpc}.py` are regenerated (grpcio-tools 1.75.1) from the
  re-synced slice.
- **`ChatServiceStub` gained three rpcs for a conversation's permission
  mode** — `GetConversationPermissions`, `SetConversationPermissionMode`,
  `RevokePermissionGrant` — with `ConversationPermissionsRequest`/`Response`,
  `SetConversationPermissionModeRequest`, `RevokePermissionGrantRequest`,
  `PermissionModeOption` and `PermissionGrant`. A pinned mode overrides the
  global one for one conversation; an empty mode clears the pin and inherits
  it again. `ConversationEventMsg` gained a matching
  `ToolPermissionEvaluatedEvt` oneof event, plus `AutomationToolTraceEvt` and
  `AssistantImageEvt` (a bounded preview of a picture the assistant drew,
  display-only). `ToolConfirmationRequestedEvt` gained `arguments`.
- **`ConfigServiceStub` gained `GetImageModels`** for the image-generation
  model picker, with `GetImageModelsRequest`/`Response` and `ImageModelInfo`.
  `AiSettings` gained `approval_provider`/`approval_model` and
  `image_provider`/`image_model`; `SafetySettings` gained `permission_mode`;
  `TestAiProviderResponse` gained `is_active_config`.
  `plugin_pb2{,_grpc}.py` are regenerated (grpcio-tools 1.75.1) from the
  re-synced slice.
- **`PluginBrowseResponse` gained `access`/`access_retry_after_ms`** for the
  Workshop door's catalogue-refusal state (`""` open, `"sign_in"`,
  `"not_owner"`) and the Retry button's one-per-minute renewal backoff in
  milliseconds. `CoreStateResponse` gained `legal_pages`, the edition's
  `OpenSitePage` names for Settings → About (`["eula","privacy","offer"]` in
  the RU edition, empty in INTL). `MoveOfferResponse` gained `more_label`,
  the move notice's "more about the move" link text. `plugin_pb2.py` is
  regenerated (grpcio-tools 1.75.1) from the re-synced slice.
- **`ChatServiceStub` gained `StopAgentRun`** — the Stop button on one
  delegated agent run's own card, independent of `StopGeneration`: a run
  outlives the turn that started it, so the turn's Stop never reaches it.
  New messages `StopAgentRunRequest`/`StopAgentRunResponse`.
  `SubagentActivityEvt` gained `run_id` (what the card's Stop sends), `label`
  (the run's short title) and, on `phase="finished"` only, its measured cost
  — `input_tokens`/`output_tokens`/`cached_input_tokens`/`reasoning_tokens`/
  `rounds_measured` (`rounds_measured == 0` means unmeasured). `phase` also
  gained the value `"queued"` (doc comment only — still a plain string on
  the wire). `plugin_pb2{,_grpc}.py` are regenerated (grpcio-tools 1.75.1)
  from the re-synced slice.
- **`CoreStateResponse` gained `overlay_backend`** — the native overlay's
  build-selected implementation (`"slint"` in ordinary builds, `"island"`
  only with the explicit island build feature), independent of the user's
  overlay enable setting. `CompanionMusicSettings` gained `source_rules`
  (a `map<string, str>` of source key -> `"music"`/`"not_music"`, written
  only by the UI; absent means `"auto"`) and `seen_sources` (the players
  that have actually played while the sensor listened, written only by the
  daemon), with the new message `CompanionMusicSource`.
  `plugin_pb2{,_grpc}.py` are regenerated (grpcio-tools 1.75.1) from the
  re-synced slice.

### Changed (generated code only)
- **`CoreServiceStub.AcceptMove` / `StayInEdition` are gone**, with
  `AcceptMoveRequest` / `MoveActionResponse`. Astra's edition move is now
  automatic and only TOLD (a notice, one button) rather than asked, so
  `MoveOfferResponse` drops `mode` / `offer_text` / `consent_text` /
  `problem` / `pressed_at` / `offer_sha256` / `consent_sha256` for `title` /
  `body` / `button` / `linux_line` / `linux_command` / `download_url`. The
  seven retired names join `astra_plugin_sdk.reserved.REGISTRY`'s
  `MoveOfferResponse` entry, so a revived field number cannot be misread as
  its old meaning. The protocol integer stays `1`: no SDK ever wrapped either
  removed rpc.

## [0.6.3] — 2026-10-16

Additive: the `music_provider` and `web_search` capabilities, `on_start()`, a
knob for provider settings fields, and desktop-widget UI calls now carry
their instance context. All four landed on master directly, without a
version bump or a CHANGELOG entry — couplings C4 caught it.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.6.2 compiles unchanged.

### Added
- **`Plugin.handle_widget_ui_call(method, params_json, widget)`**, with a
  `WidgetContext` (`widget_id`, `instance_id`, `format_id`, `view_id`,
  `preview`, `active`, `width`, `height`, `config_json`) naming which
  desktop-widget instance made the call; `widget` is `None` for a caller that
  predates it. `handle_ui_call` (no context) is still the default a plugin
  overrides for its own UI iframe; not overriding `handle_widget_ui_call`
  falls back to it, so an existing handler keeps working unchanged.
- **The `music_provider` capability** (`astra_plugin_sdk.music`). A plugin
  reports what music services play through `self.music.publish(services,
  sessions)` — the SDK serves the daemon's `MusicSubscribe` stream from it, at
  once, on every publish and every `MUSIC_SNAPSHOT_HEARTBEAT_SECS` — and
  answers `music_control` (required), `music_get_queue`, `music_search` and
  `music_play`. `raise MusicRefusal(MusicErrorCode.…, message)` is a refusal
  in the response body; any other raise is a status; not overriding answers
  `UNIMPLEMENTED`. Searches and queues are cut to the shared bounds. A session key the plugin never published is answered `not_found` before the hook runs.
  A queue or a played item may be a plain dict. Harness: `music_snapshot`,
  `music_control`, `music_queue`, `music_search`, `music_play`.
- **`Plugin.on_start()`**, called once the plugin is registered and has its
  language and config — the place to start a websocket or a poll. Raising
  stops the plugin and exits non-zero, as in the Rust and TypeScript SDKs.
  The harness calls it on `start()`.
- **The `web_search` capability: `Plugin.web_search(request)`.** A plugin can
  be a web search provider the user picks for the assistant's `web_search`
  tool (Astra 0.2.7; set `min_astra_version`). It receives a
  `WebSearchRequest` (`query`, `count` clamped to 1..10, `freshness`,
  `country`, `language`; `""` means not asked for) and returns a
  `WebSearchResponse` — `WebSearchResponse.of(hits)` or
  `WebSearchResponse.refuse(WebSearchErrorCode.…, message,
  retry_after_secs=0)`, which checks the code — or a bare list of
  `WebSearchHit`. A refusal travels in the response body, never as a status;
  the SDK cuts hits to `count`. Not overriding it answers `UNIMPLEMENTED`;
  overriding it is what registers `web_search` when the daemon states no
  capability list. The testing `Harness` gained `web_search(query, count=…)`.
  `plugin_pb2{,_grpc}.py` are regenerated (grpcio-tools 1.75.1) from the
  re-synced slice. Guide: `docs/en/web-search-plugins.md`.
- **`advanced=True` on every `Field` builder**, and `advanced` on `FieldDef`:
  marks a provider settings field as a tuning knob, which Astra's Voice page
  folds behind *Advanced settings*. The wire field already existed; nothing in
  this package set it.
- The protocol slice is re-synced once more: `CoreStateResponse.island_compiled_in`
  (the `island` build feature), `ConfigService.SaveWidgetPanel` with
  `WidgetPanelSettings`/`SaveWidgetPanelRequest`, and weather forecast fields
  (`CurrentWeatherResponse.apparent_temperature`,
  `DayForecastEntry.precipitation_mm`/`sunrise`/`sunset`,
  `WeatherForecastResponse.today`). `plugin_pb2{,_grpc}.py` are regenerated
  (grpcio-tools 1.75.1) from it; nothing hand-written in this package changed.

## [0.6.2] — 2026-10-04

Additive. A tool call and an action can ask which conversation invoked them, and
answer in it later. The chat firehose stops retrying a refusal that cannot
change. Kazakh gets its plural rule, and the protocol is re-synced with the
daemon, which retypes one stub method that no plugin can call.

Nothing in the authoring API was removed, narrowed or renamed, so this is the
patch slot per [`docs/en/versioning.md`](../docs/en/versioning.md). Code written
against 0.6.1 runs unchanged unless it calls `PluginServiceStub.UpdatePlugin`
from the generated `plugin_pb2_grpc`. See *Changed (generated stubs only)*
below.

### Added
- **`astra_plugin_sdk.current_invocation()`** and **`Invocation`**. Inside a
  tool call or an action that a conversation's assistant turn made,
  `.conversation_id` is a UUID you MAY store — across restarts — and pass back
  as `send_chat_message`'s `conversation_id` to answer in that same chat, as
  yourself. A frozen dataclass: it describes a call that has already arrived.

  A `ContextVar`, beside `current_cause()`, and with the same documented hole:
  **`loop.run_in_executor` does not copy the context.** Read it in the coroutine
  and pass the id as an argument, or carry the context across with
  `contextvars.copy_context()`.
- **A conversation argument on the harness** — `h.call_tool("look", "conv-1")`
  and `h.execute_action("kind", "conv-1")`. Omitting it sends no invocation
  message; passing `None` sends one naming no conversation, a shape the wire has
  and no ordinary call site produces.

### Changed
- `send_chat_message`'s docstring retracts *"do not store one and send it back
  later"* and names the deadlock that replaces it: **never await a send into the
  conversation that is calling you, from inside that call.** That conversation
  is still running the turn waiting for your answer, so the message queues
  behind it and the call times out. Hand it to a task.

### Fixed
- **The chat firehose retried a refusal that cannot change, every two seconds,
  for the life of the plugin.** The daemon registers every plugin as a plugin
  client and refuses that identity on any gRPC path outside
  `/astra.PluginHostService/`, so `on_conversation_event`'s stream answered
  `PERMISSION_DENIED` on every reconnect and printed the same line into the log
  pane a user opens to find out what is wrong. It now logs one warning naming
  the path that does work (`HostClient.send_chat_message`, permission
  `send_chat_message`), and stops; `UNIMPLEMENTED` stops it too. Every other
  code is still retried. The predicate reads the gRPC status code, never the
  daemon's wording (`00624d4`).

### Notes
- **An unset protobuf message field is not `None`.** `request.invocation`
  returns a default-constructed `PluginInvocation`, so `if request.invocation:`
  would report every call as coming from a conversation. The SDK uses
  `HasField`, and a test asserts that on the message rather than through a
  handler, so the reason survives somebody simplifying the check.
- An empty `conversation_id`, and an invocation naming nothing, both normalise
  to `None`.

### Notes (event vocabulary)
- **`update_state_changed` is accepted in a `subscribe_events` allowlist and
  never delivered.** A real member of the event enum, so naming it passes every
  gate on this side; nothing then arrives, and the plugin waits for ever with no
  error. It is the doorbell for the update block of `GetState`, which a plugin
  token cannot call — so the ring would carry only the timing of somebody's
  sign-in and button presses. Withheld deliberately. Nothing in this SDK can
  warn you; `types` is free-form strings here and the vocabulary lives in the
  daemon.

### Changed (Kazakh plurals)
- **`astra_plugin_sdk.plural` knows `kk`** (`bc0e075`). Astra main accepts
  Kazakh as a UI language, so a daemon built from it may set `self.language` to
  `"kk"`, and `locales/kk.json` is a locale like any other.
  `plural.category("kk", n)` is `"one"` for exactly 1 and `"other"` for
  everything else, zero included: CLDR's rule, the same shape as German.
  `plural.categories("kk")` is `("one", "other")`, `plural.is_declared("kk")` is
  `True`, and `CATEGORIES` has the row. In 0.6.1 `kk` was undeclared, so
  `I18n.tn()` resolved every Kazakh count, 1 included, to `<key>.other`, and
  `I18n.load_errors` reported a `locales/kk.json` as a file nothing would ever
  select. Give a Kazakh plural key a `.one` and an `.other`.
  `plural.SPEC_SHA256` changes with the table.

### Changed (generated stubs only)
- **`PluginServiceStub.UpdatePlugin` sends an `UpdatePluginRequest` and decodes
  an `UpdatePluginResponse`** (Astra CLIENT-97, taken in `40c32ee`). It sent a
  `PluginIdRequest` and decoded a `PluginStatusMsg`. The answer now carries
  `plugin` (the `PluginStatusMsg`) and `not_reviewed_version`, so code that read
  the old answer's fields fails at run time. A `PluginServiceServicer` that
  overrides `UpdatePlugin` must return the new message. The daemon applies an
  update to a release Astra moderators have not reviewed only when
  `acknowledged_unreviewed_version` names that version; otherwise it sets
  `not_reviewed_version` and touches nothing. This ships in a patch because no
  plugin can call `PluginService`: the daemon refuses a plugin's identity on
  every path outside `/astra.PluginHostService/`, which is the refusal the
  firehose fix above stops retrying. Nothing in this repository calls
  `UpdatePlugin`.

### The protocol, re-synced with the daemon

`plugin_pb2` and `plugin_pb2_grpc` are generated from the daemon's
plugin-facing slice, which nine commits re-synced after `sdk-v0.7.1`, from
`0d3174b` to `d72aa0a`. Between `sdk-v0.7.1` and this release the protocol
gained 49 fields on 26 messages that already existed, 25 new messages and 11
new rpcs; it retyped 1 rpc and removed or renumbered nothing. Message classes
take keyword arguments, so a new field breaks nothing here. The generated
`*Servicer` base classes answer the 11 new rpcs with `UNIMPLEMENTED` until a
subclass overrides them. `protocol` stays **1**, and the 35 hooks in
`spec/hooks.yaml` did not move. The Rust CHANGELOG's 0.7.2 entry lists every
change and how it was counted. Three of them reach a plugin:

- `PluginInvocation`, as field 3 of `PluginCallToolRequest` and
  `PluginExecuteActionRequest`. `current_invocation()`, above, is built on it.
- `FieldDefinitionMsg.advanced = 18` marks a config or action field as a tuning
  knob, which the client folds behind its *Advanced settings* disclosure while
  the user's `general.hide_advanced_settings` is on. **The SDK's `FieldDef`
  dataclass does not carry it yet**, and neither does the `Field` builder. Only
  a hand-built `plugin_pb2.FieldDefinitionMsg` can set it.
- `SttLoadRequest.model_id = 3` and `language = 4`: the catalogue id of a
  downloadable voice bundle, and the recognition language the daemon resolved.
  **This SDK does not pass them on yet.** `Plugin.stt_load(model_path,
  use_gpu)` keeps its signature, as in every release so far.

Everything else is on the daemon's own services (core, chat, voice, commands,
config, and the plugin manager), which a plugin's token cannot call. That
includes CLIENT-97's `review` mark, `InstallPluginRequest.expected_version`
(`8b02ce4`), and the seven voice-model and wake-word `VoiceService` rpcs
(`d72aa0a`). **A wake-word plugin uses none of those.** It declares `wakeword =
true` in `[capabilities]` and answers `status`, `process-audio` and
`reset-audio` through `CallFromUi`, which in this SDK is `@ui_call` handlers. No
hook was added for it.
[`docs/en/wakeword-plugins.md`](../docs/en/wakeword-plugins.md) has the shapes.

## [0.6.1] — 2026-08-24

Additive, plus one shutdown bug that made `conformance (R7)` flaky.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.6.0 runs unchanged.

### Added
- **`astra_plugin_sdk.key`** — marks a string the DAEMON renders (an action
  label, a config-field title, a `[ui]` label) as a `$key` reference into your
  `locales/`. `self.i18n` is the other plane and resolves in your process; the
  two are not interchangeable and [the reference
  page](../docs/en/3-reference/localisation.md) is the table of which surface
  resolves from which daemon.
- **`Plugin.i18n`** — this plugin's `locales/`, read on first use and kept on
  the plugin's current language. Assigning `self.language` now moves it too, so
  a handler never has to call `set_language` itself and a plugin that never
  implemented `on_language_changed` still follows the user.
- **`I18n.discover()`** — find `locales/` from `ASTRA_PLUGIN_DIR`
  (`i18n.PLUGIN_DIR_ENV`) or the executable's directory, rather than from
  whatever the process's cwd happens to be. **`I18n.empty()`** for the case
  where there is nothing to find.
- **`I18n.load_errors` and `I18n.source_dir`** — construction still never
  raises, but a locale file that would not parse is now nameable instead of
  silently absent.
- **`I18n.has()`**, **`I18n.ta()`** (named `{name}` placeholders), **`I18n.tn()`**
  (CLDR plurals; `{n}` is not substituted for you), **`I18n.count_prefixed()`**
  (distinct keys under a prefix, across the union of every loaded locale).
- **`astra_plugin_sdk.plural`** — the generated CLDR cardinal categories for
  the ten codes Astra accepts: `categories`, `is_declared`, `category`,
  `CATEGORIES`, `SPEC_SHA256`.
- `I18n(None)` is accepted, and means "no locales directory".
- `AiProviderCredentialsMsg.api_key` joins the reserved-name registry. Astra
  added that message with the name already reserved; it has never been live.

### Fixed
- **A `Shutdown` arriving during startup left the process running until the
  daemon SIGKILLed it, and the plugin's tidy path never ran.** `_stop_event` was
  created after registration, after `on_language_changed` and
  `on_config_changed` — but the gRPC port was already accepting calls, so for
  the whole of startup `Shutdown` took the "nobody is parked behind me" branch:
  it ran `on_shutdown`, stopped the server, answered `Empty`, and never released
  `_run_async`, which then waited on that event for ever. It reached us as a
  flaky `conformance (R7)`: same SHA, two runs, opposite results. The event is
  now created before the server serves.
- The logging bridge is drained on the way out, bounded by `LOG_DRAIN_SECS`
  (1.0s) so the whole tidy path still fits inside `PLUGIN_STOP_GRACE_SECS`.

### Changed
- `Plugin.language` is a property rather than a plain attribute, so that
  assigning it can move `self.i18n`. Reading and assigning are unchanged. The
  one visible difference: `"language"` is no longer a key in `plugin.__dict__`
  before it is first set, and a subclass that declares `language` as a **class**
  attribute now shadows the property instead of setting it — write it in
  `__init__` or in `on_language_changed`.
- `Harness.start()`'s docstring claimed it ran the hooks in "the same order as
  `Plugin._run_async` and as the Rust runner". It is the Rust and TypeScript
  order. `_run_async` runs **language before config** and always has. Neither is
  a protocol requirement; if a hook of yours reads what the other one sets, read
  both in `on_start`, which runs after both everywhere.
- `HostClient.send_chat_message`'s `conversation_id` is documented rather than
  changed: empty means this plugin's own durable thread, an id is only ever one
  you were handed in the same exchange, and a stored id eventually names a
  conversation that is gone.

### Compatibility

`PROTOCOL_VERSION` is unchanged at `1`. A plugin that ships no `locales/`
directory is unaffected: `I18n.discover()` finds nothing, `has_locales` is
`False`, and `t()` returns the key exactly as before.

## [0.6.0] — 2026-08-16

A trigger a plugin fires from inside a call now names the call that caused it.

A plugin action runs inside a command run the user started by typing. When the
plugin fires a trigger, that starts a second run — and until now the second run
had no idea what caused it, so its output was filed into a fresh conversation
the user never saw. With two chats driving one plugin at once, nothing on the
wire told them apart.

The daemon mints a lease when it calls into a plugin and carries it as
`x-astra-cause`; the SDK echoes it back when the plugin fires. Nothing here
invents a value, and nothing sends the key when it was not handed one.

### Added
- `fire_trigger_caused_by` on the host client, and the cause carried through the
  call context.
- Generated limits for the invocation lease.

### Compatibility

Non-breaking, and deliberately so. `PROTOCOL_VERSION` is unchanged at `1` — a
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

## [0.5.0] — 2026-08-11

Breaking. **Every 0.4.0 plugin is broken against the current daemon** — the
0.4.0 host stubs pass no `metadata=`, and the daemon answers
`unauthenticated` to every host RPC except `Register`.

### Changed (breaking)
- **`call_tool` and `execute_action` no longer swallow exceptions.** The default
  decorator dispatch used to catch every `Exception` and flatten it into
  `{"success": False, "error": str(e)}`, which is why every failure looked the
  same. Exceptions now reach the servicer, which turns them into a *coded*
  result (see `errors.py` below). An unknown tool or action raises `NotFound`
  instead of returning a dict.
  **Migration:** none for a plugin that returns dicts from its own `call_tool`
  override — that path is unchanged. A plugin that called
  `super().call_tool(...)` and inspected the returned `error` key for the
  unknown-tool case must catch `NotFound` instead.
- `Plugin.stt_transcribe` gained a third parameter, `options: SttOptions | None`
  — the per-utterance language hint and wake-word bias the daemon puts on the
  first audio chunk. **A 0.5-era two-argument override keeps working**: the
  servicer inspects the signature once at construction and passes only what the
  override accepts. Add `options=None` when you want the hint.
- `HostClient` is split in two. `HostClientBootstrap(daemon_addr, plugin_id)`
  can make exactly one call, `register(port, capabilities, auth_token)`, which
  returns `(response, host)` where `host` is an authenticated `HostClient`
  that owns the channel — or `None` if the daemon refused or issued no token.
  `HostClient` cannot be constructed without a session token, so no object
  exists on which an unauthenticated `log()` / `fire_trigger()` /
  `set_variable()` is reachable.
- Every authenticated stub call carries
  `metadata=(("x-session-token", token),)`.
- `DaemonClient` creation and the chat firehose are gated on `is_client()`,
  not on `response.client_session_token` being non-empty. Since SECURITY(B1)
  the daemon issues a token to *every* plugin, so the old test was trivially
  true: a trigger-only plugin opened a `DaemonClient` it has no permission to
  use and retried the firehose every 2 s for the life of the process.
  Matches `runner.rs` and `plugin.ts`.

### Added
- **A trigger fired while handling a daemon call names the call that caused
  it.** A `grpc.aio.ServerInterceptor` binds the invocation lease into a
  `contextvars.ContextVar` around every capability call, and
  `HostClient.fire_trigger` reads it and attaches it as gRPC metadata
  (`spec/wire.yaml`'s `x-astra-cause`). The daemon redeems the lease to decide
  which conversation the trigger's output belongs in — today it lands in a
  freshly auto-created chat the user never sees, and with two chats driving one
  plugin at once nothing on the wire even distinguishes them.

  **The read is in the transport, deliberately.** `Plugin.fire_trigger` routes
  to `self.host` directly, bypassing any per-call context — and it is the path
  the docs teach. A read one layer up would leave exactly that one unstamped.

  **Nothing to do, and nothing to change.** A `ContextVar` is copied into every
  task `asyncio` creates, so `await`, `asyncio.create_task` and `asyncio.gather`
  all keep the cause.

  **`loop.run_in_executor` does not**, and that gap is documented and tested
  rather than papered over: a thread-pool worker sees no cause, so a fire from
  one is a root event. `contextvars.copy_context()` carries it across by hand,
  and there is a test that the workaround works. A wrong conversation is worse
  than an unattributed one, and nothing here guesses.

  **Inert until a daemon issues leases.** No daemon in the field does.
- `astra_plugin_sdk.causality`: `current_cause`, `cause_from_metadata`,
  `set_cause`, `CauseInterceptor`.
- `testing.FiredTrigger` records `caused_by`, in both `RecordingHost` (level 1)
  and `MockDaemon` (level 2, read off the metadata as it arrived on the socket).
  A plugin's own tests can now assert *where* a trigger's output was going to
  land, not only that it fired. The field is defaulted, so existing positional
  construction keeps working.
- `WireHarness.lease(cause)`: a block whose capability calls carry an invocation
  lease, so a test can issue a call the way the daemon will. A block rather than
  an argument on `call_tool`, which forwards `**arguments` to the tool — a
  keyword named `caused_by` would be indistinguishable from a tool parameter.
- `astra_plugin_sdk.wire`: the gRPC metadata keys, generated from
  `spec/wire.yaml`. `x-session-token` and `x-plugin-token` used to be spelled by
  hand in fifteen places across the three SDKs and the CLI. A metadata key is a
  map entry, so a misspelling is not an error — it is an absence, and absence is
  legal for all three. The typo silently removes authentication, or attribution,
  and says nothing.
- `limits`: `LEASE_TTL_SECS`, `LEASE_FIRE_GRACE_SECS`, `LEASE_MAX_FIRES`.
- **`astra_plugin_sdk.errors` — the error taxonomy (production plan §5.2).**
  Eight exceptions with the same eight codes the Rust and TypeScript SDKs use:
  `BadArguments`, `NotFound`, `NotConfigured`, `Unauthorized`, `RateLimited`,
  `Unavailable`, `Timeout`, `InternalError`, all deriving from `PluginError`
  (aliased `ToolError` / `ActionError`). Raise one from a tool, an action or a
  UI call and the SDK fills in **both** halves of the response: the legacy
  `string error` — now `CODE: message (hint)`, byte-identical to the Rust SDK's
  `wire_string` — and the structured `error_detail`, carrying `config_field`,
  `retry_after_ms` and `doc_url`. `raise NotConfigured("api_key")` is what turns
  "the tool failed" into a link to the exact settings field.
  A failure stays **in-band** (`success=false` on the response) rather than
  becoming a gRPC `Status`, because the AI loop has to read it; `grpc_status()`
  provides the fixed transport mapping for the streaming hooks, which have no
  in-band slot. Anything else a handler raises is adopted as `INTERNAL`, except
  `ValueError`/`TypeError` (→ `BAD_ARGUMENTS`), `KeyError` (→ `NOT_FOUND`),
  `TimeoutError` and `PermissionError`.
- **The six missing capability hooks (§5.4)**, each defaulting to
  "not implemented" — which the daemon reads as *hook absent*, so declaring
  them changes nothing for a plugin that does not override them:
  - `ai_complete(request)` — an **async generator** of `AiChunk`s (or bare
    strings for text deltas). The whole of the `ai_provider` capability, which
    no Python plugin could implement before. The SDK appends the terminating
    `done` chunk and turns a raised `PluginError` into the stream's in-band
    error chunk.
  - `tts_synthesize_stream(text, voice_id, speed, pitch)` — an async generator
    of `AudioChunk`s or raw `bytes`; the SDK flags the real last chunk
    `is_last`. (The daemon has no call site for `TtsSynthesizeStream` yet.)
  - `stt_load(model_path, use_gpu)`, `stt_unload()`, `stt_load_state()` — the
    model lifecycle that makes idle-unload actually free VRAM.
  - `tts_activate(cek, voice_id)` — one-time machine-bound sealing of a
    licensed voice's content key.
- `Plugin.stt_transcribe_stream(audio, options)` — streaming STT as an **async
  generator**, so a recognizer can emit partial results as the audio arrives.
  Overriding it takes precedence over `stt_transcribe`. Back-pressure is bounded
  by `limits.STT_AUDIO_CHANNEL_CAPACITY`, the same number the daemon's half of
  the bridge uses.
- **`HostClient.push_to_ui`, `HostClient.send_chat_message`,
  `HostClient.set_theme_contribution`.** Python could receive a `CallFromUi` and
  had no way to answer asynchronously; `client` was a capability no Python
  plugin could implement, because the session token is scoped to
  `PluginHostService` and the `DaemonClient`/`ChatService` route is
  `permission_denied` by construction. `send_chat_message` returns an async
  iterator of reply chunks. All three are gated on the matching `[permissions]`
  key (§5.6) — `push_to_ui`, `send_chat_message`, `set_theme_contribution`.
  `Plugin.push_to_ui(event, payload)` is the convenience wrapper.
- `astra_plugin_sdk.types` — `AiCompleteRequest` (with `reasoning_effort` and
  `show_reasoning`), `AiChunk`, `AiMessage`, `AiToolCall`, `AudioChunk`,
  `SttOptions`, `SttLoadState`, `SttLoadStatus`, `ThemeContribution`. Plain
  dataclasses with `from_proto`/`to_proto`, so a plugin never imports
  `plugin_pb2`.
- **`ASTRA_PLUGIN_CAPABILITIES`** is read and supersedes capability discovery —
  the manifest is the authority, and `plugin.toml` is not reliably next to the
  executable in a packaged bundle. A set-but-empty value is the daemon saying
  this manifest declares none and is obeyed; only the variable being *absent*
  falls back to probing the subclass. `--capabilities` on the command line is
  still honoured and outranks it, for a harness or a `dev` sideload.

  The daemon states it in the environment rather than on argv **because of this
  package**. Published 0.4.0 calls `argparse.ArgumentParser.parse_args()`, which
  prints `error: unrecognized arguments` and `sys.exit(2)` before the gRPC
  server binds — so a daemon that appended one new flag would have stopped every
  already-installed Python plugin from starting, and no release here could have
  rescued them. `parse_known_args()` below is the belt to that braces.
- Unknown arguments are now warned about instead of aborting the process
  (`parse_known_args`), so a daemon that learns a new flag cannot kill a plugin
  built against this version.
- Capability discovery (the fallback path) infers `ai_provider` from an
  `ai_complete` override rather than from `ai_get_models`, which is deprecated
  and returns `[]` by default — a provider that implemented the hook that
  matters used to register without the capability that names it.
- `astra_plugin_sdk.auth` — `CapabilityAuthInterceptor` guards the plugin's own
  `PluginCapabilityService` by demanding the spawn-time `--auth-token` back in
  the `x-plugin-token` header. Staged via `ASTRA_PLUGIN_CAPABILITY_AUTH`.
  **The daemon now ships its half**: it presents the token on every call into a
  plugin and sets that variable to `require` on every spawn, so a plugin
  enforces with nothing to configure. The default stays `warn`, which is what a
  daemon too old to send the header leaves a plugin in — the variable's absence
  is the only signal such a daemon gives.
- `HostClientBootstrap` exported from the package root.
- `__version__` is now kept in lockstep with `pyproject.toml` (it had drifted
  to `0.3.0` while the package shipped as 0.4.0).
- **`py.typed` (production plan §5.8).** The PEP 561 marker, listed in
  `[tool.setuptools.package-data]` so it actually reaches the wheel. Without it
  every annotation this package ships was invisible to a type checker running in
  a plugin's own repo — which is precisely where they are meant to help.
- **The seven capability types, as dataclasses with `to_proto()` (§5.8).**
  `ToolDef`, `VoiceInfo`, `AiModelInfo`, `FieldDef`, `ActionTypeDef`,
  `TriggerTypeDef`, `UiContribution`, plus `DropdownOption` / `FieldCondition`
  for the two things a field nests. Each capability hook now returns these
  instead of `list[dict]`.
  **Dicts still work for one more minor**, with a `DeprecationWarning` naming
  the hook and the type to switch to; they are removed in the release after
  next. A typo in a legacy dict now names the key and lists the valid ones,
  instead of the protobuf `ValueError` it used to raise from inside the
  servicer on the daemon's first call. `@tool` / `@action` / `@trigger` and the
  `Field` builder produce the dataclasses, so a plugin that uses the SDK's own
  helpers never sees the warning. `_field_dict_to_proto`, the bespoke converter
  that existed because `Msg(**d)` cannot build sub-messages, is gone — every
  type nests properly now.
- **`@ui_call`, and `@ui_page` / `@ui_slot` / `@ui_effect` / `@ui_overlay` /
  `@ui_inject` as *registering* decorators (§5.8).** `@ui_call` on a method
  makes it reachable from the plugin's own iframe over `CallFromUi`;
  `Plugin.handle_ui_call` dispatches to it, so UI→backend calls no longer need
  a hand-written `if/elif` chain and an unknown method answers `NOT_FOUND`
  listing the ones that exist. The five contribution decorators go on the
  Plugin **class** and `Plugin.get_ui_contributions` returns what they
  registered.
  **Why:** the old `Plugin.ui_page(...)` was a `@staticmethod` that built a dict
  and handed it back for the author to plumb into `get_ui_contributions` — and
  the SDK's own documented example did not, in seven translations. A builder
  whose return value must be remembered is a builder that gets dropped. The
  builders still exist, unchanged apart from returning `UiContribution`, for a
  plugin that assembles its contributions at runtime.
- **A startup assertion that the loaded proto has not revived a retired field
  name (§5.8, `astra_plugin_sdk.reserved`).** Rust gets a compile error for
  this; Python got an `AttributeError` on the one line that touched the field,
  typically inside the handler that runs when a user changes a setting — so a
  broken build shipped and failed later, in the field. `Plugin.run()` now checks
  the `reserved` declarations against the descriptors actually loaded, before
  binding the port, and refuses to start on a stale or foreign `plugin_pb2`.
- **`astra_plugin_sdk.testing` — the two-level test harness (§5.6).**
  - `Harness` (level 1): the plugin driven through its own gRPC servicer,
    in-process and synchronous, so a plugin author's test is a plain
    `def test_x():` with no `pytest-asyncio` and no event-loop fixtures.
    Tool dispatch, schemas (`h.schema`, `h.assert_schema_accepts`), actions, UI
    calls, config, language, active triggers, deterministic `h.stt(chunks)`.
  - `RecordingHost`: every host call recorded — `fired_triggers()`, `logs()`,
    `variables()`, `ui_pushes()` — with `fail_next` / `fail_always` failure
    injection, which is the only way to reach the branch a plugin takes when
    the daemon denies a permission. Arming a failure on a method that does not
    exist is refused, because a typo there silently arms nothing.
  - `WireHarness` + `MockDaemon` (level 2): the plugin's real `run()` path
    registering over loopback gRPC against a mock `PluginHostService` that
    enforces the daemon's own rules — `Register` exempt, `x-session-token` on
    everything else, `permission_denied` on request. Catches handler
    registration by wire path, descriptor mismatch, the capability interceptor
    in its `require` stage, and stream back-pressure.
  - Fixtures, registered as a pytest plugin (no `conftest.py` to write):
    `astra_harness`, `astra_wire`, `golden_pcm`, `wake_seed`, `fuzz_config`,
    plus `wake_seed_burst()` (the 8-second wake-word dump in 100 ms batches)
    and `backpressure_burst()` (more chunks than the 500-slot audio queue
    holds, each stamped with its index).
  - `pip install astra-plugin-sdk[test]` installs pytest; the harness itself
    needs nothing the SDK does not already depend on.
- **`logging` is routed into `PluginLog` (§5.10, `install_logging_bridge`).**
  `logging.getLogger(__name__).info(...)` now reaches Astra's log pane, from
  any thread, including from before registration completes. Installed
  automatically by `Plugin.run()`. The queue is bounded (an unbounded one in
  front of a stalled daemon is an OOM kill reported to the user as a crash),
  overflow is counted and reported rather than silent, and the transport's own
  loggers are never forwarded — forwarding a `grpc` record over `grpc` is how a
  bridge eats itself.

### Deprecated

Removed in **0.7.0** — two minors and one quarter, the minimum window
`docs/en/versioning.md` promises. Each emits a `DeprecationWarning` naming the
replacement, so `python -W error::DeprecationWarning -m pytest` turns the whole
list into a CI gate you can hold yourself to before the removal lands.

- **A `dict` where a capability dataclass is expected.** `coerce()` accepts one
  and warns, naming the hook and the class to return instead
  (`capability_types.py`). Replacement: the dataclass — `ToolDef`, `VoiceInfo`,
  `AudioData`, `SttEvent`, `AiModelInfo`, `FieldDef`, `UiContribution` — or its
  `to_proto()`. **The runtime warning says dicts are accepted "for one more
  minor release"; the binding number is 0.7.0**, per the policy, and
  `docs/en/versioning.md` is the table that settles it.
- **`ai_get_models()`** — the daemon never asks: `all_ai_providers` hardcodes
  `supports_model_discovery=false`. No replacement; the chosen model arrives on
  the `AiComplete` request. Recorded as `deprecated_in: "0.6"` /
  `removed_in: "0.8"` on the `AiGetModels` row of `spec/hooks.yaml` — the row is
  versioned against the Rust crate, which is the number the spec's rows use.

### Fixed
- **Registration is logged through the bridge, not only printed.** `Plugin.run`
  now emits `log.info("Registered with Astra …")` next to the existing
  `print`, which the logging bridge turns into a `PluginLog`. Two things follow:
  every Python plugin makes at least one authenticated host call on start — so
  `astra-plugin test` can assert a plugin talked to the daemon at all, and a
  host client that stopped sending `x-session-token` cannot pass conformance —
  and the bridge's stderr handler writes the line unbuffered, which is a second
  readiness signal for the daemon (it accepts a first line on either stream)
  even if this process's stdout is block-buffered for a reason the SDK cannot
  reach.
- `plugin_pb2.py` / `plugin_pb2_grpc.py` regenerated from the vendored proto.
  They had drifted: `tools/sync-proto.sh` copies `plugin.proto` and
  `tools/check-proto.sh` verifies the copy, but **nothing regenerates or checks
  the Python stubs**, so they still described `UninstallPlugin` as taking a
  `PluginIdRequest` several proto revisions after it stopped. Every stale method
  was on `PluginService` — the UI-facing service no plugin touches — so nothing
  broke, but the same gap would have silently dropped the §5.2 `error_detail`
  field. A CI check belongs with the conformance work in §5.7.
- **A handler that raises no longer takes the plugin with it (§5.10).** Every
  servicer method now catches `BaseException`, not `Exception`. The difference
  is not academic: `SystemExit` is not an `Exception`, so a library calling
  `sys.exit()` on a bad configuration escaped the handler, killed the `grpc.aio`
  RPC task, and left a plugin that was alive, passing its health check, and
  answering nothing. `asyncio.CancelledError` is deliberately re-raised —
  swallowing it turns a clean shutdown into a hang.
- The nine hooks that previously had no error handling at all are covered:
  `list_tools`, `tts_list_voices`, `stt_get_languages`, the two config-field
  hooks, `ai_get_models`, the two type-list hooks and `get_ui_contributions`
  fail with a status instead of an unhandled exception; `on_config_changed`,
  `on_language_changed` and `on_active_triggers` report rather than escaping as
  an UNKNOWN transport fault while the plugin runs on with stale state; a
  raising `health_check` answers `healthy=false` with the reason instead of
  looking like a dead process; and a raising `on_shutdown` no longer stops the
  shutdown, which the daemon's grace timer would otherwise end with a SIGKILL.
- `PluginError.detail` carries `traceback.format_exception` output for the
  exception that was adopted. It goes to the logger — and from there to the
  daemon's per-plugin log — and deliberately **not** into the response: the
  legacy `error` string is read by the AI loop, and a Python stack trace in the
  model's context costs tokens and teaches it nothing.
- `Plugin` publishes `port` once its capability server binds, and `_stop_event`
  so an embedder can stop it. `loop.add_signal_handler` failing off the main
  thread is no longer fatal — it raises `ValueError`, not the
  `NotImplementedError` the old code caught, so a plugin embedded in a larger
  process refused to start.
- **`Shutdown` now ends the process, not merely the gRPC server.** The handler
  stopped `self._server` and returned, while `_run_async` stayed parked on
  `_stop_event.wait()` — so the interpreter went on living with nothing left to
  serve, the daemon's grace timer expired, and the process group was SIGKILLed.
  Every Python plugin was killed rather than stopped, on every restart and every
  quit, and `on_shutdown`'s cleanup never ran on a user's machine.
  `astra-plugin test` reports the old behaviour as "the process was still
  running 5s after Shutdown"; the regression test is
  `test_shutdown_makes_the_process_exit_and_not_merely_the_server_stop`.
  `Shutdown` hands off to `_run_async`'s tidy path rather than duplicating it,
  so `on_shutdown` still runs exactly once.
- `Harness.call_tool` / `execute_action` / `ui_call` and their `WireHarness`
  counterparts take the RPC's target as a **positional-only** parameter. Written
  `call_tool(self, name, **arguments)`, a tool with a parameter of its own
  called `name` — which the scaffolded `hello` has, and which is about as common
  as a parameter gets — raised `TypeError: got multiple values for argument
  'name'`, with no spelling of the call that worked.
- `inspect.iscoroutinefunction`, not `asyncio.iscoroutinefunction`, in the
  `@tool` and `@action` dispatch. The latter is deprecated since 3.14 and
  removed in 3.16, and it made a freshly scaffolded plugin's first test run
  print a `DeprecationWarning` about the SDK.

### Version
- Still **0.5.0**, not 0.6.0. PyPI is at 0.4.0, so 0.5.0 has never shipped and
  these breaking changes land inside it rather than spending a minor nobody can
  install. Bumping would also strand the CLI's Python scaffold, which pins
  `astra-plugin-sdk>=0.5,<0.6`.

## [0.4.0] — 2026-05-24

### Added
- `Plugin.tts_config_fields()` and `Plugin.stt_config_fields()` hooks
  (default `[]`). A plugin's TTS/STT provider can declare extra
  Voice-settings fields the daemon renders generically via its
  `DynamicField` component. Field dicts mirror `FieldDefinitionMsg`:
  ``{id, label, field_type, default_value, min, max, has_min, ...}``.
  Internally backed by new RPCs `TtsGetConfigFields` /
  `SttGetConfigFields`.

### Fixed
- `plugin_pb2_grpc.py` regenerated import: top-level
  `import plugin_pb2` → relative `from . import plugin_pb2`, so
  the SDK imports correctly when installed via pip.

### Daemon compatibility
- Requires the data-driven Voice settings work in `astra-rs:refactor/
  voice-architecture` (Wave 4.2g-5).

## [0.3.0] — unreleased

### Added
- `Plugin.stt_transcribe(audio, sample_rate)` — non-streaming STT
  hook (default `raise NotImplementedError`). The SDK accumulates
  every `PluginAudioChunk` the daemon streams over `SttProcess`,
  then calls this once with the concatenated PCM payload. Returns
  either a transcript string or a dict
  ``{text, is_final, confidence, language}``.
- `SttProcess` servicer added — previously the RPC returned
  `UNIMPLEMENTED` for any plugin.

### Fixed
- Proto stubs (`plugin_pb2.py`, `plugin_pb2_grpc.py`) regenerated
  to match the canonical proto. Before this version,
  `daemon_client.py` imported `SubmitUserMessageResponse` /
  `FirehoseEventMsg` from outdated stubs and the package would
  crash on import in any plugin.

## [0.2.0] — 2025

Earlier development; see git history.

[0.5.0]: https://github.com/mihailinl/AstraPlugins/compare/python-v0.4.0...HEAD
[0.4.0]: https://github.com/mihailinl/AstraPlugins/compare/python-v0.3.0...python-v0.4.0
[0.3.0]: https://github.com/mihailinl/AstraPlugins/compare/python-v0.2.0...python-v0.3.0
[0.2.0]: https://github.com/mihailinl/AstraPlugins/releases/tag/python-v0.2.0
