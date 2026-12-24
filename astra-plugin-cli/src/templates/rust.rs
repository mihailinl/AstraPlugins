//! Rust plugin project templates.
//!
//! # The bar
//!
//! §3.1 of the production plan: **one dependency, about twelve lines.** That is
//! not a slogan, it is the acceptance test — `astra-plugin new p` writes a
//! `Cargo.toml` with a single `[dependencies]` entry and a `main.rs` of twelve
//! non-blank lines, and it builds.
//!
//! Everything the scaffold needs and does not name itself comes through
//! `astra_plugin_sdk::prelude` — `tokio`, `serde`, `serde_json`, `anyhow`,
//! `async_trait`, `schemars`. The macros expand to `::astra_plugin_sdk::…`
//! paths, so nothing here compiles by accident off a dependency the author
//! could delete.
//!
//! # Why `#[astra::plugin]` and not a hand-written trait impl
//!
//! The old scaffold wrote `impl PluginCapability` directly, with a `list_tools`
//! that returned a hand-typed JSON Schema string next to a `call_tool` that
//! matched on the tool name. Two places to edit for one change, and the schema
//! could disagree with what the handler actually parsed with nothing to notice.
//! `#[tool]` derives the schema from the argument type, so they cannot.

/// The scaffolded `Cargo.toml`. One dependency.
pub fn generate_cargo_toml(name: &str) -> String {
    let crate_name = name.replace('-', "_");
    format!(
        r#"[package]
name = "{crate_name}"
version = "0.1.0"
edition = "2024"

[dependencies]
# One dependency, on purpose. The SDK re-exports everything the generated code
# names — tokio, serde, serde_json, anyhow, async-trait, schemars — and
# `#[astra::plugin]` expands to `::astra_plugin_sdk::…` paths, so adding those
# crates back here changes nothing and removing this line breaks everything.
#
# 0.6 is the first release whose HostClient attaches `x-session-token`; 0.5 and
# earlier get `unauthenticated` from the daemon on every host call, so do not
# relax this bound.
astra-plugin-sdk = "0.7"

# Taking structured tool arguments? Mark the argument struct `#[astra::args]`:
#
#   #[astra::args]
#   struct Roll {{
#       /// How many dice to roll
#       #[serde(default)]
#       count: u32,
#   }}
#
#   #[tool] async fn roll(&self, a: Roll) -> Result<String, ToolError> {{ .. }}
#
# It is `#[derive(Deserialize, JsonSchema)]` pointed at the SDK's copies of both
# crates, and the doc comments become the schema the model reads. Settings get
# `#[astra::config]`, which is the same plus `#[serde(default)]` — the daemon's
# first config payload to a freshly installed plugin is `{{}}`.
#
# Writing `#[derive(Deserialize)]` here instead does not work and says so: serde's
# derive needs `serde` in the crate graph, which is the one line this file exists
# not to have. Adding serde yourself is still supported — do that and
# `use serde::Deserialize;` shadows the prelude's name.
#
# Developing against an unreleased SDK? Swap the line above for one of these.
# The branch is `master` — AstraPlugins has no `main`, and cargo's error for a
# branch that does not exist on the remote reads like the repository moved:
#   astra-plugin-sdk = {{ git = "https://github.com/mihailinl/AstraPlugins", branch = "master" }}
#   astra-plugin-sdk = {{ path = "../AstraPlugins/astra-plugin-sdk" }}
"#
    )
}

/// One generated member of the plugin's `impl` block, plus the manifest
/// capability that the SDK will infer from it.
///
/// The pairing is the point: `DeclaredCapabilities::CAPS` is derived from the
/// hooks that are really present, so a scaffold cannot declare a capability its
/// code does not serve — which is exactly the drift `astra-plugin check`
/// compares a built binary against `plugin.toml` to catch.
struct Member {
    code: String,
    /// The capability `#[astra::plugin]` infers from this member.
    implies: Option<&'static str>,
}

