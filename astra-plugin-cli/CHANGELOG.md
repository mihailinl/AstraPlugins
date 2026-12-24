<!--
SPDX-License-Identifier: GPL-3.0-or-later
Copyright (C) 2026 Minice — https://minice.ai
-->

# Changelog — `astra-plugin-cli`

All notable changes to this crate. Format roughly follows
[Keep a Changelog](https://keepachangelog.com/), versions follow
[SemVer](https://semver.org/).

**This crate ships as binaries, from its own tag.** `cli-v<VERSION>` runs
[`.github/workflows/release-cli.yml`](../.github/workflows/release-cli.yml),
which builds linux-x64 (musl + gnu), windows-x64 and macos-arm64 archives,
attests them and publishes a GitHub Release — separately from the three SDKs, which ship together
from one `sdk-v<VERSION>` tag. Through `cli-v0.4.0` it was **not** on crates.io:
the vendored `astra-plugin-manifest` crate was unpublished, and `cargo publish`
refuses a path dependency's source. `cli-v0.5.0` published `astra-plugin-manifest`
0.1.0 first and the CLI after it, so `cargo install astra-plugin-cli --locked`,
the archives and `cargo install --git` are now three supported paths
([`docs/en/install-cli.md`](../docs/en/install-cli.md)). Either way **the version
below is the only thing that tells one build from another**, which is why a
one-line fix gets a version bump here.

This paragraph used to say the opposite — "no release train, no prebuilt
binaries, no git tag cuts a CLI release". `release-cli.yml` landed in `e3bd6c7`
and `cli-v0.2.1` was pushed 47 minutes later, on 2026-08-15; the paragraph was
not part of either commit and stayed false for eight days, in the file an author
reads to find out how to get the tool.

## [0.6.3] — unreleased

### Fixed

- **Where git cannot say what is ignored** (not installed, failing, no repository), files named like
  a key stay out of the packed folders of a Python plugin: `*.pem`, `*.key`, `*.pfx`, `*.p12`, `id_*`,
  `credentials*`, and names with `password`, `secret` or `token`. Code is never judged by its name,
  and neither is the program `[entry]` starts.
- `build` asks git about the plugin's own repository inside a git hook too, and a repository inside
  an ignored folder stays out.
- A Python module that is left out gets a warning, because a plugin that imports it does not start.
- **Private files stay out of `src/` too**, and out of a project without requirements.txt or
  pyproject.toml, which is packed as it stands: hidden files, and what git ignores when its name is
  that of a key or password. Hidden files stay out of `ui/` and `locales/` too. Until now `build` on the author's own machine packed `src/.env`.
- `check` refuses a Python plugin whose `[entry]` starts a script that isn't there, as `build` does
  since 0.6.1. A JavaScript file is left to `build`, which may be what writes it.
- `[entry] args` are read as Python and Node read them: options and their values are not the script
  (`--import=./hook.mjs`, `-X dev`, `main.py -m models`), and `python3.12`, `bun` and `deno` count.
- A folder of code that the plugin imports is packed without an `__init__.py` as well, and what the
  code of a packed folder names or imports counts too.
- A warning for a file beside plugin.toml that the code names and the bundle does not hold.

## [0.6.2] — 2026-12-24

### Fixed

- **Hidden files and what git ignores stay out of the folders 0.6.1 began to pack** for a Python
  plugin that starts beside plugin.toml, and git-ignored modules beside the script too. A build on
  the author's own machine could take in a `data/.env`. `build` names what it leaves out.
- `build` looks for the start file in `[entry] cwd`, finds `-m pkg` as `pkg/__main__.py` and
  `main.pyw`, and does not refuse `-m uvicorn`, which starts an installed package.

## [0.6.1] — 2026-12-24

### Fixed

- **`astra-plugin build` packs a Python plugin that is not started from `src/`.** With
  `args = ["main.py"]` in `[entry]` the bundle contained no code: only `src/` was packed, and
  neither `check` nor the registry said so. Packed now: the script, the modules and packages
  beside it, and every folder this code names in quotes (`"data"`, `"prompts/one.txt"`). `build`
  prints each. Other files and folders beside plugin.toml stay out, `.env` and `tests` too.
  Nothing changes for a plugin started from `src/`.
- **`[platform] os` counts for TypeScript and Python plugins.** `os = ["windows"]` was emptied in
  the `noarch` bundle, so a plugin its author calls Windows-only was offered on Linux and macOS.
  When `os` names some of the three systems, `build --all-targets` and the workflow `init-ci`
  writes make one bundle for each; `build` alone does so when it names one, and otherwise packs
  `noarch` and says what that means. The reusable `plugin-release.yml` still packs `noarch`.
- **`build` refuses a bundle that would not contain the file `[entry]` starts**, for Python and
  for Node.

## [0.6.0] — 2026-12-22

### Compatibility changes — read before upgrading a script

- **`astra-plugin publish` now does the release itself.** It runs the local checks, asks, tags
  `HEAD` with the version's tag (`v1.2.3`; for a plugin in a subdirectory `<plugin id>-v1.2.3`,
  or the tag prefix your release workflow names), pushes that one tag to `origin`, waits for the GitHub Release and its bundles (30 minutes, `--timeout <minutes>`),
  and then submits. It never commits, never pushes a branch and never moves a published tag.
  Without a terminal it changes nothing unless you pass `--yes`: it prints the commands and exits
  non-zero. The tree must be clean and `HEAD` on a branch of `origin`.
- **Submitting an already released version needs `HEAD` at its tag.** If `origin` has the tag at
  another commit, `publish` refuses: `git fetch origin tag <tag> && git checkout <tag>`, or bump
  the version.
- **A version that is not released yet does not publish with warnings.** The checks are
  `check --strict`. Once the tag is on `origin` only errors stop the submission.
- **`publish` submits from the plugin's git repository, and `--repo` must name its `origin`.**
  0.5 accepted `--repo owner/name` from any directory and beside any `origin`; `--dry-run` and
  `--print-url` still do.
- **`init-ci` writes a workflow you own**, not a call to ours: see "Changed" below. A workflow
  that an older `init-ci` wrote keeps working.
- **`--tag` must equal the version's own tag** whenever the tag is not on `origin` yet. `publish`
  makes no other tag.
- **`publish --notify` is gone**, as 0.5.0 announced: the registry finds a new tag by itself. A
  script that passes it now gets an unknown-argument error. `--print-url` still only prints
  the submission URL: it makes no tag, pushes nothing and does not wait.

### Added

- **`publish --yes`, `--no-wait` and `--timeout <minutes>`.** `--no-wait` pushes the tag (or finds
  it there) and goes on to the submission without waiting for the release or its workflow; it
  also gets past a workflow that is parked, for example on an approval, once the release is out.
- **A failed workflow leg is named.** When the release is public and a workflow run for the tag
  failed, `publish` goes on, warns that a platform may be missing, and `--json` carries the run in
  `failed_workflow_url` (`null` otherwise). `--json` also carries `commit`, `pushed_tag` and
  `release_url`, and prints one document.
- **One-line install** (`install.sh`, `install.ps1` at the repository root): the newest released
  CLI for Linux x64, macOS arm64 or Windows x64, checked against `SHA256SUMS.txt`, into the
  home directory, no `sudo`.
- **A macOS arm64 release archive**, `astra-plugin-<version>-macos-arm64.tar.gz`.
- **`doctor` reads a plugin in a subdirectory of a repository**, and accepts a release workflow
  you own.

- **AI providers: the two new model hints and the `max_tokens` opt-in.** `astra-plugin test`
  fails on a `reasoning_efforts` word Astra would ignore, read as Astra reads it (any case, a
  provider's spelling such as `xhigh` as the nearest level; `auto` is not a level), says on the
  `Registered:` line when a plugin opted in to `max_tokens` 0, and sends such a plugin
  `max_tokens: 0` in its `AiComplete` probe, as Astra does when the person set no limit (16 to any
  other). The `ai-provider` scaffold opts in, in all three languages: its `ai_complete` says to
  leave the field out upstream when it is 0, and its `demo-vision` model states
  `max_output_tokens` and three reasoning levels. Those scaffolds need the SDKs of the next train
  (Rust 0.7.7, Python 0.6.6, TypeScript 0.7.5).
- **Native widgets.** `astra-plugin new --template native-widget` (Rust, Python, TypeScript):
  a focus timer on the bar with a flyout, started and stopped by a click. `astra-plugin test`
  probes `NativeWidgetSubscribe` (the first set at once, every tree readable) and
  `NativeWidgetAction`. `astra-plugin dev` names each declared widget as Settings lists it and
  says where to turn it on: Astra draws a plugin's widget only once it is on the bar.
- **Agent keys (contract 6.46.0, ID-78).** An author creates a key (`mak_…`)
  on the Minice site and hands it to an agent; with it the CLI does the two
  things a key may do. `init-ci --agent-key` mints a binding token for the
  `origin` repository and writes its line exactly as `init-ci --binding` does.
  `publish --agent-key` makes the same checks as before, then submits `repo@tag` itself instead of opening the
  panel's page, and prints the submission's id and state (`--json` carries the
  service's answer). `--dry-run` still wins and touches no network.
  Only the flag does this: `ASTRA_AGENT_KEY` set alone leaves `publish`
  opening the panel's page, so a key exported for an agent never turns an
  author's own `publish` into a submission. `--agent-key` takes no value: the
  key comes from `ASTRA_AGENT_KEY`, else one line of stdin; a key-shaped
  argument anywhere on the command line is refused before parsing and never
  printed back. The key is shape-checked before any call, and is held in memory for
  the run only — no file, no cache, no log. The HTTP stack's DEBUG/TRACE
  events are dropped whatever `RUST_LOG` says, because `ureq_proto` traces raw
  request bytes. `ASTRA_ID_URL` and `ASTRA_PLUGINS_URL` override the two
  services (`https://`, or `http://` to 127.0.0.1, localhost or [::1], parsed
  and refused with any userinfo; loopback http bypasses any proxy). A refusal from either
  service is exit 1, with its code; `not_owner` says the key's scope does not
  cover the repository or a key cannot do this. New dependency: `ureq` 3 with
  rustls and webpki roots (no OpenSSL, so the musl and Windows builds are
  unchanged). C26 is narrowed rather than dropped: the HTTP client, the
  service addresses and the one credential variable are allowed in
  `src/agent_key.rs`, and the HTTP client also in `src/github.rs`, which watches a release.

### Changed

- **`init-ci` writes a workflow you own, by default** (owner decision of 2026-12-20, contract
  7.0.0: no build workflow is pinned). `.github/workflows/release.yml` is now a short,
  self-contained workflow, not nine lines that call
  `mihailinl/AstraPlugins/.github/workflows/plugin-release.yml@<sha>`: on a version tag it checks
  the tag against `plugin.toml`, installs **one exact, released `astra-plugin`** from crates.io
  (`cargo install astra-plugin-cli --version =<the CLI that wrote it> --locked`, cached), builds
  one `--reproducible` bundle per `[platform].os` for a Rust plugin (all three when it names none)
  or one `noarch` bundle, and publishes a draft-then-public GitHub release holding the bundles,
  `SHA256SUMS.txt` and the attestation bundle, under the names the registry reads
  (`<id>-<version>-<target>.astraplugin`). `actions/attest-build-provenance` is on by default and
  can never fail the release. `astra-plugin check` runs in it as advice: its warnings print, its
  registry findings never stop the build, and a real manifest error still stops `build`.
  The file is the author's: a re-run never rewrites it (`Kept:` says so), and `init-ci` never
  overwrites a workflow it did not write. Any other CI, or a release by hand, works as well.
- **`--reusable`** writes what `init-ci` wrote before, byte for byte. So do `--ref` and
  `--offline`, which mean nothing else, and a plain re-run over a file that already calls the
  shared workflow keeps it that way: that re-run is how its pin moves. Template 1 of the caller
  (`CALLER_TEMPLATE_VERSION`) is unchanged. The new file carries its own first line,
  `# astra-plugin init-ci author-owned workflow 1`, which `init-ci` and `check` read.
- **`check` no longer fails a repository for lacking the shared workflow.** "No workflow in
  `.github/workflows` calls `plugin-release.yml`" was a warning, so `check --strict` — and
  `astra-plugin dev`, which runs it on every start — failed any plugin whose workflows were its
  own. It is a note now. A caller of the shared workflow keeps every lint and stays strict-fatal;
  an author-owned file's two findings (a `tags:` glob its `TAG_PREFIX` can never match, a
  `PLUGIN_DIR` that is not this plugin) are notes. `check`'s exit codes are otherwise unchanged.
- New dev-dependency, tests only: `yaml-rust2`, which parses the generated file.

### Fixed

- **The scaffold's UI page label is a `$key` too** (`ui.main.label`, seeded in
  `locales/en.json`), in all three languages: `key("ui.main.label")` in Rust,
  `"$ui.main.label"` in Python's `@ui_page` and TypeScript's `UiContrib.page`.
  It was left literal on the grounds that the Python scaffold declares no
  contribution for a `ui.*` key to hang off — but `@ui_page` is a class
  decorator and IS that contribution, and Astra's `resolve_ui_contribution`
  resolves its label like an action's or a trigger's. A scaffold that only
  contributes the page now carries the label floor as well; for `--template ui`
  the UI Kit's higher floor still wins, and its line now says to keep it. The
  desktop-widget scaffold is unchanged: its labels stay literal until its
  runtime ships with a floor to name.

## [0.5.2] — 2026-11-14

### Added

- **A new `[permissions]` id, `propose_commands`**, from the vendored
  `astra-plugin-manifest` re-synced with Astra `c42d091b2` (branch
  `feat/plugin-api-gaps`): `PluginHostService.ProposeCommand` — the plugin
  OFFERS the person one portable command to keep, which they keep only from
  Astra's Workshop sheet. **High-risk** (its own consent checkbox: a kept command
  runs later, on its triggers, never at the person's own full trust: Astra asks before each dangerous action it takes (a shell command, say)) and not refused to a local import —
  the sheet is the decision, each time. **In no Astra release yet:** the daemon side
  is behind the `plugin-requests` build feature. `astra-plugin check` accepts the
  id instead of warning that this Astra grants nothing for it, and the scaffold
  offers it as a commented optional line. The plugin protocol follows Astra
  `c42d091b2`: `ProposeCommand`, `PluginProposeCommandRequest`,
  `PluginProposeCommandOutcome` and `PluginProposeCommandResponse`. The embedded
  conformance list is unchanged: it lists the hooks a plugin serves, and this is
  one a plugin calls.

- **A new `[permissions]` id, `request_settings_change`**, from the vendored
  `astra-plugin-manifest` re-synced with Astra `8c36a7033` (branch
  `feat/plugin-api-gaps`): `PluginHostService.RequestSettingsChange` — the
  plugin ASKS the person to change some of Astra's settings (only those the
  assistant itself may change) on a card they answer. Not high-risk and not
  refused to a local import: each request is its own consent. **In no Astra
  release yet:** the daemon side is behind the `plugin-requests` build feature.
  `astra-plugin check` accepts the id instead of warning that this Astra grants
  nothing for it, and the scaffold offers it as a commented optional line. The
  plugin protocol follows Astra `8c36a7033`: `RequestSettingsChange`,
  `PluginSettingChange`, `PluginSettingsChangeRequest`,
  `PluginSettingsChangeOutcome` and `PluginSettingsChangeResponse`. The
  embedded conformance list is unchanged: it lists the hooks a plugin serves,
  and this is one a plugin calls.

