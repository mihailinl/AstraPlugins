# astra-plugin-sdk (Rust)

Write a plugin for Astra in Rust. One dependency, fifteen lines.

Repository: <https://github.com/mihailinl/AstraPlugins>

## Installing

```toml
[dependencies]
astra-plugin-sdk = "0.7"
```

or `cargo add astra-plugin-sdk`. That is also what `astra-plugin new` writes.

**Take 0.6 or newer, and mean the 0.6.** The daemon rejects every host RPC but
`Register` without an `x-session-token`, and 0.6.0 is the first release whose
`HostClient` attaches one: a 0.5.0 plugin starts, answers inbound hooks, and
gets `unauthenticated` on every `log`, `fire_trigger` and `set_variable` it
attempts. 0.5.0 also predates `#[astra::plugin]` and does not have the API below
at all.

`edition = "2024"`, so Rust 1.85 or newer.

To build against this repository instead — to try an unreleased change, or to
bisect one — point the dependency at a checkout:

```toml
astra-plugin-sdk = { path = "../AstraPlugins/astra-plugin-sdk" }
```

### Why one dependency

`tokio`, `serde_json`, `anyhow`, `async_trait` and `schemars` all arrive through
`astra_plugin_sdk::prelude`, and every path the macros expand to is
`::astra_plugin_sdk::…`. `serde`'s derives are the one thing a re-export
**cannot** supply — `serde_derive` emits `extern crate serde as _serde`, which
resolves in the extern prelude and nowhere else. That is what `#[astra::args]`
and `#[astra::config]` are for. Adding `serde` to your own `Cargo.toml` still
works and shadows the prelude's names.

## The smallest working plugin

```rust
use astra_plugin_sdk::prelude::*;

#[derive(Default)]
struct MyPlugin;

#[astra::plugin]
impl MyPlugin {
    /// Say hello. Describe when to use the tool, not how it works.
    #[tool]
    async fn hello(&self) -> Result<String, ToolError> {
        Ok("Hello from the plugin!".into())
    }
}

astra::main!(MyPlugin::default());
```

The doc comment is the tool's description — the sentence the model reads to
decide whether to call it. `#[astra::plugin]` reads the `#[tool]`, `#[action]`,
`#[ui_call]` and `#[hook]` members and derives both the trait impl and the
capability set, so your `plugin.toml` and your code cannot claim different
things; `astra-plugin check` compares the built binary against the manifest to
prove it.

`astra-plugin new my-plugin` writes this file, a `plugin.toml`, and the test
below. Verified: `cargo test` on a fresh scaffold passes.

## Structured arguments

```rust
#[astra::args]
struct Roll {
    /// How many dice to roll
    #[serde(default)]
    count: u32,
    /// How many sides each die has
    sides: u32,
}

#[derive(Default)]
struct DiceRoller;

#[astra::plugin]
impl DiceRoller {
    /// Roll dice. Use for any request that involves dice or random numbers.
    #[tool]
    async fn roll(&self, args: Roll) -> Result<String, ToolError> {
        Ok(format!("{} d{}", args.count, args.sides))
    }
}
```

`#[astra::args]` is `#[derive(Deserialize, JsonSchema)]` aimed at the SDK's own
copies of both crates. The doc comments become the schema the model reads. A
field without `#[serde(default)]` is required.

Settings use `#[astra::config]` — the same, plus `#[serde(default)]` on the
struct, because the daemon's first config payload to a freshly installed plugin
is `{}`.

## Config

`PluginCapability::Config` is a required associated type. `#[astra::plugin]`
fills in `type Config = NoConfig;` when you declare no config type; `NoConfig`
deserializes from anything and keeps nothing, so a user who adds keys to a
plugin that reads none does not break it.

## Talking back to Astra

Handlers can take `ctx: &PluginContext`:

```rust
#[tool]
async fn roll(&self, ctx: &PluginContext, args: Roll) -> Result<String, ToolError> {
    ctx.host().log_info("rolling").await?;
    ctx.host().fire_trigger("on_roll_value", r#"{"value":20}"#).await?;
    Ok("20".into())
}
```

`ctx.host()` is `&Arc<dyn Host>` — the outbound RPCs every plugin may attempt.
`ctx.daemon()` is `Option<&Arc<dyn Daemon>>`, `Some` only for a plugin whose
`is_client()` returns `true`.

> **`ctx.daemon()` does not reach anything yet.** The daemon registers every
> plugin as `ClientType::PluginClient` and its auth interceptor rejects that
> identity on any gRPC path outside `/astra.PluginHostService/`, so all seven
> daemon services answer `permission_denied` — `client = true` plugins included.
> `Host::send_chat_message` is the only working way to drive an AI turn. The
> daemon-side half of this is unbuilt; the SDK surface is here first.
> `DaemonClient` is `#[deprecated]` since 0.7.5 for this reason; `Host::speak`
> (permission `speak`) is how a plugin talks in Astra's voice, and
> `Host::get_user_identity` (permission `read_user_identity`) is who is using it.
> `Host::request_settings_change` (permission `request_settings_change`) asks the
> person to change one of Astra's settings on a card they answer — never write
> Astra's `settings.json` yourself. `Host::propose_command` (permission
> `propose_commands`) offers the person a command to keep, from Astra's Workshop
> sheet — split an exported `.astra` file with `commands_from_astra_file`.

**Every one of those calls is default-deny.** A manifest with no `[permissions]`
section may call `Register`, `PluginLog`, `GetPluginSelfConfig` and
`GetDaemonInfo`, and nothing else. `fire_trigger` needs