impl Member {
    fn new(implies: Option<&'static str>, code: &str) -> Self {
        Self {
            code: code.to_string(),
            implies,
        }
    }
}

/// The scaffolded `src/main.rs`.
pub fn generate_main_rs(name: &str, capabilities: &[&str]) -> String {
    let struct_name = name
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().to_string() + c.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join("");

    let mut members: Vec<Member> = Vec::new();

    if capabilities.contains(&"tools") {
        members.push(Member::new(
            Some("tools"),
            // The doc comment is the tool's description — the sentence the model
            // reads to decide whether to call it — so it is one line here and
            // the scaffold is exactly §3.1's twelve.
            r#"    /// Say hello. Describe when to use the tool, not how it works.
    #[tool]
    async fn hello(&self) -> Result<String, ToolError> {
        Ok("Hello from the plugin!".into())
    }"#,
        ));
    }

    if capabilities.contains(&"actions") {
        members.push(Member::new(
            Some("actions"),
            r#"    /// Run this action from a command. Shown in the command editor.
    ///
    /// DECLARED plane: the label is a key and the DAEMON resolves it, per
    /// request, in whatever language the user is running. `#[action]` takes a
    /// string literal, so the `$` is written out rather than built with
    /// `i18n::key(..)` — same string either way. It must exist in
    /// `locales/en.json` or the editor shows the key; `astra-plugin check`
    /// says so before a user ever sees it.
    ///
    /// `icon` is the glyph it wears there. Give it a `viewBox` and paint with
    /// `currentColor`, with no width or height — Astra sizes and tints it.
    /// Drop the argument and the step falls back to a generic plugin mark.
    #[action(label = "$action.do_something.label", icon = "<svg viewBox='0 0 24 24'><path d='M13 2 4 14h6l-1 8 9-12h-6z' fill='none' stroke='currentColor' stroke-width='2' stroke-linejoin='round'/></svg>")]
    async fn do_something(&self, ctx: &PluginContext) -> Result<String, ActionError> {
        ctx.host().log_info("do_something ran").await?;
        // RUNTIME plane, unlike the label above: the plugin produces this
        // string, so the plugin translates it — here, now, with a count no
        // daemon can know.
        let n = 1;
        Ok(ctx.i18n().tn("msg.done", n, &[("n", &n.to_string())]))
    }"#,
        ));
    }

    if capabilities.contains(&"triggers") {
        members.push(Member::new(
            Some("triggers"),
            r#"    /// The trigger types a user can attach a command to. Fire one with
    /// `ctx.host().fire_trigger("something_happened", payload_json)`; check
    /// `ctx.active_triggers().contains(..)` first if the payload is costly.
    #[hook]
    async fn trigger_types(&self) -> Vec<TriggerTypeDef> {
        vec![TriggerTypeDef {
            r#type: "something_happened".into(),
            // DECLARED plane, resolved by the daemon. `key` just writes the
            // `$`; the key has to be in `locales/en.json`.
            label: key("trigger.something_happened.label"),
            // The glyph it wears in the command editor: a `viewBox` and
            // `currentColor`, no width or height — Astra sizes and tints it.
            icon_svg: "<svg viewBox='0 0 24 24'><circle cx='12' cy='12' r='3' fill='currentColor'/><path d='M6 6a8.5 8.5 0 0 0 0 12M18 18a8.5 8.5 0 0 0 0-12' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round'/></svg>".into(),
            ..Default::default()
        }]
    }"#,
        ));
    }

    if capabilities.contains(&"tts") {
        members.push(Member::new(
            Some("tts"),
            r#"    #[hook]
    async fn tts_voices(&self) -> Vec<VoiceInfo> {
        vec![VoiceInfo::new("default", "Default Voice")]
    }

    /// Synthesize one utterance. Implement `tts_synthesize_stream` instead if
    /// your engine can emit audio before it has finished — the SDK's default
    /// already forwards streaming calls here as a single chunk.
    ///
    /// This placeholder returns 200 ms of silence at 16 kHz, f32-LE PCM: real
    /// audio in the format the daemon plays, so the plugin passes
    /// `astra-plugin test` and can be heard (as nothing) from the first run.
    /// Replace the body; keep the shape.
    #[hook]
    async fn tts_synthesize(
        &self,
        ctx: &PluginContext,
        req: TtsRequest,
    ) -> anyhow::Result<AudioData> {
        let sample_rate = 16_000;
        let samples = sample_rate / 5; // 200 ms
        let _ = ctx
            .host()
            .log_warn(&format!("TTS placeholder: silence instead of {:?}", req.text))
            .await;
        Ok(AudioData {
            data: vec![0u8; samples as usize * 4],
            format: "pcm".into(),
            sample_rate,
            duration_ms: 200,
        })
    }"#,
        ));
    }

    // `--template stt-streaming` asks for the streaming hook instead of the
    // unary one. Same capability — there is only one STT capability — but the
    // hook an author starts from decides whether their plugin can ever emit a
    // partial result, and bolting `stt_transcribe_stream` onto a finished
    // unary implementation is the retrofit people get subtly wrong.
    if capabilities.contains(&crate::commands::create::STREAMING_MARKER) {
        members.push(Member::new(
            Some("stt"),
            r#"    #[hook]
    async fn stt_languages(&self) -> Vec<String> {
        vec!["en".into()]
    }

    /// Transcribe while the audio is still arriving. `audio` yields f32-LE PCM
    /// chunks; send `SttEvent::partial`s as you get them and one
    /// `SttEvent::transcript` before returning. A closed channel is
    /// end-of-utterance.
    ///
    /// The channel holds `astra_plugin_sdk::limits::STT_AUDIO_CHANNEL_CAPACITY`
    /// chunks — the daemon dumps its whole wake-word pre-roll into it at once,
    /// so read in a loop and never block on anything slow between reads.
    #[hook]
    async fn stt_transcribe_stream(
        &self,
        _ctx: &PluginContext,
        mut audio: tokio::sync::mpsc::Receiver<Vec<u8>>,
        events: tokio::sync::mpsc::Sender<SttEvent>,
        _sample_rate: u32,
        _options: SttOptions,
    ) -> anyhow::Result<()> {
        let mut samples = 0usize;
        while let Some(chunk) = audio.recv().await {
            samples += chunk.len() / 4;
        }
        let _ = events
            .send(SttEvent::transcript(format!("heard {samples} samples")))
            .await;
        Ok(())
    }"#,
        ));
    } else if capabilities.contains(&"stt") {
        members.push(Member::new(
            Some("stt"),
            r#"    #[hook]
    async fn stt_languages(&self) -> Vec<String> {
        vec!["en".into()]
    }

    /// Transcribe one complete utterance: `audio` is f32-LE PCM. Implement
    /// `stt_transcribe_stream` instead to emit partials while audio flows —
    /// `astra-plugin new --template stt-streaming` starts you there.
    ///
    /// This placeholder describes what it was handed rather than failing: an
    /// utterance that produces no `SttEvent` is a microphone that appears to
    /// work and never yields text, which is the least diagnosable way for an
    /// STT plugin to be broken. Replace the body; keep the one event.
    #[hook]
    async fn stt_transcribe(
        &self,
        _ctx: &PluginContext,
        audio: &[u8],
        sample_rate: u32,
        _options: &SttOptions,
    ) -> anyhow::Result<SttEvent> {
        let samples = audio.len() / 4; // f32-LE
        Ok(SttEvent::transcript(format!(
            "[placeholder] {samples} samples @ {sample_rate} Hz"
        )))
    }"#,
        ));
    }

    if capabilities.contains(&"ai_provider") {
        members.push(Member::new(
            Some("ai_provider"),
            r#"    /// The models Astra's model picker offers, and the default one. The model
    /// the person picks arrives on `req.model` ("" = the default). A model's
    /// hints say how it wants to be driven: `demo-vision` reads pictures, so
    /// Astra sends the conversation's images to it on `message.images`; it can
    /// write up to 16k tokens in one reply, and the person picks one of three
    /// reasoning levels for it. Only a daemon built with `plugin-provider-slots`
    /// reads hints.
    #[hook]
    async fn ai_models(&self) -> (Vec<AiModelInfo>, String) {
        (
            vec![
                AiModelInfo::new("demo-1", "Demo Model"),
                AiModelInfo::new("demo-vision", "Demo Vision").with_hints(
                    AiModelHints::new()
                        .accepts_images()
                        .with_context_window(128_000)
                        .with_max_output_tokens(16_384)
                        .with_reasoning_efforts(&[
                            AiReasoningEffort::Low,
                            AiReasoningEffort::Medium,
                            AiReasoningEffort::High,
                        ]),
                ),
            ],
            "demo-1".into(),
        )
    }

    /// Stream one completion. Send chunks as they arrive; returning `Ok` ends
    /// the turn and the SDK appends the `Done` chunk for you.
    #[hook]
    async fn ai_complete(
        &self,
        _ctx: &PluginContext,
        _req: AiRequest,
        chunks: tokio::sync::mpsc::Sender<AiChunk>,
    ) -> anyhow::Result<()> {
        // TODO: stream from your model instead. `req.max_tokens` is 0 when the
        // person set no limit (see the hook below): leave `max_tokens` out of
        // the upstream request then, never send 0.
        chunks.send(AiChunk::text("Hello from the plugin!")).await?;
        Ok(())
    }

    /// This plugin reads `req.max_tokens == 0` as "use the provider's default
    /// limit" and never sends 0 upstream, so Astra sends 0 when the person set
    /// no limit, instead of 4096. Keep it only while `ai_complete` does.
    #[hook]
    fn ai_max_tokens_zero_is_default(&self) -> bool {
        true
    }"#,
        ));
    }

    if capabilities.contains(&"web_search") {
        members.push(Member::new(
            Some("web_search"),
            r#"    /// Answer one web search for the assistant's `web_search` tool. A
    /// refusal you mean (missing key, spent allowance, rate limit) is an
    /// answer, as below; `Err` reports the plugin as broken. Keep the API key
    /// in `[config]` — the user sets it on the Plugins page.
    #[hook]
    async fn web_search(
        &self,
        _ctx: &PluginContext,
        _req: WebSearchRequest,
    ) -> anyhow::Result<WebSearchResponse> {
        // Call your search API with `req.query` and return at most
        // `req.count` hits:
        //   Ok(WebSearchResponse::hits(rows.into_iter().map(|r| {
        //       WebSearchHit::new(r.title, r.url).with_snippet(r.text)
        //   })))
        Ok(WebSearchResponse::refuse(
            WebSearchErrorCode::NotConfigured,
            "this search provider is a scaffold: implement web_search",
        ))
    }"#,
        ));
    }

    if capabilities.contains(&"image_provider") {
        members.push(Member::new(
            Some("image_provider"),
            r#"    /// Draw ONE picture for the assistant's `generate_image` tool. A refusal
    /// you mean (missing key, spent allowance, a declined prompt) is an answer,
    /// as below: `Refused` ends the call, any other code lets Astra try the
    /// person's own image provider. `Err` reports the plugin as broken. Keep
    /// the API key in `[config]` — the user sets it on the Plugins page.
    #[hook]
    async fn image_generate(
        &self,
        _ctx: &PluginContext,
        _req: ImageRequest,
    ) -> anyhow::Result<ImageResponse> {
        // Call your image API with `req.prompt` (and `req.aspect_ratio`,
        // `req.model`) and return the PNG, JPEG or WEBP bytes:
        //   Ok(ImageResponse::drawn(png_bytes))
        Ok(ImageResponse::refuse(
            ImageErrorCode::NotConfigured,
            "this image provider is a scaffold: implement image_generate",
        ))
    }

    /// The image models Astra's picker offers, and the default one. Optional,
    /// but without it Astra never sends a picture to edit: only a model marked
    /// `.accepts_input_images()` receives the ones the person attached, on
    /// `req.input_images`.
    #[hook]
    async fn image_models(
        &self,
        _ctx: &PluginContext,
    ) -> anyhow::Result<(Vec<ImageModelInfo>, String)> {
        Ok((
            vec![ImageModelInfo::new("demo-image", "Demo Image")],
            "demo-image".into(),
        ))
    }"#,
        ));
    }

    if capabilities.contains(&"music_provider") {
        members.push(Member::new(
            Some("music_provider"),
            r#"    /// What this plugin reports. Publish the WHOLE set of services and
    /// sessions whenever it changes:
    /// `self.music_publisher().unwrap().publish(services, sessions)`.
    #[hook]
    fn music_publisher(&self) -> Option<MusicPublisher> {
        static PUBLISHER: std::sync::OnceLock<MusicPublisher> = std::sync::OnceLock::new();
        Some(PUBLISHER.get_or_init(MusicPublisher::new).clone())
    }

    /// Carry out `req.action` on `req.session_key`. A refusal you mean is an
    /// answer, as below; any other `Err` reports the plugin as broken.
    #[hook]
    async fn music_control(
        &self,
        _ctx: &PluginContext,
        _req: MusicControlRequest,
    ) -> anyhow::Result<()> {
        Err(MusicRefusal::new(
            MusicErrorCode::NotConfigured,
            "this music provider is a scaffold: implement music_control",
        )
        .into())
    }"#,
        ));
    }

    if capabilities.contains(&"native_widgets") {
        members.push(Member::new(
            Some("native_widgets"),
            r##"    /// The widgets this plugin draws on Astra's taskbar — `[[native_widgets]]` in
    /// plugin.toml lists them. Publish the WHOLE set whenever anything in it changes.
    #[hook]
    fn native_widgets(&self) -> Option<NativeWidgetPublisher> {
        static PUBLISHER: std::sync::OnceLock<NativeWidgetPublisher> = std::sync::OnceLock::new();
        Some(
            PUBLISHER
                .get_or_init(|| {
                    let publisher = NativeWidgetPublisher::new();
                    publisher.publish([Self::timer(false)]);
                    publisher
                })
                .clone(),
        )
    }

    /// A click on the timer (`on_click("toggle")`): start or stop it, and draw it again.
    #[hook]
    async fn native_widget_action(
        &self,
        _ctx: &PluginContext,
        action: WidgetAction,
    ) -> anyhow::Result<()> {
        use std::sync::atomic::{AtomicBool, Ordering};
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if action.widget_id == "timer" && action.action == "toggle" {
            let running = !RUNNING.fetch_xor(true, Ordering::SeqCst);
            if let Some(widgets) = self.native_widgets() {
                widgets.publish([Self::timer(running)]);
            }
        }
        Ok(())
    }

    /// The timer's trees: GPUI's names, drawn by Astra. A `progress` with a rate runs on
    /// by itself, so nothing is sent while it counts.
    fn timer(running: bool) -> Widget {
        use astra_plugin_sdk::native_widget::*;
        const MINUTES: f32 = 25.0;
        // The round button starts and stops the timer; a click anywhere else on the bar opens
        // the flyout (`flyout` is Astra's own action). The innermost element takes a click.
        let button = div()
            .flex()
            .items_center()
            .justify_center()
            .size(28.0)
            .flex_none()
            .rounded_full()
            .bg("#ffffff33")
            .hover(|s| s.bg("#ffffff59"))
            .on_click("toggle")
            .child(
                icon(if running { "media-pause" } else { "media-play" })
                    .size(14.0)
                    .text_color("#ffffff"),
            );
        let bar = div()
            .flex()
            .items_center()
            .gap(10.0)
            .px(10.0)
            .size_full()
            .bg(linear_gradient(120.0, "#ff7a59", "#f2416b"))
            .hover(|s| s.opacity(0.92))
            .on_click("flyout")
            .child(button)
            .child(
                div()
                    .flex_col()
                    .gap(4.0)
                    .flex_1()
                    .child(text("Focus").text_size(13.0).font_weight(600).text_color("#ffffff"))
                    .child(
                        progress(1.0)
                            .per_second(if running { -1.0 / (MINUTES * 60.0) } else { 0.0 })
                            .fill("#ffffff")
                            .bg("#ffffff40")
                            .h(3.0)
                            .w_full()
                            .rounded_full(),
                    ),
            );
        let flyout = div()
            .flex_col()
            .gap(12.0)
            .p(16.0)
            .h(160.0)
            .child(text("Focus timer").text_size(16.0).font_weight(600))
            .child(clock("%H:%M").text_size(32.0).font_mono())
            .child(text("The round button on the bar starts and stops it.").text_color("ink_muted"));
        Widget::new("timer").bar_m(bar).flyout(flyout)
    }"##,
        ));
    }

    if capabilities.contains(&crate::commands::create::DESKTOP_WIDGET_MARKER) {
        members.push(Member::new(
            Some("ui_contributions"),
            super::desktop_widget::RUST,
        ));
    } else if super::contributes_ui_page(capabilities) {
        members.push(Member::new(
            Some("ui_contributions"),
            r##"    /// The iframes this plugin puts in Astra's UI. `url` is served from the
    /// plugin's own `web/` directory.
    #[hook]
    async fn ui_contributions(&self) -> Vec<UiContribution> {
        // DECLARED plane, like every label Astra shows for a plugin: the
        // DAEMON resolves this key, per request, in the user's language.
        // `key` just writes the `$`; the key has to be in `locales/en.json`,
        // and it is one reason plugin.toml carries a `min_astra_version`.
        vec![UiContribution::page("main", key("ui.main.label"), "index.html")]
    }

    /// Called from that iframe by `astra.callBackend("ping", {})`. Push data back
    /// with `ctx.host().push_to_ui(..)`.
    #[ui_call]
    async fn ping(&self) -> Result<String, ToolError> {
        Ok(r#"{"ok":true}"#.into())
    }"##,
        ));
    }

    if capabilities.contains(&"event_handlers") {
        members.push(Member::new(
            Some("event_handlers"),
            r#"    /// Daemon events to subscribe to. Chat events do NOT arrive here — for
    /// those, implement `on_conversation_event` (the `client` capability).
    #[hook]
    fn subscribed_events(&self) -> Vec<String> {
        vec!["state_changed".into()]
    }

    #[hook]
    async fn on_event(&self, ctx: &PluginContext, event_type: &str, _payload_json: &str) {
        let _ = ctx.host().log_debug(&format!("event: {event_type}")).await;
    }"#,
        ));
    }

    if capabilities.contains(&"client") {
        members.push(Member::new(
            Some("client"),
            r#"    /// Ask the daemon for a client session, so `ctx.daemon()` is `Some`. That
    /// `DaemonClient` is deprecated (Astra refuses a plugin's token there):
    /// drive chat and speech through `ctx.host()`.
    #[hook]
    fn is_client(&self) -> bool {
        true
    }"#,
        ));
    }

    // A plugin with no capability at all still has to expose something, or
    // `#[astra::plugin]` refuses the block — correctly, since a plugin that
    // serves nothing is a bug and not a starting point.
    if members.is_empty() {
        members.push(Member::new(
            Some("tools"),
            r#"    /// Say hello. Replace this with the tool your plugin actually offers.
    #[tool]
    async fn hello(&self) -> Result<String, ToolError> {
        Ok("Hello from the plugin!".into())
    }"#,
        ));
    }

    // `capabilities = "…"` only when the manifest asks for something the
    // generated hooks do not imply — `dom_access`, say, which has no hook at
    // all. Spelling out a list that the macro would have inferred anyway is one
    // more thing that can rot.
    let inferred: std::collections::BTreeSet<&str> =
        members.iter().filter_map(|m| m.implies).collect();
    let requested: std::collections::BTreeSet<&str> =
        crate::commands::create::manifest_capabilities(capabilities)
            .into_iter()
            .collect();
    let plugin_attr = if requested.is_empty() || requested == inferred {
        "#[astra::plugin]".to_string()
    } else {
        format!(
            "#[astra::plugin(capabilities = \"{}\")]",
            requested.iter().copied().collect::<Vec<_>>().join(", ")
        )
    };

    let body = members
        .iter()
        .map(|m| m.code.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");

    let tests = generate_tests(&struct_name, &inferred);

    format!(
        r#"use astra_plugin_sdk::prelude::*;

#[derive(Default)]
struct {struct_name};

{plugin_attr}
impl {struct_name} {{
{body}
}}

astra::main!({struct_name}::default());

{tests}"#
    )
}

/// Where the plugin is separated from the test that proves it works.
///
/// `generate_main_rs` emits it, and the twelve-line assertion below counts only
/// what comes before it.
pub const TEST_MODULE_MARKER: &str = "#[cfg(test)]";

/// The one passing test every scaffold ships.
///
/// It is here — at the bottom of `main.rs`, not in `tests/` — for two reasons.
/// A binary crate has no library for an integration test to import, so a
/// `tests/` file would have to reach back in with `#[path = "../src/main.rs"]`
/// and the scaffold would be teaching that trick on line one. And a unit test
/// module sees the plugin's private items, which is what an author's second
/// test is going to want.
///
/// One dependency still: `Harness` and `json!` both arrive through
/// `astra-plugin-sdk`, so `[dev-dependencies]` stays empty.
fn generate_tests(struct_name: &str, inferred: &std::collections::BTreeSet<&str>) -> String {
    // Every scaffold can assert that it starts and is healthy. A scaffold with
    // a tool can assert what the tool answered, which is the assertion an
    // author will actually edit.
    let tool_assertion = if inferred.contains("tools") {
        r#"
        let answer = h.call_tool("hello", json!({})).await.expect("the tool answered");
        assert_eq!(answer, "Hello from the plugin!");
"#
    } else {
        ""
    };

    format!(
        r#"{TEST_MODULE_MARKER}
mod tests {{
    use super::*;
    use astra_plugin_sdk::testing::Harness;

    /// `cargo test`. The harness runs the hooks in process against a recording
    /// host: no daemon, no socket, no Astra installed.
    ///
    /// `h.host().fired_triggers()` / `.logs()` / `.variables()` say what the
    /// plugin told Astra; `h.host().deny("fire_trigger")` stages the refusal a
    /// user's `[permissions]` would produce. For the wire — registration, the
    /// session token, streaming audio — there is
    /// `astra_plugin_sdk::testing::WireHarness`.
    #[tokio::test]
    async fn it_starts_and_answers() {{
        let h = Harness::new({struct_name}::default())
            .with_config(json!({{}}))
            .start()
            .await
            .expect("the plugin started");
{tool_assertion}
        assert!(h.health().await.0);
    }}
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn non_blank(s: &str) -> usize {
        s.lines().filter(|l| !l.trim().is_empty()).count()
    }

    /// §3.1's acceptance bar, as an assertion rather than a hope.
    ///
    /// Twelve lines is not a round number someone liked: it is one `use`, a
    /// two-line struct, a four-line `impl` shell, a three-line handler, its
    /// description, and `astra::main!`. Nothing in that list can be removed
    /// without removing something the plugin *is*.
    #[test]
    fn the_default_scaffold_is_about_twelve_lines() {
        let main_rs = generate_main_rs("dice-roller", &["tools"]);
        // The plugin, not the test module under it — §3.1's bar is about how
        // much a plugin is, and a test is not part of the answer.
        let plugin = main_rs
            .split(TEST_MODULE_MARKER)
            .next()
            .expect("the plugin comes first");
        let n = non_blank(plugin);
        assert_eq!(
            n, 12,
            "the minimum viable plugin drifted to {n} non-blank lines:\n{plugin}"
        );
    }

    /// 5.6: every scaffold ships one passing test, and it is a test that can
    /// fail — it calls the tool and asserts what came back, rather than
    /// asserting that the struct can be constructed.
    #[test]
    fn the_default_scaffold_ships_a_test_that_calls_the_tool() {
        let main_rs = generate_main_rs("dice-roller", &["tools"]);
        assert!(main_rs.contains(TEST_MODULE_MARKER), "{main_rs}");
        assert!(main_rs.contains("#[tokio::test]"), "{main_rs}");
        assert!(
            main_rs.contains("Harness::new(DiceRoller::default())"),
            "{main_rs}"
        );
        assert!(
            main_rs.contains(r#"h.call_tool("hello", json!({})).await"#),
            "the scaffolded test has to exercise the scaffolded tool:\n{main_rs}"
        );
    }

    /// A scaffold with no tool still ships a test — it starts the plugin, which
    /// is the assertion that catches a broken `on_start`.
    #[test]
    fn a_scaffold_without_tools_still_ships_a_test() {
        let main_rs = generate_main_rs("speaker", &["tts"]);
        assert!(main_rs.contains("#[tokio::test]"), "{main_rs}");
        assert!(
            !main_rs.contains("call_tool"),
            "a tts scaffold has no `hello` tool to call:\n{main_rs}"
        );
        assert!(main_rs.contains("h.health().await.0"), "{main_rs}");
    }

    /// One dependency. The whole macro layer exists to make this true, so a
    /// second `[dependencies]` line is a regression, not a convenience.
    #[test]
    fn the_default_scaffold_has_exactly_one_dependency() {
        let toml = generate_cargo_toml("dice-roller");
        let deps: Vec<&str> = toml
            .lines()
            .skip_while(|l| l.trim() != "[dependencies]")
            .skip(1)
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#') && !t.starts_with('[')
            })
            .collect();
        assert_eq!(deps, ["astra-plugin-sdk = \"0.7\""], "{toml}");
    }

    /// The macro infers `tools` from `#[tool]`, so saying so again would be
    /// noise that can disagree with the code.
    #[test]
    fn an_inferable_capability_set_is_not_restated() {
        let main_rs = generate_main_rs("p", &["tools"]);
        assert!(main_rs.contains("\n#[astra::plugin]\n"), "{main_rs}");
    }

    /// …and one the hooks cannot imply is stated, because otherwise the binary
    /// would tell `astra-plugin check` something narrower than `plugin.toml`.
    #[test]
    fn a_capability_no_hook_implies_is_stated_explicitly() {
        let main_rs = generate_main_rs("p", &["tools", "dom_access"]);
        assert!(
            main_rs.contains(r#"#[astra::plugin(capabilities = "dom_access, tools")]"#),
            "{main_rs}"
        );
    }

    #[test]
    fn template_markers_never_become_binary_capabilities() {
        let main_rs = generate_main_rs("widget", &["desktop_widget", "ui_contributions"]);
        assert!(main_rs.contains("\n#[astra::plugin]\n"), "{main_rs}");
        assert!(!main_rs.contains("capabilities ="), "{main_rs}");
        assert!(!main_rs.contains("desktop_widget"), "{main_rs}");
    }

    #[test]
    fn hyphens_become_a_camel_case_type_name() {
        assert!(generate_main_rs("dice-roller", &["tools"]).contains("struct DiceRoller;"));
        assert!(
            generate_main_rs("dice-roller", &["tools"])
                .contains("astra::main!(DiceRoller::default());")
        );
    }
}
