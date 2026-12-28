---
name: verify
description: Verify your own change in AstraPlugins end to end, without asking the owner. Use after editing an example plugin, an SDK, the CLI or a template, the protocol or spec, permissions, the UI Kit, a doc or a workflow in this repository, before you say it is done or open a PR; also to check that a change does not break other people's plugins.
---

# Verify your change

Rules live in `AGENTS.md` and `CONTRIBUTING.md`; this file says which check answers which change and what a pass looks like.
Take **every** section your diff touches. Commands run from the repo root unless a line says otherwise.

- **Exit 0 is not enough.** Several checks exit 0 having compared nothing. `SKIP`, `NOT VERIFIED`, `NOT CHECKED` or `CONFORMANCE UNVERIFIED` in the output means that part was not run: report it so (`CONTRIBUTING.md` → *Then, run the checks* says what each needs).
- **A named test passed** only if its line says `ok` and at least one test ran: a mistyped filter is green with 0.
- A check you could not run is reported as not run, with the reason. It is not a pass.
- **Red before your change too?** Run it on a clean `origin/master` and report both results. Do not hide it and do not call it yours.
- **Use the CLI of this tree**, `astra-plugin-cli/target/release/astra-plugin`; an installed one may be older and refuse a capability this tree knows. `astra-plugin` below means that binary.
- **Windows:** if `python3` is only the Store stub (exit 49), use `python` with `PYTHONUTF8=1`. `tools/check-doc-fences.py` fails rule C34b there on a clean tree (it compares `\` paths with `/` ones): take that rule from CI. `tools/test_plugin_release_plan.py` fails in `ScriptBundleNativeFiles` when `bash` is the WSL stub: take that test from CI too.

## Every change

- The eight root checks in `AGENTS.md` §5. Pass: each exits 0, and you read what it skipped. `check-python-stubs.py` exit 2 means it could not run, not drift.
- A generated file changed: its source and generator are in the table in the same section. Pass: the generator's check is clean, and source and output are in one commit.
- A bug fix has a behavioural test, seen red on the old code once.

## Plugin (`examples/<name>`)

1. `astra-plugin check examples/<name> --strict`. Pass: exit 0. An example with no release workflow of its own exits 1 on one known warning, `release-bad-apple.yml: … does not point at this plugin`: then pass is that line and no other `WARN` or `ERROR`.
2. `astra-plugin test examples/<name>`. Pass: exit 0 and `OK: N hook(s) exercised, M check(s) passed.` It needs no Astra; `[warn]` and `[----]` lines are optional hooks that did not answer, so explain each.
3. Its own tests, where it has them. Rust: `cargo test --manifest-path examples/<name>/Cargo.toml`. Python: `python -m pytest tests -q` in its folder. TypeScript: `bunx tsc --noEmit`, `bun run build`, `bun run test` in its folder. `doom` and `bad-apple` pages: `node --test examples/doom/tests/*.test.mjs examples/bad-apple/tests/*.test.mjs`.
4. Strings or `locales/`: `astra-plugin locale check --path examples/<name>`. Manifest or README: `python3 tools/check-example-pages.py`. Pass: exit 0.
5. Behaviour that only a real Astra shows: `astra-plugin dev examples/<name>`, then `astra-plugin logs <id>`. No test Astra available: "not checked in Astra".

## SDK (`astra-plugin-sdk*`, `astra-plugin-macros`)

1. Rust, for the SDK and for `astra-plugin-macros`: `cargo test --manifest-path <crate>/Cargo.toml --all-targets`, the same with `--doc`, `cargo clippy --manifest-path <crate>/Cargo.toml --all-targets`. SDK only: `cargo build --manifest-path astra-plugin-sdk/Cargo.toml --no-default-features`.
2. Python, in `astra-plugin-sdk-python`: `python -m pytest tests -v`. TypeScript, in `astra-plugin-sdk-ts`: `bun install --frozen-lockfile`, `bun run test` (it also builds and runs the type tests).
3. The three SDKs agree: `python3 tools/parity/check.py`. For rule R7 save `astra-plugin test examples/<name> --report _conformance/<name>.json` and pass it: `python3 tools/parity/check.py --rules R7 --report _conformance/<name>.json`. Pass: no `CONFORMANCE UNVERIFIED`.

**Other people's plugins still work.** They were written against the released SDK and nobody will edit them for you.

- Existing tests and examples pass **unedited**. Had to change one to make it build or pass: that is a break, whatever the diff looks like.
- Rust examples use this tree's SDK by path. Python and TypeScript ones take the published package: install yours first (`pip install -e astra-plugin-sdk-python`; for TypeScript the `overrides` step in `ci.yml`, not committed), or you tested the old SDK.
- Read `git diff origin/master -- <sdk>` for public names, signatures, defaults and error types removed or changed. No tool here compares the public API, so say that you read it.
- A break takes a minor, a deprecation first and a `BREAKING` entry in that SDK's `CHANGELOG.md`: `docs/en/versioning.md`. `MIN_SUPPORTED_DAEMON_PROTOCOL` raised cuts off older Astras: also a break.

## Permissions, capabilities, protocol, spec

- A new or changed id, `spec/hooks.yaml`, `spec/limits.yaml` or `proto/plugin.proto`: is there an issue (`AGENTS.md` §6)? No issue: stop and open one.
- A plugin asks for a permission: point at the call that uses it, and the `reason` says what the user gets (`docs/en/3-reference/permissions.md` → *Writing a reason*). Nothing calls it: remove it. Then *Plugin*, steps 1 and 2.
- The CLI's half: `cargo test --manifest-path astra-plugin-cli/Cargo.toml permission`, then the same with `capabilit`. Pass: `ok`, more than 0 tests.
- The daemon's half: `python3 tools/parity/check.py --rules R5,R6 --astra-dir <Astra>/astra-rs`. Without an Astra checkout both rules are skipped: "not compared with the daemon".

## CLI and templates

- `cargo test --locked --manifest-path astra-plugin-cli/Cargo.toml --all-targets`, then `cargo build --release --manifest-path astra-plugin-cli/Cargo.toml` and `python3 tools/docgen/gen.py --check`. Pass: exit 0, no `STALE`. Version and changelog: `CONTRIBUTING.md` → *Changing the CLI*.
- A template: `astra-plugin new <name> --lang <lang> --template <template> --output <new folder>`, then *Plugin*, steps 1 and 2, on the result.

## UI (plugin page, panel, widget, UI Kit)

- Kit: `node tools/sync-ui-kit.mjs --check`, `node tools/gen-ui-docs.mjs --check`, `bun test tools/ui-kit.test.mjs`, `node --test tools/desktop-widget.test.mjs`. Pass: exit 0.
- Look at it in a running Astra, by the list in `docs/ui-authoring.md` → *Inspect the running result*. Pass: a screenshot of each state you changed, opened by you, nothing cut off or unreadable. No screenshot: "look not checked".

## Docs, workflows, release

- Docs: `python3 docs/tools/linkcheck.py` (`0 broken`), `python3 docs/tools/mirror.py` (`mirror: ok`), `python3 docs/tools/doctest.py --strict` for samples (it builds them). Every path, flag and test name you wrote exists: search for each.
- Workflows: the `actionlint` job in CI. Release files or versions: `python3 tools/check-publication-state.py --tree-only`, `python3 tools/test_plugin_release_plan.py`, `python3 tools/check-crates-publish.py` (dry runs only). Pass: exit 0.
- **Verifying never releases.** Pushing a tag such as `sdk-v*`, `cli-v*` or `<plugin>-v*` is the release, and a registry upload cannot be taken back. For a plugin, `astra-plugin publish <path> --dry-run` is as far as a check goes.

## When Nikita has to look

- **Yes, once, after everything above is green:** a visible change to a plugin's page, panel or widget (send the before / after screenshots with one question); any release; a new or wider permission, sign-in, keys or signing, a break for existing plugins (another agent reviews first, then one question).
- **No:** fixes a test proves, refactors, additions that break nobody, docs, tools, tests. Decide, and report what you ran and what it printed.
