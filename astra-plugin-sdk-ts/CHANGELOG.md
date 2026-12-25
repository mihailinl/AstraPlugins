# Changelog — `astra-plugin-sdk` (TypeScript)

All notable changes to this package. Format roughly follows
[Keep a Changelog](https://keepachangelog.com/), versions follow
[SemVer](https://semver.org/).

This package is published to npm by the release train in
`.github/workflows/release-sdks.yml`, which runs on a single
`sdk-v<VERSION>` git tag and publishes all three SDKs together. That tag
names the Rust crate's version; this package keeps its own.

**Deprecation policy** — `docs/en/versioning.md`. Nothing is deprecated for less
than two minors and one quarter; a deprecation note names its replacement; and a
**removal appears under a `BREAKING` heading in this file**, naming what went and
what replaced it. Deprecations live under `### Deprecated`, with the release they
are removable in.

## [0.7.6] — unreleased

### Added

- **A folder an update leaves alone: `ctx.dataDir()`.** An update replaces the plugin's own folder, which is its
  working directory too, so a sign-in or a history saved there was gone with the next version. The new
  folder is the one Astra names in `ASTRA_PLUGIN_DATA_DIR`; an Astra that names none gets
  `astra-plugin-data/<plugin id>` among the user's local data, and what was saved there moves over in one
  rename once Astra names one. What cannot be moved stays in use where it is.
- `Harness.withDataDir(..)`. Without it a plugin under test gets an empty folder among the temporary
  files, never the developer's own.
- A test double typed as `PluginContext` needs a `dataDir()` now.

## [0.7.5] — 2026-12-18

### Added

- **Model hints: `maxOutputTokens` and `reasoningEfforts`, and an opt-in to `maxTokens` 0**
  (Astra's `PluginAiModelHints` fields 4 and 5, `PluginRegisterRequest.max_tokens_zero_is_default`).
  `AiModelHints.maxOutputTokens` is the most the model writes in one reply; Astra never asks for
  more. `reasoningEfforts` lists the levels the person can pick for it, in the words
  `AiCompleteRequest.reasoningEffort` carries (`AiReasoningEffort`: `"off" | "low" | "medium" |
  "high" | "max"`); a model that cannot reason lists just `"off"`, and none listed leaves it to
  Astra, which decides from the model's name as before. The words go on the wire as written, and
  `astra-plugin test` fails on one Astra would ignore. A new opt-in, `ai: { maxTokensZeroIsDefault:
  true }` in `plugin({...})` or `aiMaxTokensZeroIsDefault()` on a class, `false` by default: a
  plugin whose `complete` leaves `max_tokens` out of the upstream request when `maxTokens` is `0`
  sets it, and is then sent `0` ("use your provider's default limit") instead of 4096 when the
  person set no limit, so a long reply (a whole file written through a tool call) is no longer cut
  at 4096 tokens. The SDK never opts in for you, so a plugin that forwards `maxTokens` as it is
  keeps receiving a number; an OpenAI-style API answers `max_tokens: 0` with a 400.
  `HostClient.register` takes it as `maxTokensZeroIsDefault`, and the mock daemon's
  `RegisterRecord` carries it.
  Read by no Astra release yet: the change is on Astra's `main` and ships with its next
  release. An Astra that predates the three fields
  ignores them and keeps sending 4096.
- **Native widgets** (`[capabilities] native_widgets`, `[[native_widgets]]`): widgets Astra
  draws on its taskbar and island from trees of GPUI's building blocks, with clicks and wheel
  turns coming back. `div`, `text`, `img`, `icon`, `canvas`, `progress`, `clock` with GPUI's
  style names in camelCase, `relative`, `linearGradient`, `Widget` and `NativeWidgetPublisher`;
  `plugin({ nativeWidgets: { publisher, action } })` or `nativeWidgets` / `nativeWidgetAction` on
  a `Plugin`; harness `nativeWidgets()`. One tree is written the same way by all three SDKs
  (`testdata/native-widget/kitchen-sink.json`). Formats: `bar.s` / `bar.m` / `bar.l` (the taskbar), `island.s` / `island.m` / `island.l` (2 × 2, 4 × 2 and 4 × 4 cells of the island's Home grid) and `flyout`. Astra reads the trees from its `main`, in no Astra release yet; they ship with its next release.
- **`DaemonInfo.coreState?: string`** — `PluginDaemonInfoResponse.core_state`
  (field 5), the voice core's state; see *Changed* below. Optional, so a
  `DaemonInfo` literal written before the field still compiles (`language` was
  made required and needed a BREAKING note; this does not). `""` means "not
  told", never "stopped". `MockDaemonOptions.coreState` sets what the mock
  answers (empty by default, as Astra answers a plugin it has not granted
  `state_changed`), and the mock's `GetDaemonInfo` now carries `language` too.
- **`AstraEvent.character_wardrobe_changed`** (`CharacterWardrobeChangedEvent`, field 58): the
  worn character's wardrobe moved. A doorbell like `character_library_changed`: a plugin gets the
  `generation` alone (`0` means "refetch"), never a part, outfit or garment name. No typed hook;
  it reaches `onEvent` / `events.on` as `character_wardrobe_changed`. Astra `9c4080508`, on
  Astra's `main`, in no Astra release yet.

### Changed (Astra `28c5682b3` — #782)

**The snapshot and `core_state` are from Astra 0.2.9.** On 0.2.8 the stream starts
silent — wait for events — and `core_state` is absent (it reads as `""`). A plugin that
needs the snapshot can set `min_astra_version = "0.2.9"`.

- **A subscription opens with what is true now.** `subscribeEvents` used to say
  nothing until something changed, so a plugin waiting for "the core is ready and
  Astra is unlocked" waited for ever: with the microphone idle nothing changes,
  and without a passcode `lock_state_changed` never comes. It now begins with a
  snapshot — first `lock_state_changed` (`locked`, `passcode_set`), then
  `state_changed` with `previous` **equal to** `current` — and begins with one
  again after every reconnect. The snapshot passes the same filters as a live
  event: the granted `types`, the plugin's own filter and the lock filter, so
  while Astra is locked only the lock event arrives. **A `state_changed` whose
  two states are equal is not a transition**, and `onStateChanged` now runs once
  at start: a handler that acts on every call acts on the snapshot too.
  `lock_state_changed` has no typed hook and reaches `onEvent` / `events.on`.
- **`getDaemonInfo().coreState` is the voice core's state**, in `state_changed`'s
  words: `stopped`, `ready`, `listening`, `capturing`, `processing`, `speaking`,
  `error`. It is empty unless the plugin is granted `state_changed` in its
  `subscribe_events` types, and empty while Astra is locked — the stream's own
  rule. `state` is the daemon process and is always `"running"`; it never was
  the voice core's, and a plugin that read it as such now finds `running` for ever.
- **`ready` is not "idle".** While the microphone is on and waiting, the core is
  in `listening`: Astra starts in `ready` and moves to `listening` when its
  microphone opens, so a plugin that waits for `ready` to mean "idle, waiting
  for the user" is waiting for the wrong word. This is not new in #782 — Astra
  0.2.8 already behaves so — and is written down now because the snapshot hands
  a plugin the core's state the moment it subscribes.
- Documented in [`docs/en/3-reference/permissions.md`](../docs/en/3-reference/permissions.md),
  the SDK pages and the docstrings of `getDaemonInfo`, `subscribeEvents` and
  `onStateChanged`.

## [0.7.4] — 2026-11-14

**What the powers do, as Astra's `main` enforces them (Astra PR #190, 2026-11-14).** `fire_trigger` fires only the calling plugin's own triggers, a bare name meaning its own `plugin__<id>__<name>`, and a built-in type (`text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, `random_result`) or another plugin's trigger is refused; a command offered with `propose_commands` and kept never runs at the person's own full trust — Astra asks before each dangerous action it takes, and its AI steps are not trusted automation; `request_settings_change` cannot ask for `ai.system_prompt`, and its card shows every value whole, a value over 2,000 characters being refused before any card. The protocol itself did not change in that PR.

### Added

- `Host.getAiSettings()` / `HostClient.getAiSettings()` and the `AiSettings`
  type — the user's chat provider, model and endpoint (`provider`, `model`,
  `apiBaseUrl`, `isLoopback`), never a key. Needs the new `read_ai_settings`
  permission. For a plugin that calls the user's model itself, so it never reads
  Astra's files for it. An Astra older than the call answers `UNIMPLEMENTED`.
  `RecordingHost` takes the answer as its fourth constructor argument; the mock
  daemon answers a loopback Ollama. Plugin code calls `ctx.getAiSettings()`,
  which rejects with a clear error when there is no host or the host lacks the
  method. Additive (a 0.7.x release): `Host.getAiSettings` is OPTIONAL on the
  interface, so a `Host` implemented outside this package keeps compiling.
- **An AI provider's model list is asked for again, with hints.** Astra (from
  `17587566b`) calls `AiGetModels` when the plugin starts and on the AI page's
  refresh, and offers the list in its model picker; the chosen model arrives on
  `AiCompleteRequest.model` (`""` = `defaultModel`). New types `AiModelHints`
  (`toolLoading?: "" | "all"`, `acceptsImages?`, `contextWindow?`),
  `AiModelList` (`models`, `defaultModel?`, `providerHints?`) and `AiImage`
  (`mimeType`, `data: Buffer`, `filename`), `AiModelInfo.hints?` and
  `AiMessage.images?`. `ai.models` in `plugin({...})` takes the list or a
  function of the context (sync or async). `Plugin.aiGetModels()` returns
  `AiModelList`, whose `defaultModel` is now optional — an override returning
  `{ models, defaultModel }` still type-checks. **Hints change only Astra's
  turns on that model, and only in a daemon built with the
  `plugin-provider-slots` feature.** `Harness.aiGetModels()` returns the list as
  it crossed the wire.
- **The capability server receives messages up to
  `limits.PLUGIN_MAX_MESSAGE_BYTES` (64 MiB)** (`grpc.max_receive_message_length`),
  where grpc-js's default was 4 MiB: a model whose hints say `acceptsImages` is
  sent up to `limits.PLUGIN_IMAGE_REQUEST_MAX_BYTES` (20 MiB) of pictures in one
  `AiComplete`, which the default would refuse as `RESOURCE_EXHAUSTED`.
- **A plugin can speak in Astra's voice** (Astra `d6fc58808`):
  `ctx.speak(text)` (and `Host.speak` / `HostClient.speak`) resolves with a
  `SpeakResult` — `outcome` is `"SPOKEN"`, `"STOPPED"` (silence was asked for —
  **not an error**), `"NOT_SPOKEN"` with `error` (a `PluginErrorDetail`, as on a
  chat chunk) saying why, or `"UNSPECIFIED"` for an outcome this SDK does not
  know: `PLUGIN_ERROR_BAD_ARGUMENTS` (empty, or longer than
  `limits.SPEAK_TEXT_MAX_CHARS` = 300 characters — refused, never cut),
  `PLUGIN_ERROR_RATE_LIMITED` with `retryAfterMs` (450 characters of airtime at
  once, then 3 a second, each call costing at least 20), `PLUGIN_ERROR_UNAVAILABLE` (voice off, Astra locked,
  no voice). The call lasts as long as the speech. `ctx.stopSpeaking()` stops
  everything this plugin queued. Both need the new **`speak`** permission —
  **high-risk**, its own consent checkbox, not refused to a local import — and
  `speak` also an account that opens Astra and the person's reply voice on. The
  SDK checks no limit itself.
- **`ctx.getUserIdentity()`** (and `Host.getUserIdentity`) → `UserIdentity`
  (`installId`, `signedIn`, `authorized`, `accountId`): pseudonyms for this
  installation and the signed-in account, made for this plugin alone — never the
  account's own id, a name, an email or a hardware serial. Needs the new
  `read_user_identity` permission (not high-risk, not refused to a local import).
- New types `SpeechOutcome`, `SpeakResult`, `UserIdentity`. The three `Host`
  methods are OPTIONAL, like `getAiSettings`, so a `Host` implemented outside
  this package keeps compiling; the `ctx` helpers reject with a clear error when
  the host lacks one. An Astra older than the calls answers `UNIMPLEMENTED`.
- Testing: `RecordingHost.speakResult` (heard by default), `userIdentity`,
  `spoken()` and `stopCount()`; the mock daemon answers `Speak` from
  `speakResponse` (wire shape) and `GetUserIdentity` from `userIdentity`, and
  `spoken()` lists what arrived with the session token.
- **A tool can receive the pictures the person attached** (Astra `4b5d3081f`;
  **in no Astra release yet** — the daemon sends them only when built with the
  `plugin-provider-slots` build feature). A tool declares it with
  `wantsAttachments: true` in `tool({...})` or on a class-based plugin's
  `ToolDef` (new optional member, absent = `false`) — always sent as
  `PluginToolDef.wants_attachments` in `ListTools` — and its handler reads
  `ctx.attachments` → `readonly AiImage[]` (`mimeType`, `data: Buffer`,
  `filename`): the pictures on the new `PluginCallToolRequest.attachments`, read
  through a per-call store like `ctx.invocation` (`currentAttachments()` where
  no context is to hand); an empty array everywhere else. Astra sends them only
  to a tool that declared the flag, of a plugin granted the new permission
  **`receive_attachments`** — **high-risk**, its own consent checkbox, not
  refused to a local import — on a call made while answering a message the
  person sent in a conversation; only that message's pictures, at most
  `limits.IMAGE_INPUT_MAX_IMAGES` (4, new in `spec/limits.yaml`) and 20 MiB, the
  newest kept, each under its bare file name. When some were not sent, the model
  is told, after the result; the plugin just gets fewer. Today Astra's chat
  composer scales every attached picture to at most 768 px JPEG, keeping the
  original file name. Testing: `Harness.callTool` and `MockDaemon`'s `callTool`
  take `{ attachments }` beside `{ conversationId }`. Additive: every existing
  tool and `ToolDef` is unchanged; `PluginContext` gained a member, as it did
  for `speak`.
- **A plugin can draw pictures: the `image_provider` capability** (Astra
  `21790d761`, branch `feat/plugin-api-gaps`; **in no Astra release yet** — the
  daemon asks only when built with the `plugin-provider-slots` build feature).
  `plugin({ image: { generate(req, ctx), models? } })`, or override
  `imageGenerate(req)` and `imageGetModels()` on a `Plugin` subclass:
  `ImageGenerate` is the required hook, `ImageGetModels` the optional one (no
  `models`, or no override, answers `UNIMPLEMENTED`, "no list"). New:
  `ImageRequest` (`prompt`, `aspectRatio`, `model`, `inputImages: AiImage[]`),
  `ImageResponse`, `ImageErrorCode`, `ImageModelInfo` (`id`, `name`,
  `acceptsInputImages`), `ImageModelList`, `ImageDefinition`, and the builders
  `ImageGeneration.drawn(bytes, { mimeType?, caption? })` (the type read from
  the bytes by `ImageGeneration.mimeTypeOf` when omitted) and
  `ImageGeneration.refuse(code, message, retryAfterSecs)`, which checks the
  code; `ImageGeneration.ASPECT_RATIOS` and `ERROR_CODES`. `generate` may also
  return the picture's bytes; an answer that is neither a picture nor a refusal
  throws. A refusal is an answer in `errorCode`, as `webSearch`'s is: `refused`
  (the prompt was declined) ends the call, the other four let Astra try the
  person's own image provider; a throw is a status, which Astra reads as a
  broken plugin. Astra asks for ONE picture per call, checks it by its bytes
  (PNG, JPEG or WEBP), and sends `inputImages` only to a model the list marks
  `acceptsInputImages`. Defining `image` (or overriding `imageGenerate`)
  registers `image_provider` when no manifest list is passed. Testing:
  `Harness.imageGenerate(prompt, { aspectRatio, model, inputImages })` and
  `Harness.imageGetModels()`; over a socket, `MockDaemon`'s
  `wire.unary("ImageGenerate", …)`. Additive. Guide:
  `docs/en/image-provider-plugins.md`.

- **A plugin can ask the person to change a setting** (Astra `8c36a7033`,
  branch `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built
  with the `plugin-requests` build feature takes requests, a newer one without it
  answers `"REFUSED"` with the code `not_compiled`, and an older one fails the call
  with `UNIMPLEMENTED`):
  `ctx.requestSettingsChange(changes, reason)` (and the optional
  `Host.requestSettingsChange`, implemented by `HostClient`) resolves a
  `SettingsChangeResult`. `changes` is `SettingChange[]` — `{ path, value }`,
  each `value` any JSON value, serialised into `value_json`; a value JSON cannot
  hold (`undefined`, a function, `NaN`, `Infinity`, which `JSON.stringify` would
  quietly turn into `null`) throws a `TypeError` before anything is sent. Only
  the settings the assistant itself may change can be asked for; the person sees
  a card naming the plugin, each setting as it is and as it would be, and
  `reason`, and all of them change or none. `outcome` is `"APPLIED"`,
  `"UNCHANGED"` (nobody was asked), `"DECLINED"` (now, or before — do not ask
  again unasked), `"TIMED_OUT"`, `"REFUSED"`, or `"UNSPECIFIED"` for an outcome
  this SDK does not know; `code` (`not_compiled`, `locked`, `invalid`,
  `too_many`, `reason_too_long`, `busy`, `rate_limited`,
  `not_assistant_editable`, `invalid_value`, `unknown_choice`, `needs_api_key`,
  `needs_stt_provider`, `provider_unreachable`, `stale`, `stopped`,
  `write_refused`) and `refusedPath` are `""` unless refused, and `error` — with
  `retryAfterMs` for `rate_limited` (a burst of two requests, then one every two
  minutes) — is present only when the daemon sent one. The current values are
  never returned. **The call lasts until the person answers or the card
  expires** (Astra's confirmation timeout, at least 30 s, 120 s by default); the
  SDK puts no deadline on it. At most `limits.SETTINGS_CHANGE_MAX_CHANGES` (8)
  changes and a reason of `limits.SETTINGS_CHANGE_REASON_MAX_CHARS` (140)
  characters, both new rows of `spec/limits.yaml` — the SDK checks neither; the
  daemon is the authority, refuses past them and never cuts. Needs the new
  **`request_settings_change`** permission (not high-risk, not refused to a local
  import: each request is a card the person answers) and an account that opens
  Astra. New types: `SettingChange`, `SettingsChangeOutcome`,
  `SettingsChangeResult`. Testing: `RecordingHost.settingsChangeResult` (applied
  by default) and `settingsChangeRequests()` (each value as the daemon would
  read it); `MockDaemon.settingsChangeResponse` (wire shape) and
  `settingsChangeRequests()`. Additive: the `Host` member is optional.

- **A plugin can offer the person a command to keep** (Astra `c42d091b2`, branch
  `feat/plugin-api-gaps`; **in no Astra release yet** — an Astra built with the
  `plugin-requests` build feature takes offers, a newer one without it answers
  `"REFUSED"` with the code `not_compiled`, and an older one fails the call with
  `UNIMPLEMENTED`): `ctx.proposeCommand(key, command, reason)` (and the optional
  `Host.proposeCommand`, implemented by `HostClient`) resolves a
  `CommandOfferResult`. `command` is ONE portable command — an object, or a
  string that is already its JSON, sent as it is; an object JSON cannot hold
  (`NaN`, `Infinity`, `undefined` or a function in a list, which
  `JSON.stringify` would quietly turn into `null`), or anything but an object or
  a string, throws a `TypeError` before anything is sent. The daemon reads it
  with the Workshop's own reader and allows Astra's built-in actions and
  triggers and this plugin's own — never another plugin's (`foreign_plugin`);
  `key` is the plugin's own name for it (1-64 of `a-z A-Z 0-9 . _ -`), and the
  same key offered again updates the same command. The person keeps it only from
  Astra's Workshop sheet — every trigger and step shown, an Enable switch.
  `outcome` is `"SAVED"` (with `enabled`: whether the command is on after it was
  kept), `"UNCHANGED"` (what is kept under the key came from this very offer,
  also after the person edited it; nobody was asked), `"DECLINED"` (now, or this
  very command before, until Astra restarts — record it and do not offer it
  again unasked), `"TIMED_OUT"`, `"REFUSED"`, or `"UNSPECIFIED"` for an outcome
  this SDK does not know; `code` (`not_compiled`, `locked`, `invalid_key`,
  `reason_too_long`, `too_large`, `invalid_command`, `foreign_plugin`, `busy`,
  `rate_limited`, `stopped`, `stale`, `write_refused`) is `""` unless refused,
  and `error` — with `retryAfterMs` for `rate_limited` (a burst of two offers,
  then one every two minutes) — is present only when the daemon sent one. **The
  call lasts until the person answers or the card expires**; the SDK puts no
  deadline on it. Offer one command at a time: a second offer while one waits is
  `busy`. At most `limits.PROPOSE_COMMAND_MAX_BYTES` (1 MiB) of JSON and a
  reason of `limits.PROPOSE_COMMAND_REASON_MAX_CHARS` (140) characters, both new
  rows of `spec/limits.yaml` — the SDK checks neither. Needs the new
  **`propose_commands`** permission (**high-risk**: its own consent checkbox,
  because a kept command runs later, on its triggers, never at the person's own full trust: Astra asks before each dangerous action it takes (a shell command, say); not refused
  to a local import) and an account that opens Astra. New types:
  `CommandOfferOutcome`, `CommandOfferResult`. New helper
  **`commandsFromAstraFile(text)`**: the commands of a `.astra` file Astra
  exported (`"astra-commands"` or `"astra-group"`, `version` a number), each
  without `source_id` and the portable command's local members; any other shape
  throws, and so does a number a JavaScript number cannot hold exactly (an
  integer past 2^53, or `1e300`) — the helper refuses rather than round it,
  where the Rust and Python helpers read it as written. Held to
  `testdata/astra-file/vectors.json`, shared with the Rust and Python SDKs
  (`tools/command-offer.test.mjs`). Testing: `RecordingHost.commandOfferResult`
  (saved and switched on by default) and `commandOffers()` (each command as the
  JSON the daemon would read); `MockDaemon.commandOfferResponse` (wire shape)
  and `commandOffers()`. Additive: the `Host` member is optional.
### Changed (Astra `d6fc58808`, no SDK change needed)

- **`auth_changed` is narrowed.** A plugin granted the event used to receive the
  account's own id, the person's display name and their plan. It now gets
  `authenticated`, `authorized`, `timestamp` and `account_id` — this plugin's
  pseudonym for the account, the value `getUserIdentity()` answers, and `""`
  unless the plugin holds `read_user_identity` and the account opens Astra.
  `user_id` and `user_name` arrive as `null` and `subscription_tier` as `""`,
  so a parser written for the old shape keeps parsing; none carries a value.

### Deprecated

- **`DaemonClient`** (`@deprecated`), removable in **0.9.0** at the earliest. It
  has done nothing since SDK 0.5.0: Astra accepts a plugin's session token on
  `PluginHostService` only, so every call it makes is refused. Use `ctx.host` and
  the context helpers — `ctx.sendChatMessage()`, `ctx.speak()`,
  `ctx.getUserIdentity()`, `host.subscribeEvents()`. Nothing is removed.

### Un-deprecated

- `Plugin.aiGetModels()` and `ai.models` — marked `@deprecated` because no
  daemon asked. Astra asks now; the tags are gone.

## [0.7.3] — 2026-10-24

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
0.7.2 compiles unchanged: the TypeScript SDK reads its descriptor at run time,
so a dropped field breaks nothing static, and nothing here ever called
`CoreService`'s `AcceptMove` / `StayInEdition` — grepped the whole package
before the sync, no hit outside the generated descriptor itself.

### Added
- **`VoiceService` gained three rpcs for the microphone-check screen** —
  `StartMicCheck`, `GetMicLevel`, `StopMicCheck` — with `MicCheckResponse` /
  `MicLevelResponse`. They measure the same capture listening uses (AstraAudio
  + echo cancellation + noise suppression) without changing the listening
  state; the check is leased and stops itself when unpolled. `src/generated/*`
  is regenerated from the re-synced slice.
- **`ChatService` gained three rpcs for a conversation's permission mode** —
  `GetConversationPermissions`, `SetConversationPermissionMode`,
  `RevokePermissionGrant` — with `ConversationPermissionsRequest`/`Response`,
  `SetConversationPermissionModeRequest`, `RevokePermissionGrantRequest`,
  `PermissionModeOption` and `PermissionGrant`. A pinned mode overrides the
  global one for one conversation; an empty mode clears the pin and inherits
  it again. `ConversationEventMsg` gained a matching
  `ToolPermissionEvaluatedEvt` oneof event, plus `AutomationToolTraceEvt` and
  `AssistantImageEvt` (a bounded preview of a picture the assistant drew,
  display-only). `ToolConfirmationRequestedEvt` gained `arguments`.
- **`ConfigService` gained `GetImageModels`** for the image-generation model
  picker, with `GetImageModelsRequest`/`Response` and `ImageModelInfo`.
  `AiSettings` gained `approval_provider`/`approval_model` and
  `image_provider`/`image_model`; `SafetySettings` gained `permission_mode`;
  `TestAiProviderResponse` gained `is_active_config`. `src/generated/*` is
  regenerated from the re-synced slice.
- **`PluginBrowseResponse` gained `access`/`accessRetryAfterMs`** for the
  Workshop door's catalogue-refusal state (`""` open, `"sign_in"`,
  `"not_owner"`) and the Retry button's one-per-minute renewal backoff in
  milliseconds. `CoreStateResponse` gained `legalPages`, the edition's
  `OpenSitePage` names for Settings → About (`["eula","privacy","offer"]` in
  the RU edition, empty in INTL). `MoveOfferResponse` gained `moreLabel`, the
  move notice's "more about the move" link text. `src/generated/*` is
  regenerated from the re-synced slice.
- **`ChatService` gained `StopAgentRun`** — the Stop button on one delegated
  agent run's own card, independent of `StopGeneration`: a run outlives the
  turn that started it, so the turn's Stop never reaches it. New messages
  `StopAgentRunRequest`/`StopAgentRunResponse`. `SubagentActivityEvt` gained
  `runId` (what the card's Stop sends), `label` (the run's short title) and,
  on `phase="finished"` only, its measured cost —
  `inputTokens`/`outputTokens`/`cachedInputTokens`/`reasoningTokens`/
  `roundsMeasured` (`roundsMeasured === 0` means unmeasured). `phase` also
  gained the value `"queued"` (doc comment only — still a plain string on
  the wire). `src/generated/*` is regenerated from the re-synced slice.
- **`CoreStateResponse` gained `overlayBackend`** — the native overlay's
  build-selected implementation (`"slint"` in ordinary builds, `"island"`
  only with the explicit island build feature), independent of the user's
  overlay enable setting. `CompanionMusicSettings` gained `sourceRules` (a
  `Record<string, string>` of source key -> `"music"`/`"not_music"`,
  written only by the UI; absent means `"auto"`) and `seenSources` (the
  players that have actually played while the sensor listened, written
  only by the daemon), with the new message `CompanionMusicSource`.
  `src/generated/*` is regenerated from the re-synced slice.

### Changed (generated code only)
- **`CoreService.AcceptMove` / `StayInEdition` are gone**, with
  `AcceptMoveRequest` / `MoveActionResponse`. Astra's edition move is now
  automatic and only TOLD (a notice, one button) rather than asked, so
  `MoveOfferResponse` drops `mode` / `offer_text` / `consent_text` /
  `problem` / `pressed_at` / `offer_sha256` / `consent_sha256` for `title` /
  `body` / `button` / `linux_line` / `linux_command` / `download_url`. The
  protocol integer stays `1`: no SDK ever wrapped either removed rpc.

## [0.7.2] — 2026-10-16

Additive: the `music_provider` and `web_search` capabilities, a knob for
provider settings fields, and desktop-widget UI calls now carry their
instance context. All four landed on master directly, without a version
bump or a CHANGELOG entry — couplings C4 caught it.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.7.1 compiles unchanged.

### Added
- **`handleWidgetUiCall(method, paramsJson, widget)`** (and `onWidgetCall` in
  `plugin({...})`), with a `WidgetContext` (`widgetId`, `instanceId`,
  `formatId`, `viewId`, `preview`, `active`, `width`, `height`,
  `configJson`) naming which desktop-widget instance made the call; `widget`
  is `undefined` for a caller that predates it. `handleUiCall` (no context)
  is still the default a plugin overrides for its own UI iframe; not
  overriding `handleWidgetUiCall` falls back to it, so an existing handler
  keeps working unchanged.
- **The `music_provider` capability.** `this.music.publish(services,
  sessions)` (or `music.publisher` in `plugin({...})`) feeds the daemon's
  `MusicSubscribe` stream; `musicControl` (required), `musicGetQueue`,
  `musicSearch` and `musicPlay` answer — `music: { control, getQueue, search,
  play }` in the definition style. `throw new MusicRefusal(code, message)` is
  a refusal in the response body. A session key the plugin never published is answered `not_found` before the hook runs. Harness: `musicSnapshot()`.
- **The `web_search` capability: `Plugin.webSearch(request)`, and `webSearch`
  in `plugin({...})`.** A plugin can be a web search provider the user picks
  for the assistant's `web_search` tool (Astra 0.2.7; set
  `min_astra_version`). It receives a `WebSearchRequest` (`query`, `count`
  clamped to 1..10, `freshness`, `country`, `language`; `""` means not asked
  for) and returns a `WebSearchResponse` or a bare `WebSearchHit[]`;
  `WebSearch.hits(...)` and `WebSearch.refuse(code, message, retryAfterSecs)`
  build one, and `refuse` rejects a code the daemon does not read. A refusal
  travels in the response body, never as a status; the SDK cuts hits to
  `count`. Not overriding it answers `UNIMPLEMENTED`; overriding it is what
  registers `web_search` when the daemon states no capability list. The
  testing `Harness` gained `webSearch(query, opts)`. `src/generated/*` is
  regenerated from the re-synced slice. Guide: `docs/en/web-search-plugins.md`.
- **`advanced` on `FieldDef` and on every `Field` builder's options**: marks a
  provider settings field as a tuning knob, which Astra's Voice page folds
  behind *Advanced settings*. The wire field already existed; nothing in this
  package set it.
- The protocol slice is re-synced once more: `CoreStateResponse.island_compiled_in`
  (the `island` build feature), `ConfigService.SaveWidgetPanel` with
  `WidgetPanelSettings`/`SaveWidgetPanelRequest`, and weather forecast fields
  (`CurrentWeatherResponse.apparent_temperature`,
  `DayForecastEntry.precipitation_mm`/`sunrise`/`sunset`,
  `WeatherForecastResponse.today`). `src/generated/*` is regenerated from it;
  nothing hand-written in this package changed.

## [0.7.1] — 2026-10-04

Additive. A tool call and an action can ask which conversation invoked them, and
answer in it later. The chat firehose stops retrying a refusal that cannot
change. Kazakh gets its plural rule, and the protocol is re-synced with the
daemon.

Nothing was removed, narrowed or renamed, so this is the patch slot per
[`docs/en/versioning.md`](../docs/en/versioning.md): *minor may break source
compatibility, patch is bug fixes and additions only*. Code written against
0.7.0 compiles unchanged — every new member is optional, and every new
parameter has a default.

**Why this number is 0.7.1 and not 0.7.0.** Until this entry, the heading below
said `[0.7.0] — unreleased` while npm had served 0.7.0 since
2026-08-25T04:33:04Z. The `sdk-v0.7.1` train's npm leg failed on 2026-08-24; the
`registries: npm` run that finished it (Release SDKs run 32808164014, dispatched
at `83c4a9f`) published the package, and its `released` summary job then went
red, counting the two legs it had been told to skip as missing. The run read as
failed, so nothing here was dated, and the additions below landed under a
heading whose version was already taken. `release-sdks.yml` gate 1 refuses a
version npm already has, so the next train could not have shipped from this
tree. Everything under this heading reached the tree after `83c4a9f`; what npm
serves as 0.7.0 is the section below it, as it read at that commit.

### Added
- **`Invocation`** and **`currentInvocation()`**, plus an OPTIONAL
  **`PluginContext.invocation`**. Inside a tool call or an action that a
  conversation's assistant turn made, `invocation.conversationId` is a UUID you
  MAY store — across restarts — and pass straight back as
  `sendChatMessage(text, { conversationId })`. It is the same `conversationId`
  that call already took: one concept, one name, a round trip.

  Optional on the interface deliberately, so this is **not** the kind of break
  `language` was: a plugin written before this compiles unchanged, and one
  reading it is made to handle the absent case, which is the common one.

  Implemented as a per-call `AsyncLocalStorage` store rather than a field on the
  context, and the difference is a bug avoided: one `PluginContext` is built per
  plugin and handed to every hook, so a field would be the same value for two
  concurrent calls from two different chats.
- **`MockDaemon.callTool(name, args, { conversationId })`** and the same option
  on the level-1 harness. `null` there sends an invocation naming no
  conversation — a real wire shape that no object literal produces.

### Fixed
- **The chat firehose retried a refusal that cannot change, every two seconds,
  for the life of the plugin.** The daemon registers every plugin as a plugin
  client and refuses that identity on any gRPC path outside
  `/astra.PluginHostService/`, so `onConversationEvent`'s stream answered
  `PERMISSION_DENIED` on every reconnect and wrote the same line into the log
  pane a user opens to find out what is wrong. It now says so once, names the
  path that does work (`HostClient.sendChatMessage`, permission
  `send_chat_message`), and stops. `UNIMPLEMENTED` stops it too. Every other
  code is still retried, `UNAUTHENTICATED` included. The predicate reads the
  gRPC code, never the daemon's wording (`00624d4`).

### Changed (conversation ids)
- `sendChatMessage`'s documentation retracts *"do not store one and send it back
  later"* and names the deadlock that replaces it: **never await a send into the
  conversation that is calling you, from inside that call.** That conversation
  is still running the turn waiting for your answer, so the message queues
  behind it and the call times out. Start the send and do not await it.
- Three shapes normalise to `undefined`: no `invocation` message, one whose
  `conversationId` is `""`, and `null` — the descriptor is loaded with
  `keepCase: false` and an absent sub-message arrives as `null`, so a plain `?.`
  chain would leak it through a type that promises `undefined`.
- A sentence about a fired trigger's output said "the conversation the user is
  actually looking at"; it now says "the conversation that made the call".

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
- **The `plural` export knows `kk`** (`bc0e075`). Astra main accepts Kazakh as a
  UI language, so a daemon built from it may give a plugin `ctx.language ===
  "kk"`, and `locales/kk.json` is a locale like any other.
  `plural.category("kk", n)` is `"one"` for exactly 1 and `"other"` for
  everything else, zero included: CLDR's rule, the same shape as German.
  `plural.categories("kk")` is `["one", "other"]`, `plural.isDeclared("kk")` is
  `true`, and `plural.CATEGORIES` has the row. In 0.7.0 `kk` was undeclared, so
  `I18n.tn()` resolved every Kazakh count, 1 included, to `<key>.other`, and
  `I18n.loadErrors` reported a `locales/kk.json` as a file nothing would ever
  select. Give a Kazakh plural key a `.one` and an `.other`.
  `plural.SPEC_SHA256` changes with the table.

### The protocol, re-synced with the daemon

The descriptor this package loads, `src/generated/descriptor.json`, is
generated from the daemon's plugin-facing slice. Nine commits re-synced that
slice after `sdk-v0.7.1`, from `0d3174b` to `d72aa0a`. npm's 0.7.0 was built
at `83c4a9f`, and its proto is byte-identical to the tag's. Between
`sdk-v0.7.1` and this release the protocol gained 49 fields on 26 messages that
already existed, 25 new messages and 11 new rpcs; it retyped 1 rpc and removed
or renumbered nothing. The descriptor is read at run time, so a new field breaks
nothing here. `PROTO_SHA256` is now `14030a06…`, and `SERVICE_METHODS` lists
the 11 new methods. `protocol` stays **1**, and the 35 hooks in
`spec/hooks.yaml` did not move. The Rust CHANGELOG's 0.7.2 entry lists every
change and how it was counted. Three of them reach a plugin:

- `PluginInvocation`, as field 3 of `PluginCallToolRequest` and
  `PluginExecuteActionRequest`. `currentInvocation()`, above, is built on it.
- `FieldDefinitionMsg.advanced = 18` marks a config or action field as a tuning
  knob, which the client folds behind its *Advanced settings* disclosure while
  the user's `general.hide_advanced_settings` is on. **The SDK's `FieldDef`
  type and the `Field` builders do not carry it yet.**
- `SttLoadRequest.model_id = 3` and `language = 4`: the catalogue id of a
  downloadable voice bundle, and the recognition language the daemon resolved.
  **This SDK does not pass them on yet.** `sttLoad(modelPath, useGpu)` keeps
  its signature, as in every release so far.

Everything else is on the daemon's own services (core, chat, voice, commands,
config, and the plugin manager), which a plugin's token cannot call. That
includes CLIENT-97's `review` mark, `InstallPluginRequest.expected_version`
(`8b02ce4`), and the seven voice-model and wake-word `VoiceService` rpcs
(`d72aa0a`). **A wake-word plugin uses none of those.** It declares `wakeword =
true` in `[capabilities]` and answers `status`, `process-audio` and
`reset-audio` through `CallFromUi`, which in this SDK is `ui: { contributions:
[], onCall: { … } }`. No hook was added for it.
[`docs/en/wakeword-plugins.md`](../docs/en/wakeword-plugins.md) has the shapes.

`PluginService.UpdatePlugin` is retyped (Astra CLIENT-97, taken in `40c32ee`).
It took a `PluginIdRequest` and answered a `PluginStatusMsg`. It now takes an
`UpdatePluginRequest` and answers an `UpdatePluginResponse { plugin,
notReviewedVersion }`. This SDK binds no `PluginService` client, so nothing
here changes shape. A client somebody built from this package's descriptor
sees the new messages, and the daemon refuses a plugin's identity on that
service anyway.

## [0.7.0] — 2026-08-25

A plugin can translate its own runtime strings; and `DaemonInfo` finally
declares the language field the wire has always carried.

**This is the minor slot, and the reason is three lines of `.d.ts`, not a
removal.** Nothing was deleted. Three exported interfaces gained a REQUIRED
property, and TypeScript treats that as a break for anybody who writes an
object literal or a class of their own against them:

```
error TS2741: Property 'language' is missing in type
'{ version: string; state: string; grpcPort: number; }'
but required in type 'DaemonInfo'.
```

That is `tsc` refusing a `DaemonInfo` literal that compiled against 0.6.0. Per
[`docs/en/versioning.md`](../docs/en/versioning.md)'s 0.x reading — *minor may
break source compatibility, patch is bug fixes and additions only* — a change
that can stop your build compiling belongs in the minor slot, even though every
runtime behaviour is backward compatible and the fix is one property.

### Changed (breaking)
- **`DaemonInfo.language: string` is required.** The daemon has sent
  `PluginDaemonInfoResponse.language` (field 4) since the field existed; this
  interface did not declare it, so a TypeScript plugin asking the daemon what
  language it was in got a value the type system said was not there. The Rust
  and Python SDKs return the proto message and never had the gap. **If you
  implement `Host` or build a `DaemonInfo` yourself**, add `language`;
  `"en"` is the right value for a test double. The SDK's own `RecordingHost`
  already does.
- **`PluginContext.i18n: I18n` is required**, and so is `ContextSource.i18n`.
  Both are exported types. If you hand-roll a `PluginContext` in a test, take
  `I18n.empty()` — or use the level-1 harness, which builds one for you.

### Added
- **`key()`** — marks a string the DAEMON renders (an action label, a
  config-field title, a `[ui]` label) as a `$key` reference into your
  `locales/`. `this.i18n` is the other plane and resolves in your process; the
  two are not interchangeable and [the reference
  page](../docs/en/3-reference/localisation.md) is the table of which surface
  resolves from which daemon.
- **`Plugin#i18n`** — this plugin's `locales/`, read on first use and kept on
  the plugin's current language. Assigning `this.language` now moves it too, so
  a handler never has to call `setLanguage` itself and a plugin that never
  implemented `onLanguageChanged` still follows the user.
- **`I18n.discover()`** — find `locales/` from `ASTRA_PLUGIN_DIR`
  (`PLUGIN_DIR_ENV`) or the executable's directory, rather than from whatever
  the process's cwd happens to be. **`I18n.empty()`** for the case where there
  is nothing to find, and `new I18n(null)` for the same.
- **`I18n#loadErrors` and `I18n#sourceDir`** — construction still never throws,
  but a locale file that would not parse is now nameable instead of silently
  absent.
- **`I18n#has()`**, **`I18n#ta()`** (named `{name}` placeholders), **`I18n#tn()`**
  (CLDR plurals; `{n}` is not substituted for you), **`I18n#countPrefixed()`**
  (distinct keys under a prefix, across the union of every loaded locale).
- **`plural`** namespace — the generated CLDR cardinal categories for the ten
  codes Astra accepts: `categories`, `isDeclared`, `category`, `CATEGORIES`,
  `SPEC_SHA256`.
- **`PLUGIN_DIR_ENV`** — the `ASTRA_PLUGIN_DIR` name as a constant.
- `ChatChunk.conversationId?` — informational, safe to show or log, and **not**
  a value to cache and send back later. Absent on a daemon older than the one
  that added it.
- `AiProviderCredentialsMsg.api_key` joins `RESERVED_FIELD_NAMES`.

### Fixed
- **`I18n#tf` replaced only the FIRST `{0}`, so the second was left on screen
  as the literal text `{0}`.** Russian and Ukrainian repeat a noun in two cases
  routinely, which is how it was found. Every occurrence is replaced now, as in
  the Rust and Python SDKs.

### Changed
- `HostClient#sendChatMessage`'s `conversationId` is documented rather than
  changed: empty means this plugin's own durable thread, an id is only ever one
  you were handed in the same exchange, and a stored id eventually names a
  conversation that is gone.
- The startup-order comment in `plugin.ts` said "the order all three SDKs use".
  It is the Rust and TypeScript order; the Python SDK runs language before
  config and always has. Neither is a protocol requirement.

### Deprecated

Unchanged, and named here because this release reaches the number in the table:
`UiPanel` (deprecated 0.5.0, replacement `UiContribution`) becomes **removable**
from 0.7.0 per [`docs/en/versioning.md`](../docs/en/versioning.md). It is NOT
removed in this release — removals go under a `BREAKING` heading and there is
none. Migrate at your convenience; the alias is a one-line rename.

### Compatibility

`PROTOCOL_VERSION` is unchanged at `1`. A plugin that ships no `locales/`
directory is unaffected: `I18n.discover()` finds nothing, `hasLocales` is
`false`, and `t()` returns the key exactly as before.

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

### Changed (breaking)
- **`CommandTriggeredEvent.triggerText` is gone**, because the daemon no longer
  sends `trigger_text`. It was the phrase the user typed or spoke — or, for a
  plugin's own fire, the whole payload it sent — delivered to every plugin that
  declared `command_triggered`. Asking to hear that commands run is not asking
  to hear what the user said, so the daemon narrows this event now and the
  field has no place on the wire to ride in. Keeping the property would have
  produced `""` on every event forever, which is the same "looks like an
  answer" failure `variables` had before it.
- **`CommandTriggeredEvent.commandName` is now `""` unless YOUR fire started
  the command.** A command's name is the user's own writing. The key is always
  present, so the shape you decode does not depend on who is reading.
- **`CommandCompletedEvent.commandName` is now `""` for everybody.** That event
  carries nothing that says whose fire it was, so there is no reader the daemon
  can safely give the name to. Correlate on `commandId`.

### Added
- `CommandTriggeredEvent.triggerType` — WHICH doorbell rang, as a machine
  identifier: `text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, or
  `plugin__<id>__<event>` for a plugin's own trigger.
- `CommandTriggeredEvent.runId` — the run the fire started, so it can be joined
  to the later `command_completed`.
- `CommandTriggeredEvent.firedBy` — non-null only when the fire was yours, so
  it never enumerates the plugins installed on the machine.
- `fireTriggerCausedBy` on the host client, and the cause carried through the
  call context.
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

## [0.5.0] — 2026-08-11

Breaking. **Every 0.4.0 plugin is broken against the current daemon** — the
0.4.0 clients pass no `grpc.Metadata`, so every host RPC but `Register` comes
back `unauthenticated`, and `DaemonClient` loaded an inline proto string that
predates the chat event-sourcing migration, so its methods were `undefined`
at runtime.

### Changed (breaking)
- `HostClient`'s constructor is private. The only way to obtain one is
  `HostClient.register(...)`, which performs the bootstrap `Register` call
  itself and returns a client already holding the `x-session-token` metadata.
  A rejected registration — or one that yields no token — throws
  `RegistrationError`.
- Both clients load the SDK's own `plugin.proto` through a generated
  descriptor instead of the two hand-maintained inline proto strings.
  `assertClientContract` checks every method the client will call against
  that descriptor at connect time and throws `ProtoContractError` rather than
  failing with `TypeError` on the first call.
- `DaemonClient` creation and the chat firehose are gated on `isClient()`,
  not on the session token being non-empty.
- **Typed daemon events are decoded from the daemon's key names.** The payload
  handed to `onCommandTriggered` / `onCommandCompleted` / `onStateChanged` was
  the parsed `payload_json` `as`-cast to a camelCase shape, so
  `event.commandId` was `undefined` on every event forever while the compiler
  agreed it was a `string`. The daemon serializes `AstraEvent` with
  `#[serde(tag = "type", rename_all = "snake_case")]`, and `rename_all` on an
  enum renames the *variants*, not their fields: the wire keys are
  `command_id`, `command_name`, `trigger_text`. `dispatchEvent` now reads those
  and builds `StateChangedEvent` / `CommandTriggeredEvent` /
  `CommandCompletedEvent` (all three exported from the package root).
- `CommandTriggeredEvent.variables` is gone, replaced by `triggerText`. No
  daemon has ever sent a variables map on this event in any language.
- The registration line is logged *after* the console bridge is installed, so
  it reaches the daemon as a `PluginLog`. Every plugin now makes at least one
  authenticated host call on start, which is what lets `astra-plugin test`
  assert that a plugin talked to the daemon at all.

### Added
- **A trigger fired while handling a daemon call names the call that caused
  it.** The capability server enters an `AsyncLocalStorage` store around every
  handler, and `HostClient.fireTrigger` reads it and attaches the invocation
  lease as gRPC metadata (`spec/wire.yaml`'s `x-astra-cause`). The daemon
  redeems the lease to decide which conversation the trigger's output belongs
  in — today it lands in a freshly auto-created chat the user never sees, and
  with two chats driving one plugin at once nothing on the wire even
  distinguishes them.

  **The read is in the transport, deliberately.** All three ways to fire —
  `HostClient.fireTrigger`, `PluginContext.fireTrigger` and the
  `Plugin.fireTrigger` wrapper — converge there, and the wrapper routes to the
  process-global host. A read one layer up would leave unstamped the very path
  the docs teach.

  **Nothing to do, and nothing to change.** The store follows `await`,
  `setTimeout` and promise chains, so a handler that defers still fires with its
  cause. A `child_process`, a `worker_threads` worker, or a timer started
  outside a handler gets none, and its fires are root events — the honest
  answer, and where every plugin lands today.

  **Inert until a daemon issues leases.** No daemon in the field does.
- `MockDaemon.firedTriggers()` reports `causedBy`, read off the metadata as it
  arrived on the socket. A plugin's own tests can now assert *where* a
  trigger's output was going to land, not only that it fired. `HostCall` grows
  the same field, and `WirePlugin.callTool` takes `{ causedBy }` so a test can
  issue a call the way the daemon will.
- `wire` module (`export * as wire`): the gRPC metadata keys, generated from
  `spec/wire.yaml`. `x-session-token` and `x-plugin-token` used to be spelled by
  hand in fifteen places across the three SDKs and the CLI. A metadata key is a
  map entry, so a misspelling is not an error — it is an absence, and absence is
  legal for all three. The typo silently removes authentication, or attribution,
  and says nothing.
- `limits`: `LEASE_TTL_SECS`, `LEASE_FIRE_GRACE_SECS`, `LEASE_MAX_FIRES`.
- **`errors.ts` — the error taxonomy (production plan §5.2).** Eight classes
  with the same eight codes the Rust and Python SDKs use: `BadArguments`,
  `NotFound`, `NotConfigured`, `Unauthorized`, `RateLimited`, `Unavailable`,
  `Timeout`, `InternalError`, all extending `PluginError`. `code` is a string
  literal on each class, so `AnyPluginError` is a discriminated union and
  `switch (err.code) { case "NOT_CONFIGURED": … }` narrows to the subclass and
  reaches `err.configField` with no cast — `instanceof` narrows too.
  Throw one from `callTool`, `executeAction` or `handleUiCall` and the SDK sets
  **both** halves of the response: the legacy `error` string — now
  `CODE: message (hint)`, the same shape the Rust and Python SDKs produce — and
  the structured `errorDetail` with `configField`, `retryAfterMs` and `docUrl`.
  A failure stays **in-band** (`success: false`) rather than becoming a gRPC
  status, because the AI loop has to read it; `grpcStatus()` is the fixed
  transport mapping, used only by the streaming hooks. Anything else a handler
  throws is adopted as `INTERNAL`, except `SyntaxError`/`TypeError` — what
  `JSON.parse` throws on the model's arguments — which are `BAD_ARGUMENTS`.
- **The six missing capability hooks (§5.4)**, each defaulting to
  `HookUnimplemented`, which the SDK answers as `UNIMPLEMENTED` — the
  protocol's word for *hook absent*, so declaring them changes nothing for a
  plugin that does not override them:
  - `aiComplete(request)` — an **async generator** (`AsyncIterable<AiChunk |
    string>`). The whole of the `ai_provider` capability, which no TypeScript
    plugin could implement before. The SDK appends the terminating `done` chunk
    and turns a thrown `PluginError` into the stream's in-band error chunk.
  - `ttsSynthesizeStream(text, voiceId, speed, pitch)` — an async generator of
    `AudioChunk`s or bare `Buffer`s; the SDK flags the real last chunk
    `isLast`. (The daemon has no call site for `TtsSynthesizeStream` yet.)
  - `sttLoad(modelPath, useGpu)`, `sttUnload()`, `sttLoadState()` — the model
    lifecycle that makes idle-unload actually free VRAM.
  - `ttsActivate(cek, voiceId)` — one-time machine-bound sealing of a licensed
    voice's content key.
  These four used to be registered as hard-coded `UNIMPLEMENTED` stubs, which
  made "this plugin does not do TTS" and "this SDK cannot do TTS"
  indistinguishable on the wire.
- `Plugin.sttTranscribeStream(audio, options)` — streaming STT as an
  `AsyncIterable`, so a recognizer can emit partials as the audio arrives.
  Implementing it takes precedence over `sttTranscribe`. The inbound gRPC stream
  is paused past `limits.STT_AUDIO_CHANNEL_CAPACITY` buffered chunks, so the
  sender feels back-pressure instead of audio being dropped.
- **`HostClient.sendChatMessage` and `HostClient.setThemeContribution`.**
  `client` was a capability no SDK could implement: the session token is scoped
  to `PluginHostService`, so the `DaemonClient`/`ChatService` route is
  `permission_denied` by construction and `SendChatMessage` is the only working
  path. It returns an `AsyncIterable<ChatChunk>` — a `for await`, not a raw
  `ClientReadableStream` — and a stream that ends in error throws out of the
  loop. Both are gated on the matching `[permissions]` key (§5.6);
  `set_theme_contribution` is refused below Tier 1 by Phase 4's consent gate.
- `Plugin.setVariable(name, value, scope)` — the convenience wrapper that
  `fireTrigger`/`pushToUi` already had.
- `sttTranscribe` gained a third argument, `options?: SttOptions` — the
  per-utterance language hint and wake-word bias from the first audio chunk.
  Optional, so an existing two-argument override still satisfies the type.
- New exported types: `AudioChunk`, `SttOptions`, `SttLoadState`,
  `SttLoadStatus`, `SttLoadRequest`, `AiToolCall`, `AiMessage`,
  `AiCompleteRequest` (with `reasoningEffort` and `showReasoning`), `AiChunk`,
  `ThemeContribution`, `ChatChunk`, plus `HookUnimplemented`.
- Capability discovery infers `ai_provider` from an `aiComplete` override rather
  than from `aiGetModels`, which is deprecated and returns `[]` by default — a
  provider that implemented the hook that matters used to register without the
  capability that names it.
- `capability-auth.ts` — `guardHandlers` wraps every
  `PluginCapabilityService` handler with a check that the caller presented the
  spawn-time `--auth-token` back in the `x-plugin-token` header, so a local
  process that is not the daemon can no longer reach the plugin's tools,
  config or shutdown. Staged via `ASTRA_PLUGIN_CAPABILITY_AUTH`
  (`off` | `warn` | `require`). **The daemon now ships its half**: it presents
  the token on every call into a plugin and sets that variable to `require` on
  every spawn, so a plugin enforces with nothing to configure. The default stays
  `warn`, which is what a daemon too old to send the header leaves a plugin in —
  the variable's absence is the only signal such a daemon gives.
- `RegistrationError`, `ProtoContractError`, and the `RegisterResponse` /
  `DaemonInfo` / `UiContribution` / `UiCallResult` types are exported.
- `PROTO_SHA256` / `PROTO_SOURCE` / `SERVICE_METHODS` from the generated
  descriptor, so a plugin can assert which proto it was built against.
- `npm run generate` / `typecheck` / `test` scripts; `prebuild` and `pretest`
  regenerate the descriptor so it can never go stale in a published tarball.
- **`plugin({...})` — the object form, and the `s` schema builder (§5.8).**
  A tool declares its parameters once as `s.object({...})`; the SDK emits the
  JSON Schema the model reads, validates the arguments the model sends, and
  hands the handler a parameter whose TypeScript type came from that same
  declaration. `Infer<typeof schema>` names it elsewhere. `.optional()` means
  both "not in `required`" and `key?: T`, and the two cannot drift:
  `types-test/schema-agreement.ts` compiles only if the inferred type accepts
  every fixture the emitted schema validates and rejects every one it does not,
  which `tools/schema.test.mjs` then checks from the runtime side. Objects emit
  `additionalProperties: false`. `tool()` / `action()` are the per-entry
  wrappers that make the inference work (a generic is inferred per call, and a
  bare object literal inside `tools: { … }` is one context for all of them).
  The class form is unchanged and unaffected.
- **`PluginContext` (§5.1, in TypeScript).** `ctx()` on `Plugin`, and the second
  argument of every handler in the object form: `config`, `language`,
  `activeTriggers`, `host`, plus `log`/`info`/`warn`/`error`, `fireTrigger`,
  `setVariable`, `pushToUi`, `setThemeContribution`, `sendChatMessage` and
  `configValue(key, fallback)`. It reads through to the live plugin, so a task
  that captured it at `onStart` sees the config as it is now. Reaching for the
  daemon before there is one **rejects** with `NoHostError` instead of doing
  nothing quietly, which is what `Plugin`'s own convenience wrappers do.
- **`onStart(ctx)`**, and the lifecycle order all three SDKs now share:
  bind → register → ctx → `onConfigChanged` → `onLanguageChanged` → `onStart` →
  serve. Config now arrives before language, not after.
- **`astra-plugin-sdk/testing` — the two test levels (§5.6).**
  `Harness` is level 1: in process, no socket, driving the SDK's real handler
  map through fake call objects that honour `pause()`/`resume()`, so the wire
  projections, the error mapping and the bounded STT queue are all exercised.
  `RecordingHost` implements the whole `Host` interface in memory, records
  every call (`firedTriggers()`, `logs()`, `variables()`, `uiPushes()`,
  `chatMessages()`) and injects failures (`fail`, `failAlways`).
  `MockDaemon` is level 2: a real gRPC server serving `PluginHostService`, a
  real spawn token, a real session-token check on every call but `Register`,
  and a `PluginCapabilityService` client dialling the port the plugin bound —
  the only place handler registration, descriptor mismatch, the interceptor and
  `keepCase` casing can be checked at all. Fixtures: `utteranceChunks()` (a
  golden 16 kHz utterance with an 8 s wake-seed burst, longer than the 500-slot
  channel), `firehoseEvents()`, and `configFuzz()` behind `h.fuzzConfig()`.
- **`Host` is an interface** (`src/host.ts`), and `Plugin.host` is typed as it.
  `HostClient implements Host`, so a host RPC added to one and not the other is
  a compile error rather than a hook no test can reach.
- **`console` → `PluginLog`, and crash containment (§5.10).**
  `installConsoleBridge` routes `console.log/info/debug/warn/error` into the
  daemon's log pane while still printing locally; the queue is bounded at 512
  lines, drops the oldest and says how many with the next line that gets
  through, and a re-entrancy guard stops a transport that logs from feeding
  itself. `installFatalHandlers` turns an `uncaughtException` or
  `unhandledRejection` into an `error`-level `PluginLog` and an exit with
  `EXIT_UNCAUGHT` (70, `EX_SOFTWARE`) — a code the daemon can tell apart from an
  orderly stop.
- **The reserved-name startup assertion (§5.8).** `assertNoReservedNames()`
  runs in `run()` before the server binds and answers three questions the
  descriptor cannot answer itself: is every generated service and method really
  reachable on the loaded stub (TypeScript's own failure mode is `undefined`,
  which is how three handlers were dropped for a release); has a field the
  proto `reserved` come back as live; has a name Phase 1 retired come back.
  `RESERVED_FIELD_NAMES` is generated from the proto; `RETIRED_NAMES` is the
  Phase 1 deletions. `descriptorProblems()` returns the list for a test.

### Deprecated

Removed in **0.7.0** — two minors and one quarter, the minimum window
`docs/en/versioning.md` promises. Both are marked `/** @deprecated … */`, so the
note reaches you in the editor rather than in a release note nobody re-reads.

- **`UiPanel`** — an alias for `UiContribution`, and the only deprecation in
  this package that carried **no version at all**, which is precisely what the
  policy exists to stop. It is dated 0.5.0 here, the first release that says so
  in writing, and removable from 0.7.0. Replacement: `UiContribution`.
- **`aiGetModels()`** — the daemon never asks: `all_ai_providers` hardcodes
  `supports_model_discovery=false`, so the picker never calls it. No
  replacement; the chosen model arrives on the `aiComplete` request. Recorded as
  `deprecated_in: "0.6"` / `removed_in: "0.8"` on the `AiGetModels` row of
  `spec/hooks.yaml`, whose versions track the Rust crate.

### Packaging
- **Dual CommonJS + ESM.** `"type": "commonjs"`, an `exports` map with `.` and
  `./testing`, `engines: { node: ">=20" }`, `moduleResolution: "node16"`.
  CommonJS stays at `dist/` (what `main`, `types` and every existing `require`
  already point at); ES modules are emitted to `dist/esm/` with a
  `{"type":"module"}` marker written by `tools/finish-build.mjs`. Every relative
  import in `src/` now carries its `.js` extension, which is what lets one
  source tree emit both formats.
- The generated descriptor is imported as a TypeScript module
  (`src/generated/descriptor.ts`) rather than as a JSON import: Node's ESM
  loader refuses a JSON specifier without an import attribute, so the ESM build
  would have thrown on first use. `descriptor.json` is still generated, still
  shipped, and asserted byte-equal to the module by the test suite.
- The four places that said `@astra/plugin-sdk` — a scope that was never
  registered — now say `astra-plugin-sdk`. The name still appears in prose that
  names it as the bug it was.

### Version
- Still **0.5.0**, not 0.6.0. npm is at 0.4.0, so 0.5.0 has never shipped and
  these changes land inside it rather than spending a minor nobody can install.
  Bumping would also strand the CLI's TypeScript scaffold, which pins
  `"astra-plugin-sdk": "^0.5.0"`.

## [0.4.0] — 2026-05-24

### Added
- `Plugin.ttsConfigFields()` and `Plugin.sttConfigFields()` hooks
  (default `[]`). A plugin's TTS/STT provider can declare extra
  Voice-settings fields the daemon renders generically via its
  `DynamicField` component. Use the exported `fields` builder
  (`fields.text(...).withDefault(...)`) for ergonomics. Backed by
  new RPCs `TtsGetConfigFields` / `SttGetConfigFields` on
  `PluginCapabilityService`.

### Daemon compatibility
- Requires the data-driven Voice settings work in `astra-rs:refactor/
  voice-architecture` (Wave 4.2g-5).

## [0.3.0] — unreleased

### Added
- `Plugin.sttTranscribe(audio, sampleRate)` — non-streaming STT
  hook. The SDK accumulates every `PluginAudioChunk` the daemon
  streams over `SttProcess`, then calls this once with the
  concatenated PCM payload. Returns one `SttEvent`.
- `SttProcess` handler — previously the RPC returned
  `UNIMPLEMENTED` for any plugin.

## [0.2.0] — 2025

Earlier development; see git history.

[0.5.0]: https://github.com/mihailinl/AstraPlugins/compare/ts-v0.4.0...HEAD
[0.4.0]: https://github.com/mihailinl/AstraPlugins/compare/ts-v0.3.0...ts-v0.4.0
[0.3.0]: https://github.com/mihailinl/AstraPlugins/compare/ts-v0.2.0...ts-v0.3.0
[0.2.0]: https://github.com/mihailinl/AstraPlugins/releases/tag/ts-v0.2.0