- **A new `[capabilities]` key, `image_provider`**, from the vendored
  `astra-plugin-manifest` re-synced with Astra `21790d761` (branch
  `feat/plugin-api-gaps`): the plugin draws pictures for the assistant's
  `generate_image` tool. **In no Astra release yet:** the daemon side is behind
  the `plugin-provider-slots` build feature. `--capabilities image_provider`
  scaffolds `ImageGenerate` (answering `not_configured` in band until you
  implement it) and the optional `ImageGetModels` (one model) in all three
  languages; the scaffold needs the SDKs that bind them (Rust 0.7.5, Python
  0.6.5, TypeScript 0.7.4). `astra-plugin test` probes both for a plugin that
  declares the key: `ImageGenerate` with a real prompt, allowed 60 seconds,
  failing on what the daemon would misread or refuse — an `error_code` outside
  `quota`, `rate_limited`, `not_configured`, `unavailable` and `refused`, an
  answer with neither a picture nor a code, more than one picture, or a picture
  that is not PNG, JPEG or WEBP by its bytes; `ImageGetModels` the way the
  daemon admits the list (the model-id rule `AiGetModels` has, and a
  `default_model` in the list). `UNIMPLEMENTED` there is "no list", which is
  allowed. The plugin protocol follows Astra `21790d761`:
  `PluginCapabilityService.ImageGenerate` / `ImageGetModels`,
  `PluginImageGenerateRequest`, `PluginImageGenerateResponse`,
  `PluginImageModelInfo` and `PluginImageModelsResponse`.