```toml
[permissions]
fire_trigger = { reason = "Fires the on_roll_value trigger so your commands can react to what you rolled" }
```

and the `reason` is what the user reads on the install consent sheet. A refused
call comes back as `ToolError` with code `UNAUTHORIZED` and one sentence — not
as `Internal`, and not as tonic's `Display` — so the AI loop stops retrying a
call that can never succeed. This is the first failure most authors meet.

## Errors

`ToolError` / `ActionError` carry one of eight codes shared with the Python and
TypeScript SDKs: `BAD_ARGUMENTS`, `NOT_FOUND`, `NOT_CONFIGURED`, `UNAUTHORIZED`,
`RATE_LIMITED`, `UNAVAILABLE`, `TIMEOUT`, `INTERNAL`. A failure stays **in-band**
(`success: false`) rather than becoming a gRPC status, because the assistant has
to read it. `ToolError::not_configured("api_key")` is what turns "the tool
failed" into a link to the exact settings field.

## Testing

Two levels, both in `astra_plugin_sdk::testing`, so `[dev-dependencies]` stays
empty:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use astra_plugin_sdk::testing::Harness;

    #[tokio::test]
    async fn it_starts_and_answers() {
        let h = Harness::new(MyPlugin::default())
            .with_config(json!({}))
            .start()
            .await
            .expect("the plugin started");

        let answer = h.call_tool("hello", json!({})).await.expect("the tool answered");
        assert_eq!(answer, "Hello from the plugin!");

        assert!(h.health().await.0);
    }
}
```

- **`Harness`** — level 1. In process, no daemon, no socket. `h.host().logs()`,
  `.fired_triggers()`, `.variables()` say what the plugin told Astra;
  `h.host().deny("fire_trigger")` stages the refusal a user's `[permissions]`
  would produce.
- **`WireHarness`** / **`MockDaemon`** — level 2. A real gRPC server, a real
  `Register` handshake, a real session token, real protobuf encoding. The only
  place a descriptor mismatch or the auth interceptor can be checked at all.
  `MockDaemon::unauthenticated_calls()` lists every host RPC that arrived
  without a valid token; `astra-plugin test` asserts that list is empty over a
  real plugin process.

The block above is the generated scaffold's own test, verbatim, and it passes.

## What this SDK does not do

- **No isolation.** Your plugin is a native process with the user's full
  privileges. Permissions constrain what the *daemon* will do for you; nothing
  constrains what your process does to the machine.
- `TtsSynthesizeStream` is bound here and **no daemon call site exists** — it is
  a hook the daemon does not yet call. It is listed under "Findings" in the
  generated hook-parity page, which `tools/parity` renders from
  [`spec/hooks.yaml`](../spec/hooks.yaml).
- An AI provider's model list (`ai_models`, with `AiModelInfo::with_hints` and
  `ai_provider_hints`) is what Astra's model picker offers. Hints change only
  Astra's turns on that model, and only in a daemon built with
  `plugin-provider-slots`; a model that says `accepts_images` is sent up to
  20 MiB of pictures, which this SDK's capability server accepts (it receives
  up to 64 MiB). Since 0.7.7 a model can also state its output cap
  (`AiModelHints::with_max_output_tokens`) and the reasoning levels it offers
  (`with_reasoning_efforts`), and a plugin can opt in to `max_tokens` 0 with
  the `ai_max_tokens_zero_is_default()` hook: a request for which the person
  set no limit then carries `0`, "your provider's default", which `ai_complete`
  must leave out of the upstream request, instead of 4096. The SDK never opts
  in for you, and no Astra release reads these three yet.
- A tool marked `#[tool(wants_attachments)]` (or
  `ToolDef::with_attachments(true)`) reads the pictures the person attached
  with `ctx.attachments()` — but no Astra release sends them yet: only a daemon
  built with `plugin-provider-slots` does, and only to a plugin granted the
  high-risk `receive_attachments` permission. Everywhere else the slice is
  empty.
- An image provider (`image_provider`) implements `image_generate` — one
  picture per call, `ImageResponse::drawn(bytes)` or
  `ImageResponse::refuse(ImageErrorCode::…, message)` — and optionally
  `image_models`; no Astra release asks yet, only a daemon built with
  `plugin-provider-slots` does. Guide: `docs/en/image-provider-plugins.md`.

## Upgrading from 0.5

`astra_plugin_sdk::compat` is the 0.5 surface — the trait, `ToolResult` /
`ActionResult` / `UiCallResult`, and `HostClient` / `DaemonClient` as
`Arc<dyn Host>` / `Arc<dyn Daemon>` — forwarded onto the 0.6 trait by a blanket
impl. Changing one import line, `prelude::*` → `compat::*`, builds an 0.5 plugin
against 0.6. It is removed in 0.8.

Full list, in the order the compiler reports it:
the 0.6 migration guide under [`docs/en/`](../docs/en/README.md). Everything breaking
is in [`CHANGELOG.md`](CHANGELOG.md).

## License

**MPL-2.0** — see [LICENSE](LICENSE).

Using this crate does not affect your plugin's licence. MPL is file-level
copyleft: modify one of these files and that file's source must be published;
everything else you write stays yours, proprietary if you want. It is MPL
rather than LGPL precisely so static linking carries no relinking obligation.

Attribution: see [NOTICE](NOTICE). Nothing is required beyond keeping the
headers in the source files.

Copyright (C) 2026 Minice — https://minice.ai
