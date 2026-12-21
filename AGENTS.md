<!--
SPDX-License-Identifier: GPL-3.0-or-later
Copyright (C) 2026 Minice — https://minice.ai
-->

# AGENTS.md — read this before you run anything

**AstraPlugins is the authoring side of Astra's plugin system:** three SDKs
(Rust, Python, TypeScript), the `astra-plugin` CLI, the protocol they speak, the
specs that keep them in step. Nothing here runs Astra — the daemon that loads
plugins is a different repository.

**`astra-plugin` is the tool for everything** — scaffolding, checking, running,
testing, packaging, releasing. Use it; do not do its job by hand.
Full docs: [`docs/en/README.md`](docs/en/README.md).

## 1 · Install the CLI

Install the `astra-plugin` binary as described in
[docs/en/install-cli.md](docs/en/install-cli.md). Prebuilt archives are available
for Windows x64 and Linux x64. A source build is useful when working against an
unreleased checkout or a platform without an archive; it needs **Rust 1.85+**
and **`protoc` on `PATH`**. `cargo install astra-plugin-cli` may not be
available from crates.io; follow the install guide instead.

```bash
cargo install --path astra-plugin-cli                                   # from a clone
cargo install --git https://github.com/mihailinl/AstraPlugins astra-plugin-cli --locked
```

Both source-build commands install the executable **`astra-plugin`**, not
`astra-plugin-cli`. The prebuilt archive contains the same executable.