- **A new `[permissions]` id, `receive_attachments`**, from the vendored
  `astra-plugin-manifest` re-synced with Astra `4b5d3081f`: a plugin's tools
  that declare `wants_attachments` are handed the pictures the person attached
  to the message a call answers (`PluginCallToolRequest.attachments`). Not a
  host RPC — the daemon sends them. **High-risk**, its own consent checkbox, not
  refused to a local import. **In no Astra release yet:** the daemon side is
  behind the `plugin-provider-slots` build feature. `astra-plugin check` accepts
  the id instead of warning that this Astra grants nothing for it, and the
  scaffold offers it as a commented optional line. The plugin protocol follows
  Astra `4b5d3081f`: `PluginToolDef.wants_attachments = 4` and
  `PluginCallToolRequest.attachments = 4`; `astra-plugin test` sends no
  pictures.

- **Two new `[permissions]` ids**, from the vendored `astra-plugin-manifest`
  re-synced with Astra `d6fc58808`: `speak` (`Speak` / `StopSpeaking`
  — the plugin's words in Astra's voice; high-risk, its own consent checkbox,
  not refused to a local import) and `read_user_identity` (`GetUserIdentity` —
  per-plugin pseudonyms for the installation and the signed-in account; not
  high-risk). `astra-plugin check` accepts both instead of warning that this
  Astra grants nothing for them, and the scaffold offers both as commented
  optional lines beside `read_ai_settings`.

