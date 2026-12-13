# Astra plugin documentation

A plugin is a separate program that Astra starts and talks to over gRPC. It can
give the model tools, provide a text-to-speech or speech-to-text engine, add
steps and triggers to the command editor, contribute UI, or act as a chat client
of its own.

There are two journeys here, and everything on this page belongs to one of them.

## Writing a plugin

[Plugin UI Kit](4-sdk/ui-kit.md) · [Desktop widgets](4-sdk/desktop-widgets.md)

| | |
|---|---|
| [What a plugin is](1-orientation/what-is-a-plugin.md) | The fourteen capabilities, and which one you want |
| [Architecture](1-orientation/architecture.md) | Process model, the two services, the auth handshake |
| [Security model](1-orientation/security.md) | What signatures prove, what they do not, and the privilege a plugin runs with |
| [Platforms](1-orientation/platforms.md) | linux-x64, windows-x64 and macos-arm64, per-OS paths, build prerequisites |
| **[Getting started](2-tutorial/getting-started.md)** | **Zero to a running plugin. Start here.** |
| **[Build with an AI assistant](../ai-authoring.md)** | Turn a plain-language idea into the right SDK, docs, checks and UI review |
| [Rust SDK](4-sdk/rust.md) · [Python SDK](4-sdk/python.md) · [TypeScript SDK](4-sdk/typescript.md) | One page each, including what that SDK cannot do yet |
| [Examples](7-examples/README.md) | Fourteen plugins in this repository, each with its platform |

## Publishing a plugin

**Publishing is a tagged release that GitHub's CI builds and attests, plus one
listing request, ever.** Pushing your source to GitHub is not publishing;
sending someone a zip is not publishing; asking a maintainer to build your
plugin is not publishing. The registry pins your plugin by the digest of the
exact file a user downloads and reads GitHub's build attestation to learn which
workflow, commit and repository produced those bytes — and a file built on your
laptop carries neither.

| | |
|---|---|
| **[Publishing a plugin](publishing.md)** | **The whole journey in one page: empty directory to listed plugin, every command with its output. Start here.** |
| [Install the CLI](install-cli.md) | Download a prebuilt `astra-plugin` and verify it, or build from source. Not `cargo install` — that cannot work, and this says why |

The three tiers of it, if you want one at a time:

1. [Release with CI](5-publish/release-with-ci.md) — `astra-plugin init-ci`, then a tag. GitHub builds and attests the bundle.
2. [Get listed](5-publish/get-listed.md) — one submission, once, ever. After that, releases are zero-touch.
3. Users install from inside Astra, with the artifact pinned by digest.

Two other ways to get a plugin onto a machine exist. **Neither is publishing.**
Both are for developers, both cost something, and both say what:

- [Install a local file](5-publish/local-install.md) — a `.astraplugin` received out of band. Four permissions are refused outright.
- [Sideload a source directory](5-publish/sideload.md) — the authoring loop. Requires Developer Mode, runs unsigned code with your full user account.

Also: [versioning and deprecation policy](versioning.md) · [migrating to 0.6](migration-0.6.md)

## Running one

| | |
|---|---|
| [Troubleshooting](6-operate/troubleshooting.md) | Keyed to the errors the daemon and the CLI actually print |
| [Logs](6-operate/logs.md) | Where they are, per OS, and how to follow them |
| [Performance](6-operate/performance.md) | Timeouts, start budget, shutdown grace, archive limits |

## Reference

Most of the reference tier is **generated** from the code it describes, and CI
fails when a checked-in page differs from a fresh run. That is deliberate: a
reference page that is written by hand is a second definition of the interface,
and it is always the one that is wrong.

| Page | Generated from |
|---|---|
| [`plugin.toml`](reference/manifest.md) | `astra-plugin-manifest` — the crate the daemon parses your manifest with |
| [CLI](reference/cli.md) | the `clap` definitions, by running `astra-plugin --help` |
| [Protocol](reference/protocol.md) | `proto/plugin.proto` |
| [Errors](reference/errors.md) | the error taxonomy in all three SDKs |
| [Hook parity](reference/parity.md) | `spec/hooks.yaml` — all 51 hooks in all three SDKs |
| [Permissions](3-reference/permissions.md) | written: each permission, what it grants, how to write a reason |
| [Config fields](3-reference/config-fields.md) | written: settings UI, `[config]`, and the TTS/STT field hooks |
| [Wake word plugins](wakeword-plugins.md) | written: Voice integration, plugin settings and audio call contract |
| [Web search plugins](web-search-plugins.md) | written: a search provider for the assistant's `web_search` tool — the `WebSearch` contract, refusal codes, where the key lives |
| [Image provider plugins](image-provider-plugins.md) | written: pictures for the assistant's `generate_image` tool — the `ImageGenerate` contract, refusal codes, which models edit (in no Astra release yet) |
| [Native widget plugins](native-widget-plugins.md) | written: widgets on Astra's taskbar and island — the `[[native_widgets]]` manifest, the vocabulary and its limits, clicks and the wheel |
| [Localisation](3-reference/localisation.md) | written: `locales/<code>.json`, the `$key` marker, and where the English gate fires |

Normative specifications, for someone implementing a verifier or a registry
rather than a plugin: [bundle v2](spec/bundle-v2.md) ·
[registry index](spec/registry-index.md) · [permissions](spec/permissions.md).

## Languages

English is authoritative. Six translations sit beside it, each a file-for-file
mirror of these pages — same files, same headings, same order:

[Deutsch](../de/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [Русский](../ru/README.md) · [Українська](../uk/README.md) · [简体中文](../zh/README.md)

CI checks the shape of a translation: that it has exactly the pages `docs/en` has,
that every link in it resolves, and that every code sample in it still runs —
identical samples are executed once and reported as `identical to` the English
original, so one that drifted in translation is re-run on its own merits. CI cannot check that a sentence still means what the English
sentence meant. So English wins on any disagreement, every translated page says
so at the top, and a correction to any of them is welcome.

## Two things the whole of this documentation is careful about

**Plugins are not sandboxed.** A plugin is a native process running as you, with
your files and your network. Signatures answer *who published these bytes*;
permissions answer *what the daemon will do when the plugin asks*. Neither
answers what the process can do to your machine. See
[the security model](1-orientation/security.md).

**The trust chain is anchored end to end.** The root keys exist and match on both sides, and the
root-signed `trust.json` that delegates to an index-signing key exists too — it
verifies under `astra-root-2026a` and names the one reusable-workflow commit the
registry will accept in a build attestation. Since 2026-09-20 the catalogue
clients are served is signed with that key; the copies committed on the
registry's `main`, `registry/v1/index.json` and `revocations.json`, carry
`"signatures": []` by design, and no client reads them. The withdrawal list
Pages serves is signed too, so revocation is enforced. This is written down in
[`spec/registry-index.md` §0.1](spec/registry-index.md) and repeated wherever it
matters, rather than being quietly implied away.