**Do not gate on `astra-plugin --version`.** Both lines above build `master`,
and `master`'s `Cargo.toml` says `0.2.0` — so a build that carries every fix
still prints `0.2.0`, and re-running the install line will never change that
number. The bug worth checking for is `init-ci` pinning an annotated tag's
*object* SHA where GitHub requires a commit, which broke every first release
([#2]); its fix is **commit `5b8ab22`**, which landed on `master` *before* the
bump that named `0.2.1`. So: a `master` build has the fix whatever the number
says, and no `0.2.1` build lacks it. The check that settles it reads the pin
rather than the version — run `astra-plugin init-ci` and compare the SHA it
reports with `git ls-remote https://github.com/mihailinl/AstraPlugins.git
refs/tags/plugin-release/v1 'refs/tags/plugin-release/v1^{}'`, taking the peeled
`^{}` line when there is one. The bug is dated: `plugin-release/v1` was an
annotated tag from 2026-08-11 to 2026-08-19 and a CLI older than `5b8ab22`
pinned its tag object `dc1a044876926e9cf1170f034e2eab533ec07641`; the tag is
lightweight now, so nothing reports that SHA.

[#2]: https://github.com/mihailinl/AstraPlugins/issues/2

There is **no workspace `Cargo.toml`** at the root, so `cargo build -p …` fails
with `could not find Cargo.toml`. Every cargo command here needs
`--manifest-path <crate>/Cargo.toml`, and a locally built CLI lands in
`astra-plugin-cli/target/release/`. More:
[`docs/en/install-cli.md`](docs/en/install-cli.md).

## 2 · Create a plugin

```bash
astra-plugin new my-plugin --lang rust --template tool
```

`--lang` is `rust` (default), `python` or `typescript`. `--template` — one of
`tool tts stt stt-streaming ai-provider ui desktop-widget action-trigger client blank native-widget` — picks
the capabilities and the example code; `--capabilities` overrides that set.

For UI and desktop-widget templates, choose `--ui vanilla` (default) or `--ui react`
independently of the backend language. Both use the installed application's
actual UI Kit primitives; React frontend dependencies live in `frontend/` and
are installed with `bun install --frozen-lockfile`. Start with
[the UI Kit guide](docs/en/4-sdk/ui-kit.md), rather than recreating controls.

**Do not hand-write `plugin.toml`, and do not copy one out of `examples/`.** The
scaffold writes a correct manifest with commented, ready-to-uncomment permission
lines. `[capabilities]` is what Astra may call **into** your plugin (fifteen keys);
`[permissions]` is what your plugin may call **out** to Astra (fourteen ids,
default-deny, each needing a `reason` the user reads before consenting). They are
independent — declaring `tools` does not grant `fire_trigger` — and both are
**closed sets**, where an unknown key is a hard parse error, not a warning:

```console
$ astra-plugin check .
  ERROR: [capabilities] Capability 'ui_panels' does not exist — Astra calls it 'ui_contributions'.
Error: Check failed with 1 error(s)
```

Reference: [`docs/en/reference/manifest.md`](docs/en/reference/manifest.md),
[`docs/en/3-reference/permissions.md`](docs/en/3-reference/permissions.md).

## 3 · The loop

Each takes a path, defaults to `.`, and accepts `--json` — one document, no
progress lines, which is what you want when parsing. Exit codes: `0` fine ·
`1` the plugin is wrong · `2` the CLI could not run. Prefix each with
`astra-plugin`.

- `check .` — manifest, config schema, release workflow. `--fix` applies what it
  can prove; `--strict` makes warnings fatal.
- `dev .` — builds, then asks the **running Astra** to sideload it, with
  hot-reload. Without Astra: `Could not read …/astra/daemon.token` — start it.
- `test .` — the real feedback loop, and it needs no daemon: runs your plugin
  against a mock one, calling every hook your capabilities imply.
- `build .` — packs a `.astraplugin` bundle and prints its digests;
  `--all-targets` builds every platform bundle a listing needs.

Also `astra-plugin doctor` (why won't it start) and `astra-plugin logs <id>`.

## 4 · Publishing

**Publishing is not pushing source.** The registry never builds anything: it
reads *attested* bundles — artifacts GitHub cryptographically ties to the
workflow run that produced them — off your GitHub Release, and verifies each one.
A hand-built bundle is refused however good it is.

1. `astra-plugin init-ci` writes `.github/workflows/release.yml`: a short workflow the
   author owns (`--reusable` writes a caller pinned to a commit of Astra's reusable
   workflow instead). `astra-plugin init-ci --binding <token>` writes the
   other file, the line in `.well-known/astra-plugin-owner` that binds the repository
   to your Minice account. It writes only that line. The token is the one the panel
   minted for your account.
2. `astra-plugin version <semver>` — sets the version in every manifest at once.
3. Commit, tag, `git push --tags`. CI builds, attests and uploads the bundles.
4. `astra-plugin publish --dry-run` — runs every registry check that can run
   locally, and names the ones only the registry can.
5. `astra-plugin publish` — prints, and offers to open, the panel's submission page
   with the repository and tag filled in. You submit it there, signed in to the account
   the repository is bound to. It uploads nothing and holds no credential.
   If the author gave you an agent key (`ASTRA_AGENT_KEY` in your environment),
   `astra-plugin publish --agent-key` submits the tag itself and `astra-plugin init-ci
   --agent-key` mints and writes the binding line, for the repositories the key covers
   and nothing else. Never print the key, write it to a file, or put it on a command
   line. Without a key, hand the author the page `publish` prints.

Full story: [`docs/en/publishing.md`](docs/en/publishing.md),
[`docs/en/5-publish/`](docs/en/5-publish/release-with-ci.md).

## 5 · House rules

**Never hand-edit a generated file.** The next generator run reverts it and CI
fails on the drift. Change the source, re-run the generator, commit both.

| Generated | Generator |
|---|---|
| `astra-plugin-ui/**`, CLI vendor and `ui_assets.rs` | `tools/sync-ui-kit.mjs`; correspondence with Astra requires both checkouts and explicit refs |
| `docs/*/4-sdk/ui-kit.md` | `bun tools/gen-ui-docs.mjs` (public contract and locale templates) |
| `docs/en/reference/*.md` | `python3 tools/docgen/gen.py` (reads the built CLI binary) |
| `docs/en/parity.md`, `docs/en/hooks/*.md`, `spec/generated/conformance.json` | `python3 tools/parity/gen.py` |
| `astra-plugin-sdk*/…/limits.{rs,py,ts}` | `node tools/gen-limits.mjs` |
| `astra-plugin-sdk*/…/plural.{rs,py,ts}` | `node tools/gen-i18n.mjs` |
| `astra-plugin-sdk-python/…/proto/plugin_pb2{,_grpc}.py` | `grpc_tools.protoc` + one `sed` (see that directory's `__init__.py`); `tools/check-python-stubs.py` compares |
| `proto/plugin.proto` + its two vendored copies | `tools/sync-proto.sh` (source is in `Astra`) |
| `astra-plugin-sdk-ts/src/generated/*` | `bun run generate` in `astra-plugin-sdk-ts/` |
| `astra-plugin-cli/vendor/astra-plugin-manifest/src/**` | `tools/check-manifest-crate.sh --sync` (source is in `Astra`) |
| `astra-plugin-cli/src/conformance.json` | copied from `spec/generated/conformance.json` |

The proto row, its two stub rows and the UI Kit row above all move together
whenever Astra's plugin proto or UI Kit changes upstream. **`tools/resync-astra.sh
--astra-dir <path-to-Astra>`** runs that whole recipe — slice, vendored copies,
both stub regenerations, `ASTRA_PROTO.lock`, the docs digests in every locale,
and the UI Kit snapshot — in one command, and commits only what moved.
To follow Astra's main, run **`tools/resync-pr.sh`** instead of opening a resync
pull request by hand: it pushes onto the one open `sync/astra-*` pull request, or
opens it when none is open. A change that needs the new protocol runs
`tools/resync-astra.sh` on its own branch as its first commits.

**[`spec/hooks.yaml`](spec/hooks.yaml) and [`spec/limits.yaml`](spec/limits.yaml)
are the source of truth** — for the 51 hooks, and for the numbers that must be
identical in the daemon and the SDKs. Both are shared with `Astra`, so changing
either is an *issue first* change (§6).

**Run these from the repository root before proposing anything** — all eight were
run for this file, all eight exit 0. `check-python-stubs.py` needs the exact
`grpcio-tools` its own message names; a different one is reported as a toolchain
mismatch and never as drift:

```bash
bash tools/check-proto.sh                    # one protocol, vendored copies in sync
bash tools/check-manifest-crate.sh           # plugin.toml has exactly one definition
python3 tools/parity/gen.py --check          # the generated parity docs are current
python3 tools/parity/check.py                # the spec and the three SDKs agree
ASTRA_RS_DIR=/nonexistent node tools/gen-limits.mjs --check
node tools/gen-i18n.mjs --check              # the generated plural tables (C17)
python3 tools/check-locales.py               # the locale couplings; --rules is the list
python3 tools/check-python-stubs.py          # plugin_pb2*.py vs plugin.proto (gap 8)
```

Four exit 0 while skipping something, so read the output, not just the code —
[`CONTRIBUTING.md`](CONTRIBUTING.md#then-run-the-checks) says which and why, and
why `ASTRA_RS_DIR=/nonexistent` is not decoration. Touched a CLI flag, the
manifest crate, the proto or an SDK error type? Then also `cargo build --release
--manifest-path astra-plugin-cli/Cargo.toml`, then `python3 tools/docgen/gen.py
--check`.

`npm` is not on `PATH`; use `bun`. Licences are not uniform: SDKs, macros and
examples are **MPL-2.0**, the CLI, tooling, specs and docs **GPL-3.0-or-later**.
Never invent a version, and do not copy one here: README's
[Publication state](README.md#publication-state) table is what crates.io, PyPI
and npm hold, the CLI's row included, and C23b asks the registries whether it
still is.

## 6 · If you find a bug, say so

**Do not stay quiet, and do not silently work around it.** A defect you routed
around is a defect the next person hits. Reporting one you cannot fix is a
complete contribution.

- **Small and provable** — a typo, a broken link, a wrong flag or path, a one-file
  bug with an obvious correct behaviour, a test for existing behaviour → **fix it
  and open a pull request.**
- **Behavioural, cross-repository, or a design question** — anything changing
  runtime behaviour, anything that also needs a change in `Astra` or
  `astra-registry`, anything editing `spec/hooks.yaml`, `spec/limits.yaml`,
  `proto/plugin.proto`, or a capability or permission set → **open an issue
  first.** In doubt, issue first.

Which repository, and which template:

- A plugin, SDK, CLI, scaffold, example or docs bug → **AstraPlugins**, *Bug
  report*; an idea or a question → *Plugin idea or question*.
- Anything about the catalogue — getting a plugin listed, a report, an appeal —
  is the **panel's**, at https://astra.minice.ai/plugins, signed in to a Minice
  account, not an issue in any repository. The registry closed its issue
  channel at the cutover:

  | What you have | Where |
  |---|---|
  | Get a plugin into the catalogue for the first time | Bind the repository (`astra-plugin init-ci --binding <token>`), tag, then `astra-plugin publish` opens the panel's submission page |
  | A new release of a plugin **already** in the catalogue | Nothing: the registry detects the tag, and the panel shows its state |
  | A listed plugin is not what it says it is | The panel's report, on the plugin's page |
  | A yank, delist, deprecation or revocation you think is wrong | The panel's appeal |

- A defect in the registry's **bot** — a wrong verdict, a check that misfires —
  is a **pull request** against
  **[`mihailinl/astra-registry`](https://github.com/mihailinl/astra-registry)**
  when it is a provable code bug; a submission's own state and reasons, and
  Recheck, are in the panel.
- A security hole — anything that would let somebody ship code to a user — goes
  to security@minice.ai, never to a public issue in either repository.
  `CONTRIBUTING.md` §Security is the rule and states what is and is not true
  about the trust model.

Either way give the exact command, the complete output including the exit code,
`astra-plugin --version`, your OS and architecture, and what you expected — the
templates ask for exactly that. Do not commit, push, tag or change anything on
GitHub unless you were asked to in this session; reading with `gh` is fine. Full
rules: [`CONTRIBUTING.md`](CONTRIBUTING.md).