- **`astra-plugin test` probes `AiGetModels`** for a plugin that declares
  `ai_provider`: Astra (from `17587566b`) calls it again, when the plugin starts
  and on the AI page's refresh, and `spec/hooks.yaml` lists it `live`. The probe
  checks the list the way the daemon admits it — a model whose id is empty,
  longer than 200 characters or carries a control character, a `default_model`
  not in the list, and a `tool_loading` other than `""`/`"all"` are errors here,
  where Astra would drop or ignore them in silence. `UNIMPLEMENTED` is "no
  list", which is allowed (the hook is optional).
- **The `ai-provider` scaffold lists its models, with hints**, in all three
  languages: `demo-1`, the default, and `demo-vision`, whose hints say it reads
  pictures (`accepts_images`, a 128k context window). Hints change only Astra's
  turns on that model, and only in a daemon built with `plugin-provider-slots`.
  The scaffold needs the SDKs that can state them (Rust 0.7.5, Python 0.6.5,
  TypeScript 0.7.4).
- **The plugin protocol follows Astra `17587566b`.** `AiGetModels` is no longer
  deprecated; `PluginAiModelHints` (new), `PluginAiModelInfo.hints = 3`,
  `PluginAiModelsResponse.provider_hints = 3`, `PluginImage` (new) and
  `PluginAiMessage.images = 5`.

- **The UI Kit matches Astra `ff6f952e92c4` (main).** `astra-plugin new` vendors
  the kit's declarations into `frontend/vendor/astra-plugin-ui/`, resynced
  after `ASTRA_REF` was deleted and `proto-upstream` started checking out
  Astra `main` again instead of the `release/0.2.7-final` branch that had been
  hiding this drift. The snapshot gains:
  - `Slider` takes `marks`, `aria-label` and `aria-valuetext`;
  - `CardBaseProps.variant` gains `"solid"`, alongside `"surface"` and
    `"subtle"`;
  - the theme exposes `--color-plate`, `--color-plate-hover`,
    `--surface-frost`, `--surface-standalone`, `--surface-standalone-hover`
    and `--surface-standalone-raised`;
  - three icons: `briefcase`, `waveform` and `astroid`.
  Nothing was removed or renamed.

- **The plugin protocol follows Astra main to `ff6f952e92c4`.**
  `SettingsResponse` gains `fast_reasoning_effort = 36` (optional string, the
  saved reasoning default for Fast chats), and `FieldSchema` gains
  `validation_pattern = 19` / `validation_message = 20` (an optional Unicode
  regexp and its i18n refusal string). Protocol stays generation 1; nothing
  removed or renumbered.

### Changed

- **The vendored `astra-plugin-manifest` is 0.1.2.** Only doc comments moved:
  `kind` is a Workshop item, never a "marketplace" one (the owner's naming
  rule, Astra 795e2cd6c), which the generated manifest reference in all seven
  languages now follows. No code changed.
- **The vendored `astra-plugin-manifest` was 0.1.1.** Only its README moved: a
  path that still said `astra-rs/astra-plugin-manifest` after Astra flattened
  its tree. C37 refuses a vendored crate whose bytes differ from the version
  crates.io already holds, because the CLI's release skips a version that is
  already published and would ship the older copy; so the README fix is a
  patch release of the crate, published before this CLI. No code changed.

### Fixed

- **A bundle built on Windows verifies, and hashes like the same build on
  Linux.** Since the move to `zip` 9, every entry of a Windows build was
  recorded as made by DOS, because `zip` 9 takes the host's system unless told
  otherwise. DOS attributes carry no Unix mode, so the build's own check read a
  synthesised `0664` back and refused with `Mode mismatch … MANIFEST says 0644,
  archive has 0664`. The same sources also produced a different digest on each
  OS. Every entry is now made by Unix on every host. The bug was never released:
  it came in after 0.5.1, and CI's Windows scaffold jobs caught it on `master`.

### Security

- **Opening a bundle refuses archives that two readers would read
  differently** (`zip` 9.2.0 plus our own checks): local and central headers must
  agree (`validate_header_consistency`), a deflate stream must end exactly at its
  recorded compressed size, and an entry may not carry general-purpose bit 3 (a
  trailing data descriptor) or the `0x7075` Unicode Path extra field. A manifest
  entry with a ZIP64 size is refused. The vectors these checks are tested against
  live in `testdata/zip-cloaking/`, shared by digest with the registry bot, the
  games catalogue, minice and the daemon. MSRV is now 1.88.

## [0.5.1] — 2026-10-25

Additions only, so the patch slot ([`docs/en/versioning.md`](../docs/en/versioning.md)).

### Added

- **The UI Kit matches Astra 0.2.7.** `astra-plugin new` vendors the kit's
  declarations into `frontend/vendor/astra-plugin-ui/`, and they were the
  0.2.6-era snapshot. A frontend typed against them could not use what the
  0.2.7 runtime renders. The snapshot is now Astra `489bb03be`:
  - `Select` takes `variant: "described"`, `width` (`"longest" | "content" | "full"`)
    and `title`;
  - an option takes `description`, `badge` and `tone: "warning"`;
  - `SelectLayout` is new;
  - the theme exposes `--control-focus` and `--link`.
  Nothing was removed or renamed.
- **`init-ci` keeps an author's `wake-registry:` choice.** The reusable
  `plugin-release.yml` now has a `notify` job. Once a public release is out, it
  sends the registry one `author.wake`, so the registry takes the tag up at its
  next run instead of when it next polls. Before, a tag could wait up to
  30 minutes, and a public release once had no submission 21 hours later.
  `init-ci` pins the workflow by commit and rewrites that pin. It now carries
  over a `wake-registry: false` the author set, and never adds the key itself.

## [0.5.0] — 2026-10-16

Release B of the registry's cutover: `publish` opens the panel for everybody.

**0.5.0, because a behaviour is removed.** The registry closed its issue
channel at the cutover — no listing form, no release ping, no `/recheck` — so
`publish` no longer builds a GitHub issue link for anyone. A script that parsed
the URL `publish --print-url` printed gets a different one. Per
[`docs/en/versioning.md`](../docs/en/versioning.md)'s 0.x reading, that is the
minor slot.

### Added

Landed on master between `cli-v0.4.0` and this release, and shipped by it:

- **The `wakeword` capability.** `astra-plugin new --caps wakeword` and the
  vendored manifest crate accept it, and `astra-plugin test` probes the
  wake-word protocol's three `CallFromUi` methods — `status`, `reset-audio`,
  `process-audio` — for the shapes `docs/en/wakeword-plugins.md` names.
- **`build` warns when the icon is over the registry's cap**,
  `max_icon_bytes` (8,192 bytes, `spec/listing-limits.yaml`). It measures the
  icon the registry picks, the first of the accepted names present. A warning,
  never a refusal: over the cap the registry drops the icon
  (`W_ICON_DROPPED`) and lists the release anyway.
- **Kazakh (`kk`)** is a language a plugin may ship, because Astra main
  accepts it: `astra-plugin locale add kk` no longer refuses it.
- **The `web_search` capability** (the vendored `astra-plugin-manifest` is
  synced to the Astra working tree that adds it; the daemon half lands with it).
  `check` accepts `[capabilities] web_search = true`; `new --capabilities
  web_search` scaffolds the hook in all three languages, answering with an
  in-band `not_configured` refusal until it is implemented; and `test` calls
  `WebSearch` with a real query. A refusal the plugin means (`error_code`
  set) passes, because the daemon reads it as an answer; an `error_code`
  outside the five the daemon knows, more hits than were asked for, or a hit
  whose URL is not http(s) fails, because the daemon would misread or drop it.
  The probe allows 20 s rather than the usual 10, since the hook's whole job is
  a round trip to another server. Declaring the capability makes a manifest
  unreadable by an Astra that predates it, so set `plugin.min_astra_version`.
  Guide: `docs/en/web-search-plugins.md`.
- **`check` reads `"x-astra-advanced"` in the `[config] schema`**, the keyword
  that folds a setting behind Astra's *Advanced settings*. It warns about a
  value that is not a boolean — Astra folds a field only for `true`, so
  `"true"` leaves it on screen while its author believes it folded — and about
  a property that is both `required` and advanced, which hides a setting the
  plugin needs. Documented in `docs/en/3-reference/config-fields.md`.
- **The `music_provider` capability.** `astra-plugin test` probes the five
  `music_provider` hooks. The probes name a session and an item no plugin
  reports, so a correct plugin REFUSES in band and nothing on the user's real
  player is paused, liked or started; `MusicSubscribe` must deliver its first
  snapshot at once. `--capabilities music_provider` scaffolds `music_control`
  (an in-band `not_configured` refusal) and, in Rust, the `music_publisher`
  hook, in all three languages.
- **`--ui vanilla|react`**, independently of the backend language, using host
  Astra primitives; authoring-only UI types and an adapter are embedded, and
  `frontend/` is built from `build` and `dev`.

### Changed

- Refresh the embedded UI v1 declarations and tokens for Astra's shared Inter
  typography, glass and motion update; preserve existing menu exit callbacks.
- **`astra-plugin publish` opens the panel's submission page for every
  repository** (FLOW-45), `https://astra.minice.ai/plugins/_/submit?repo=<owner>/<name>&tag=<tag>`,
  with the repository and the tag filled in. The page submits nothing until
  the author does, signed in. A repository whose owner file at `HEAD` carries
  no binding line is told first that the registry refuses its first listing
  `B_UNBOUND`, and how to bind.
- **`--notify` is a stub for this one minor release** (FLOW-47). It prints
  that the registry detects a new tag by itself, then opens the same page. The
  next minor removes it.
- `publish --dry-run` no longer lists the owner-file login check: it belonged
  to the issue form, which is gone. The binding verdict, eligibility, the ids
  against the identity record and the workflow allowlist stay (FLOW-48).
- The ping text's "within minutes" is gone with the ping (ROLL-47 C4): nothing
  promises how soon the registry's poll notices a tag.
- **`publish --dry-run`'s last paragraph says what the registry does with a
  release that passes** (contract 3.0.0, DEC-19): it publishes at once, marked
  as not reviewed by Astra moderators, and only a change of hands on a listing
  that already exists waits for a moderator. It used to say "published now,
  delayed 24 hours, or held for a person". `docs/*/publishing.md` quotes the
  section as a transcript, and `the_documented_dry_run_is_what_this_prints`
  holds the English copy to what this binary prints.
- **The manifest's top-level `kind` and `requires` are reserved, and every
  command that reads a manifest as a plugin refuses another value** (contract
  3.14.0; the vendored `astra-plugin-manifest` is synced to Astra `0ba3949d`).
  `kind` must be absent or `"plugin"`; `requires` absent, `[]`, `{}` or `""`.
  The marketplace will carry items that are not plugins, and the manifest
  keeps top-level keys it does not know, so without this `check` passed a
  `kind = "game-integration"` item, `build` packed it as a plugin and `publish`
  sent it on. `check` (and its alias `validate`), `build`, `publish`, `dev` and
  `test` now stop with exit 1 and the daemon's own sentence, with its subject
  changed: *this item is a game-integration; this version of the CLI installs
  plugins only. Update the CLI to install it.* `doctor` reports the same
  sentence. The rule runs on the raw document first, so an item with no
  `[plugin]` table gets the sentence and not a parse error. No scaffold writes
  either key and no `plugin.toml` in this repository has one; a manifest that
  used either name for something else is refused now, which is why this waits
  for a minor release.
- **`init-ci` writes its template version on the caller's first line**,
  `# astra-plugin init-ci template 1`, from the new
  `CALLER_TEMPLATE_VERSION` (registry plan AP-24). A generated workflow stays
  in the author's repository for as long as nobody reruns `init-ci`. The
  contract therefore supports what each template version compiles for 12
  months after the first release that stops writing it (ID-73), and that
  period needs a name for each shape of the file. The template is the same
  one every release since `cli-v0.2.1` has written: it calls the reusable
  workflow and nothing else, so it is still template **1**. The only change
  is the comment. `check` reads callers by key, so an existing file without
  the line is still recognised. The versions and the releases that write them
  are listed in `spec/init-ci-templates.yaml`, which mirrors astra-registry's
  token file, and C33 holds the list to both.
- **The first CLI release that can reach crates.io.** It depends on the
  vendored `astra-plugin-manifest` with a `version` beside its `path`, and
  `release-cli.yml` uploads that crate first, then this one, once crates.io
  holds the `astra-plugin-sdk` it requires (`sdk-v0.7.2`). `cli-v0.2.1` to
  `cli-v0.4.0` shipped binaries only: their crates.io job refused the
  path-only dependency every time. C37 (`tools/check-crates-publish.py`) now
  dry-runs the whole chain on every pull request.

### Fixed

- The nonexistent `web/index.html` scaffold URL; frozen frontend dependencies
  are now installed in the release build job for every backend.

### Removed

- `REGISTRY_REPO`, `LISTING_TEMPLATE`, `RELEASE_PING_TEMPLATE` and
  `release_ping_command` in `commands/publish.rs`, and the percent-encoder only
  they used. The panel link is built from `src/panel.yaml` (`panel.rs`).

## [0.4.0] — unreleased

Binding a repository to a Minice account, predicting what the registry will say
about it before the tag, and sending a bound repository to the panel instead of
an issue form. Plus the registry's id rules, which `check` now refuses on.

**0.4.0 and not 0.3.1, because `check` refuses trees 0.3.0 passed.** A plugin
whose id the registry reserves (`moderation`, `p`, a 65-character id) or whose
owner file carries a malformed binding line now fails `astra-plugin check` and
`publish --dry-run` with exit 1. Per
[`docs/en/versioning.md`](../docs/en/versioning.md)'s 0.x reading — *minor may
break source compatibility, patch is bug fixes and additions only* — a script
that can start failing is the minor slot. `dev` and `build` refuse neither:
the registry's rules decide what gets listed, never what an author may run.

### Added

- **`astra-plugin init-ci --binding <token>`** writes `astra-binding: <token>`
  as the first line of the repository root's `.well-known/astra-plugin-owner`
  (contract FLOW-49), whatever directory the plugin is in. It removes every
  earlier line that begins `astra-binding` and a colon, in any case and
  anywhere in the file — a leftover `Astra-Binding:` is `B_BINDING_MALFORMED`
  at ingest — and keeps every other line byte for byte. It refuses anything
  outside the minted grammar, `[A-Za-z0-9_-]{22,128}` (FLOW-50), without
  echoing what it refused; uses no network; does not touch the release
  workflow; and prints the docs section on what a token is and is not
  (ID-14).
- **`astra-plugin check` predicts the binding** (FLOW-51, MIG-15), with one
  reader — `src/binding.rs`, run in this crate's tests against every case of
  astra-registry's `tests/binding-line/vectors.json`, mirrored here and
  compared by C31. From the working tree, or with **`--tag <tag>`** from
  `<tag>^{commit}` through local git: for an annotated tag that is the commit,
  never the tag object, which is what the registry reads. A malformed line is
  a registry refusal (`B_BINDING_MALFORMED`); no line is a registry warning
  predicting `B_UNBOUND`, never strict-fatal; and every `check` names the four
  answers it cannot give (FLOW-52): `B_BINDING_UNUSABLE`, `B_OWNER_CHANGED`,
  `B_REPOSITORY_RECYCLED`, `E_WORKFLOW_NOT_ALLOWED`. `--json` carries a
  `binding` object (source, peeled commit, outcome, token) and `not_checked`.
- **`astra-plugin publish` opens the panel for a bound repository** (FLOW-45,
  first half). When the owner file at `HEAD` carries one valid binding line,
  `publish` — `--notify` included — prints and opens
  `https://astra.minice.ai/plugins/_/submit?repo=<owner>/<name>&tag=<tag>`,
  the panel's submission page (contract FLOW-77), instead of an issue form:
  the registry ignores issue commands for a bound submission. The page fills
  itself in from the link and submits nothing until the author does, signed
  in. An unbound repository keeps the issue form until the registry's cutover.
  The address is read from `src/panel.yaml`, a copy of `spec/panel.yaml`,
  which C28 holds to astra-registry's token file member by member.
- **The registry's id rules** (AP-7): `check` and `publish --dry-run` refuse
  `E_ID_RESERVED` and `E_ID_CHARSET` and warn `E_ID_RESERVED_PREFIX`, from
  `spec/reserved-ids.yaml`, which C27 holds to astra-registry's policy. A
  fourth severity, *registry*, so `dev` and `build` make each a note.
- **`astra-plugin new` scaffolds a step with an icon.** The `actions` and
  `triggers` templates in all three languages set `icon_svg` (`iconSvg` in
  TypeScript, `icon` on Rust's `#[action]`), so a plugin drawn from the
  scaffold arrives in the command editor with a glyph of its own instead of a
  generic plugin mark. (This line sat under 0.3.0 below, which had already
  shipped without it.)
- **The scaffold's action and trigger labels are `$keys`**, seeded in
  `locales/en.json`, with `min_astra_version = "0.2.1"` written only when a key
  is emitted — the first Astra release that resolves them.

### Changed

- `publish --dry-run`'s list of what only the registry can check (FLOW-48)
  names the binding verdict (`B_BINDING_UNUSABLE`), eligibility
  (`B_ACCOUNT_INELIGIBLE`), the ids against the identity record
  (`B_OWNER_CHANGED`, `B_REPOSITORY_RECYCLED`) and the workflow allowlist
  (`E_WORKFLOW_NOT_ALLOWED`). The owner-file login line stays, qualified: it is
  what the registry checks for a request through the issue form, until the
  cutover.
- **"No second account to create" is withdrawn** (contract ROLL-47 row C3). The
  module doc of `src/main.rs`, and so `docs/*/reference/cli.md`, said it; from
  this release a repository is bound to a Minice account holding `astraUser`.
  The rest of that paragraph stands: there is still no `login`, no stored
  credential, and no call to any service — C26 is what holds it.
- The TypeScript scaffold pins `"astra-plugin-sdk": "^0.7.0"`: npm has served
  0.7.0 since 2026-08-25.
- `astra-plugin test` builds against SDK 0.7.2, which carries the invocation
  field a conversation's tool call sends; the probe sends none.

## [0.3.0] — 2026-08-23

The whole `astra-plugin locale` command group, two new pack-time refusals, and
a bundle-size cap that answers before the tag instead of after it.

**0.3.0 and not 0.2.2, because `build` now refuses bundles it used to pack.**
A `plugin.toml` that shipped under the 0.2.1 archives can fail `check` and
`build` today: E20 refuses a `$key` in `[plugin] name`/`description`, E21
refuses a `$key` whose English value is the empty string, and the artifact cap
refuses a `.astraplugin` the registry would not list. `locales.lock.json`
changed shape too. Per
[`docs/en/versioning.md`](../docs/en/versioning.md)'s 0.x reading — *minor may
break source compatibility, patch is bug fixes and additions only* — "your
build can start failing" is the minor slot. The `locale` group and the seeded
scaffold are additions and would have been a patch on their own.

### Added

- **`astra-plugin locale`** — `ls`, `add <code> [--prune]`, `sync [--accept]`,
  `check`, `extract`, `render [--lang]`, `pseudo`. `locales/` had rules that
  `astra-plugin check` and `build` enforced and no command helped you satisfy;
  these are that command. `ls` always prints how many codes
  `spec/locales.yaml` declares beside how many this plugin ships, so an empty
  result reads as empty rather than as a pass.
- **`astra-plugin new` seeds `locales/en.json` and `locales.lock.json`.** A
  directory that exists gets edited; one you have to learn about from a
  document does not. The lock goes at the project root, not inside `locales/`,
  because every top-level `*.json` in there is loaded as a locale keyed on its
  stem — `locales/locales.lock.json` would become a phantom locale called
  `locales.lock`.

### Changed (breaking)

- **`[E20]` — `[plugin] name` or `description` beginning with `$`.** The
  registry derives the store card from the PACKED `plugin.toml`, unresolved,
  and `MANIFEST.json` carries the same bytes, so a `$key` here is the literal
  text a user reads on the card — on every Astra that has ever existed,
  including ones that resolve keys perfectly well elsewhere. Not gated on
  `min_astra_version`, because the reader that breaks is not a daemon. Write
  English there and put the translation under `listing.name` /
  `listing.description` in `locales/<code>.json`.
- **`[E21]` — a `$key` whose `locales/en.json` value is the empty string.** An
  empty value is a *translation*, not a miss, so the daemon renders it: the
  label disappears, in every language, because the other nine fall back per key
  to English and English is the blank. `locale extract` prints a paste block;
  pasting it unedited is how a plugin got here.
- **`build` refuses a bundle over the registry's artifact cap**, and warns at
  half of it. A 300 MiB bundle previously packed, tagged, uploaded, and was
  refused *after* the tag — at the one point in a release where nothing can be
  taken back.
- **`locales.lock.json` changed shape**: every key gets an entry now, seeds
  included, and the lock covers the plural rows a language needs that English
  cannot carry. A lock written by 0.2.1 is rewritten by the first `sync` after
  the upgrade.

### Fixed

- **`astra-plugin locale sync` recorded an untranslated seed as a fresh
  translation, and the registry published your previous English as your Russian
  store card.**

  What you saw: nothing. `astra-plugin locale add ru` seeds `ru.json` with the
  English, which is the intended starting point. You then edited your
  description, `check` said `[E8] … Fix: astra-plugin locale sync`, and you ran
  it. `locale ls` said `stale 0`, `check` said OK, `build` packed it, the
  release went green — and the card in the catalogue carried the sentence you
  had just rewritten, in Russian and Japanese, for as long as nobody looked.

  Why: a value equal to English got **no lock entry**. So on the next `sync` the
  seed matched "differs from English, and the lock has never seen it", which was
  read as *newly translated* and stamped with the digest of the **new** English.
  Both sides then agreed the translation was current: the CLI's `[N3]` compares
  that digest, and so does the ingest bot's `W_LOCALE_STALE`. There was no
  finding anywhere, on either side of the tag.

  Now **every key gets an entry, including one whose value is still English** —
  a seed is a copy of a sentence, and a copy is the thing an edit has to be able
  to invalidate. A seed the English has moved out from under is `[N15]`, a new
  note that says what it is rather than calling it a stale translation; it is a
  note at both gates, because the reader gets English either way and refusing a
  release over a file nobody claimed to have translated is a different trade
  from refusing one over a confidently wrong Russian sentence.

  In the same mechanism: the lock now covers a plural row a language needs and
  English cannot carry. `ru`'s `few` and `many` are measured against
  `<base>.other`, so rewriting both English rows of a four-row Russian family
  reports **four** stale and not two — it reported two, `--accept` cleared it,
  and the family shipped two-thirds updated and reading fresh.

  **One thing to check once, on a plugin you started before this build.** A lock
  written by an older `astra-plugin` has no entry for its seeds, so the first
  `sync` after this upgrade still has no evidence for a value that differs from
  today's English and has never been recorded — it stamps it as a translation,
  exactly as before. Run `astra-plugin locale sync` once and read what it
  reports; from that point the lock is complete and an English edit ages the
  seeds like everything else.

### Note for maintainers

Bumping this version makes `docs/en/reference/cli.md` stale — it is generated
from the binary and embeds `astra-plugin 0.3.0` in two places. Run
`cargo build --release --manifest-path astra-plugin-cli/Cargo.toml` and then
`python3 tools/docgen/gen.py`, and commit the result with this change. CI runs
`python3 tools/docgen/gen.py --check` and fails otherwise.

The six translated `docs/<locale>/reference/cli.md` carry the version too and
`gen.py` does not write them, so substitute by hand — **but do not go looking
for two occurrences in each.** Measured on this commit: `en`, `ja` and `zh` have
two; `de`, `es`, `ru` and `uk` have one. An earlier draft of this note said "the
same two strings" and would have sent somebody hunting for a second hit in four
files that do not have one. Grep, do not count from memory:

    grep -rn 'astra-plugin <old-version>' docs/

## [0.2.1] — 2026-08-15

### Fixed

- **`astra-plugin init-ci` pinned a tag object where a commit was required, so
  every author's first release failed.**

  What you saw: `init-ci` wrote `.github/workflows/release.yml` and looked
  correct. The first `git push --tags` then failed in GitHub Actions before any
  job started — the run went red immediately, nothing was built, and the failure
  named the `uses:` line: GitHub reports it as an **invalid workflow reference**
  (it cannot find a workflow at that SHA, because that SHA is not a commit).
  `init-ci`'s own printed note warns about `invalid value workflow reference`,
  and the tool that wrote the warning was causing it.

  Why: the pin is resolved with `git ls-remote <url> refs/tags/plugin-release/v1`.
  An exact refspec returns exactly that ref and nothing else. `plugin-release/v1`
  is an **annotated** tag — the kind a real release carries, because it has a
  message — and an annotated tag's ref points at the *tag object*, whose SHA is
  not a commit. `uses: owner/repo/.github/workflows/x.yml@<sha>` takes a commit.
  The lookup now asks for `refs/tags/<t>` **and** `refs/tags/<t>^{}`, the peeled
  line, and prefers the peeled one whichever order the remote sends them in.

  It hid because a *lightweight* tag points straight at the commit, so the
  one-pattern lookup was right and nothing looked wrong. Every test and every
  earlier run had no release tag at all and fell through to the default-branch
  head, which is also a commit.

  Landed in `5b8ab22`, which is on `master`. Reported as
  [AstraPlugins#2](https://github.com/mihailinl/AstraPlugins/issues/2).

  **The remedy is to rebuild the CLI and re-run `init-ci`.** Nothing is fixed in
  place: an existing `release.yml` still carries the bad SHA in its `uses:`
  line, and `init-ci` is safe to re-run — it keeps your inputs and rewrites the
  pin.

  ```bash
  cargo install --path astra-plugin-cli     # from a clone; or --git, see the docs
  astra-plugin --version                    # must print 0.2.1
  astra-plugin init-ci .                    # rewrites the pin, keeps your inputs
  ```

  If `--version` still prints `0.2.0`, you are running the old binary — an
  earlier `cargo install` left it ahead of the new one on `PATH`.

- **`astra-plugin publish --notify` produced a link that lost everything it had
  prefilled.**

  The listing link has always named an issue template; the ping link did not —
  it was a plain `issues/new?title=…&body=…`. That worked only while the
  registry accepted blank issues. It no longer does: `astra-registry`'s
  `.github/ISSUE_TEMPLATE/config.yml` sets `blank_issues_enabled: false`, and
  GitHub answers a blank-issue URL by redirecting to `/issues/new/choose` and
  **discarding every query parameter on the way**. The author got an empty
  template picker, had to work out for themselves that they wanted *"A release
  of a plugin that is already listed"*, and had to retype the `/release` line
  the tool had just written for them.

  The link now names `release-ping.yml` and fills that form's one field:

  ```
  …/issues/new?template=release-ping.yml&title=…&command=…
  ```

  `command` is the textarea's `id`, which is how GitHub prefills a form. The
  `/release owner/repo <tag>` line stays first inside it, because the registry's
  `firstWrittenLine` skips the `### <label>` heading and blank line GitHub's own
  renderer inserts and nothing else.

  `--dry-run` and the listing link are unchanged.

### Changed

- Version bumped to `0.2.1` so a fixed build is distinguishable — `0.2.0`
  shipped both before and after `5b8ab22`, which is why the reporter of `#2`
  could not tell whether their rebuild had taken — and because `--notify` now
  emits a different URL. There is no flag or API change: the same command with
  the same arguments does the same thing, at an address that still works.

### Note for maintainers

Bumping this version makes `docs/en/reference/cli.md` stale — it is generated
from the binary and embeds `astra-plugin 0.2.1` in two places. Run
`cargo build --release --manifest-path astra-plugin-cli/Cargo.toml` and then
`python3 tools/docgen/gen.py`, and commit the result with this change. CI runs
`python3 tools/docgen/gen.py --check` and fails otherwise.

## [0.2.0] — unreleased

Breaking, against 0.1.x scripts.

### Changed (breaking)

- `validate` became **`check`**, and `create` became **`new`**.
- `dev` no longer spawns the plugin itself. It asks the running Astra daemon to
  sideload it, so the plugin registers and behaves as an installed one does.
  `--standalone` keeps the old spawn-it-directly behaviour, and prints a note
  saying the plugin cannot register with Astra that way.

## [0.1.x]

Earlier development; see git history.
