// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

//! HostClient — plugin-side gRPC client for calling the Astra daemon.
//!
//! Registration is a two-step handshake and the types enforce it:
//!
//! ```text
//! HostClient::connect_bootstrap()  ->  BootstrapHostClient   (Register only)
//!         .register(..)            ->  HostClient            (session token attached)
//! ```
//!
//! [`BootstrapHostClient`] exposes nothing but `register`, and `register`
//! consumes it — so an un-upgraded, tokenless client can never reach
//! `fire_trigger` / `log` / `get_config` / `set_variable` / `push_to_ui`.
//! Every one of those is `unauthenticated` without the token
//! (`astra-daemon/src/server/auth_interceptor.rs`).
//!
//! Every method takes `&self` and clones its tonic client for the call. tonic
//! clients are `Clone` for exactly this reason — the clone shares one HTTP/2
//! connection and costs an `Arc` bump — so there is no `Mutex` on this path and
//! two concurrent handlers do not serialise behind each other. That mutex, and
//! the `try_lock` that gave up on it, is what 0.6 deletes.

use std::time::Duration;

use anyhow::{Context, Result};
use tokio_stream::StreamExt;
use tonic::transport::Channel;

use crate::auth::{AuthChannel, SessionInterceptor};
use crate::context::{ChatStream, Host};
use crate::proto;
use crate::proto::plugin_host_service_client::PluginHostServiceClient;

/// A host RPC that came back a failure, as an error that still knows what it
/// was.
///
/// What stood here was `.context("FireTrigger RPC failed")?`, and it was doing
/// two bad things at once. It put **tonic's own `Display`** into the message —
/// `status: PermissionDenied, message: "…", details: [], metadata:
/// MetadataMap { headers: {} }` — and that string is what an AI loop reads out
/// of a failed tool call and what the user is shown. And because a plugin
/// writes `ctx.host().fire_trigger(..).await?` inside a handler, the anyhow
/// error is converted straight to a [`ToolError`](crate::ToolError): a daemon
/// `PERMISSION_DENIED` arrived as `Internal`, so the loop was told to retry a
/// call that can never succeed.
///
/// Converting here keeps both halves right. The kind survives — `?` in a
/// handler recovers it, because `From<anyhow::Error>` downcasts through
/// `.context(..)` — and the human string is one sentence:
///
/// ```text
/// FireTrigger failed: UNAUTHORIZED: plugin 'dice-roller' has no `fire_trigger` grant
/// ```
///
/// This matters most for the failure every author meets first: `[permissions]`
/// is default-deny, so the first host RPC you call and did not declare is
/// denied by the daemon.
fn rpc_failed(rpc: &'static str, status: tonic::Status) -> anyhow::Error {
    anyhow::Error::new(crate::ToolError::from(status)).context(format!("{rpc} failed"))
}

/// Pre-registration client. Can call exactly one RPC: `Register`, the daemon's
/// only auth-exempt path. `register` consumes it and hands back an
/// authenticated [`HostClient`].
pub struct BootstrapHostClient {
    channel: Channel,
    plugin_id: String,
}

impl BootstrapHostClient {
    /// Register this plugin with the daemon and upgrade to an authenticated
    /// client.
    ///
    /// Returns the authenticated [`HostClient`] together with the raw response
    /// (config, language, `client_session_token` for `DaemonClient`).
    ///
    /// `max_tokens_zero_is_default` is the plugin author's own answer
    /// ([`PluginCapability::ai_max_tokens_zero_is_default`](crate::PluginCapability::ai_max_tokens_zero_is_default)),
    /// never this SDK's.
    pub(crate) async fn register(
        self,
        port: u16,
        capabilities: Vec<String>,
        auth_token: String,
        max_tokens_zero_is_default: bool,
    ) -> Result<(HostClient, proto::PluginRegisterResponse)> {
        let mut bootstrap = PluginHostServiceClient::new(self.channel.clone());

        let resp = bootstrap
            .register(proto::PluginRegisterRequest {
                plugin_id: self.plugin_id.clone(),
                port: port as u32,
                capabilities,
                auth_token,
                // Reported only by the vox sidecar, which is not built on this
                // SDK; "" is "not reported" and the daemon ignores it.
                gpu_tier: String::new(),
                protocol_version: crate::protocol::PROTOCOL_VERSION,
                sdk_name: crate::protocol::SDK_NAME.to_string(),
                sdk_version: crate::protocol::SDK_VERSION.to_string(),
                // The daemon sends `max_tokens` 0 ("your provider's default") only to
                // a plugin that says it reads it so; any other keeps getting 4096.
                // Only the author can say it: the request reaches their own code.
                max_tokens_zero_is_default,
            })
            .await
            .map_err(|s| rpc_failed("Register", s))?
            .into_inner();

        // The protocol verdict comes BEFORE the generic refusal below: "your
        // plugin is too old for this Astra" is a different problem from "the
        // daemon said no", it has a different fix, and it gets its own exit code
        // (`EXIT_PROTOCOL_INCOMPATIBLE`) rather than being flattened into a
        // sentence the author has to interpret.
        crate::protocol::evaluate(&resp)?;

        if !resp.success {
            anyhow::bail!("Registration rejected by daemon: {}", resp.error);
        }

        // SECURITY: fail closed. The daemon issues a session token to EVERY
        // plugin (host_service.rs, SECURITY(B1)) because every host RPC except
        // Register is gated on it. No token means no host call would ever
        // succeed, so stop here with a legible error instead of registering and
        // then failing `unauthenticated` on the first log line.
        if resp.client_session_token.is_empty() {
            anyhow::bail!(
                "Daemon issued no session token at registration — every host RPC would be \
                 rejected as unauthenticated. The daemon is too old for this SDK."
            );
        }

        let client = PluginHostServiceClient::with_interceptor(
            self.channel,
            SessionInterceptor::new(resp.client_session_token.clone()),
        );

        Ok((
            HostClient {
                client,
                plugin_id: self.plugin_id,
            },
            resp,
        ))
    }
}

/// Authenticated client for calling daemon services from a plugin.
///
/// Only obtainable from [`BootstrapHostClient::register`], so holding one is
/// proof that registration succeeded and the session token is attached.
#[derive(Clone)]
pub struct HostClient {
    client: PluginHostServiceClient<AuthChannel>,
    plugin_id: String,
}

impl HostClient {
    /// Open the pre-registration channel to the daemon.
    pub(crate) async fn connect_bootstrap(
        daemon_addr: &str,
        plugin_id: String,
    ) -> Result<BootstrapHostClient> {
        let channel = Channel::from_shared(format!("http://{daemon_addr}"))?
            .connect_timeout(Duration::from_secs(5))
            .connect()
            .await
            .context("Failed to connect to daemon")?;

        Ok(BootstrapHostClient { channel, plugin_id })
    }

    /// Fire a trigger (for trigger plugins). Permission: `fire_trigger`.
    ///
    /// A plugin fires only its own triggers: a bare name means this plugin's `plugin__<id>__<name>`, and a built-in type (`text`, `hotkey`, `reminder`, `calendar_event`, `schedule`, `random_result`) or another plugin's `plugin__<other>__…` name is refused by the daemon.
    pub async fn fire_trigger(&self, trigger_type: &str, payload_json: &str) -> Result<()> {
        self.fire_trigger_caused_by(trigger_type, payload_json, None)
            .await
    }

    /// [`fire_trigger`](Self::fire_trigger), carrying the lease for the daemon
    /// call this fire came out of. Permission: `fire_trigger`.
    ///
    /// **This is the transport, and it is deliberately the only place the lease
    /// is read.** Both other ways to fire — `PluginContext::host()` and a host
    /// cloned into a task — funnel through here, so putting the read anywhere
    /// higher would leave one of them unstamped.
    ///
    /// The lease travels as gRPC call metadata rather than in the request body,
    /// because `payload_json`'s keys are injected verbatim as workflow variables
    /// daemon-side: a reserved key would show up as `{__astra_cause}` in the
    /// user's own variable picker.
    ///
    /// Absent is a legal, safe answer — the daemon files an unattributed fire as
    /// a root event — so nothing here fails the call to preserve the cause. An
    /// empty or unencodable lease is dropped rather than sent, which degrades to
    /// exactly the same place a plugin built before leases existed lands in.
    pub async fn fire_trigger_caused_by(
        &self,
        trigger_type: &str,
        payload_json: &str,
        cause: Option<&str>,
    ) -> Result<()> {
        let mut request = tonic::Request::new(proto::PluginFireTriggerRequest {
            trigger_type: trigger_type.into(),
            payload_json: payload_json.into(),
        });
        if let Some(cause) = cause.filter(|c| !c.is_empty()) {
            match cause.parse::<tonic::metadata::MetadataValue<tonic::metadata::Ascii>>() {
                Ok(value) => {
                    request.metadata_mut().insert(crate::wire::X_ASTRA_CAUSE, value);
                }
                // The daemon minted this string, so an unencodable one is a
                // daemon bug and worth saying so. It is still not worth failing
                // the fire over: the trigger is the plugin's actual work and it
                // arrives, merely unattributed.
                Err(_) => tracing::warn!(
                    "daemon issued an invocation lease that is not a valid HTTP header value; \
                     firing `{trigger_type}` as a root event"
                ),
            }
        }
        self.client
            .clone()
            .fire_trigger(request)
            .await
            .map_err(|s| rpc_failed("FireTrigger", s))?;
        Ok(())
    }

    /// Log a message to the daemon's log buffer. Permission: none.
    pub async fn log(&self, level: &str, message: &str) -> Result<()> {
        self.client
            .clone()
            .plugin_log(proto::PluginLogRequest {
                plugin_id: self.plugin_id.clone(),
                level: level.into(),
                message: message.into(),
            })
            .await
            .map_err(|s| rpc_failed("PluginLog", s))?;
        Ok(())
    }

    /// Get this plugin's current config from the daemon. Permission: none.
    pub async fn get_config(&self) -> Result<String> {
        let resp = self
            .client
            .clone()
            .get_plugin_self_config(proto::PluginSelfIdRequest {
                plugin_id: self.plugin_id.clone(),
            })
            .await
            .map_err(|s| rpc_failed("GetPluginSelfConfig", s))?;
        Ok(resp.into_inner().config_json)
    }

    /// Get daemon info (version, state, port, language, core state).
    /// Permission: none.
    ///
    /// `state` is the daemon process and is always `"running"`; the voice
    /// core's state is `core_state` — empty unless the plugin is granted
    /// `state_changed` in its `subscribe_events` types, and empty while Astra
    /// is locked. From Astra 0.2.9; on 0.2.8 the field is absent and reads as
    /// `""`. See [`Host::get_daemon_info`](crate::Host::get_daemon_info).
    pub async fn get_daemon_info(&self) -> Result<proto::PluginDaemonInfoResponse> {
        let resp = self
            .client
            .clone()
            .get_daemon_info(proto::Empty {})
            .await
            .map_err(|s| rpc_failed("GetDaemonInfo", s))?;
        Ok(resp.into_inner())
    }

    /// The user's chat provider, model and endpoint — never a key.
    /// Permission: `read_ai_settings`.
    ///
    /// What a plugin that calls the user's model needs, so it never reads
    /// Astra's own files for it. An Astra older than this RPC answers
    /// `UNIMPLEMENTED`.
    pub async fn get_ai_settings(&self) -> Result<proto::PluginAiSettings> {
        let resp = self
            .client
            .clone()
            .get_ai_settings(proto::GetAiSettingsRequest {})
            .await
            .map_err(|s| rpc_failed("GetAiSettings", s))?;
        Ok(resp.into_inner())
    }

    /// Say `text` aloud in Astra's voice and wait until it has been said.
    /// Permission: `speak` (high-risk).
    ///
    /// See [`Host::speak`] for the three outcomes and what the `error` of a
    /// `NotSpoken` answer means. The daemon is the authority on the limits: at
    /// most [`limits::SPEAK_TEXT_MAX_CHARS`](crate::limits::SPEAK_TEXT_MAX_CHARS)
    /// characters, refused (never cut), and a speaking-time budget whose
    /// refusal carries `retry_after_ms`. This client checks neither, so it can
    /// never disagree with the Astra it talks to.
    ///
    /// An `Err` is the gates, not the speech: no `speak` grant, an account
    /// that does not open Astra, or an Astra older than this RPC
    /// (`UNIMPLEMENTED`).
    pub async fn speak(&self, text: &str) -> Result<proto::PluginSpeakResponse> {
        let resp = self
            .client
            .clone()
            .speak(proto::PluginSpeakRequest {
                text: text.to_string(),
            })
            .await
            .map_err(|s| rpc_failed("Speak", s))?;
        Ok(resp.into_inner())
    }

    /// Stop everything this plugin asked to be said, sounding and queued.
    /// Permission: `speak`. Never touches anything else Astra is saying.
    pub async fn stop_speaking(&self) -> Result<()> {
        self.client
            .clone()
            .stop_speaking(proto::Empty {})
            .await
            .map_err(|s| rpc_failed("StopSpeaking", s))?;
        Ok(())
    }

    /// Pseudonyms for this installation and the signed-in account, made for
    /// this plugin alone. Permission: `read_user_identity`.
    ///
    /// See [`Host::get_user_identity`]. An Astra older than this RPC answers
    /// `UNIMPLEMENTED`.
    pub async fn get_user_identity(&self) -> Result<proto::PluginUserIdentity> {
        let resp = self
            .client
            .clone()
            .get_user_identity(proto::Empty {})
            .await
            .map_err(|s| rpc_failed("GetUserIdentity", s))?;
        Ok(resp.into_inner())
    }

    /// Ask the person to change some of Astra's settings, on a card they
    /// answer, and wait for what became of it. Permission:
    /// `request_settings_change`.
    ///
    /// See [`Host::request_settings_change`] for the five outcomes and the
    /// words a `Refused` answer's `code` carries. The daemon is the authority
    /// on the limits — at most
    /// [`limits::SETTINGS_CHANGE_MAX_CHANGES`](crate::limits::SETTINGS_CHANGE_MAX_CHANGES)
    /// changes, each path once, and a reason of at most
    /// [`limits::SETTINGS_CHANGE_REASON_MAX_CHARS`](crate::limits::SETTINGS_CHANGE_REASON_MAX_CHARS)
    /// characters, refused (never cut) — so this client checks none of them.
    ///
    /// No deadline: the call lasts until the person answers (Astra's card has
    /// no timeout), and a deadline here would cut a request the person was
    /// still reading.
    ///
    /// An `Err` is the gates, not the answer: no `request_settings_change`
    /// grant, an account that does not open Astra, or an Astra older than
    /// this RPC (`UNIMPLEMENTED`).
    pub async fn request_settings_change(
        &self,
        changes: &[proto::PluginSettingChange],
        reason: &str,
    ) -> Result<proto::PluginSettingsChangeResponse> {
        let resp = self
            .client
            .clone()
            .request_settings_change(proto::PluginSettingsChangeRequest {
                changes: changes.to_vec(),
                reason: reason.to_string(),
            })
            .await
            .map_err(|s| rpc_failed("RequestSettingsChange", s))?;
        Ok(resp.into_inner())
    }

    /// Offer the person one command to keep, on a card they answer, and wait
    /// for what became of it. Permission: `propose_commands` (high-risk).
    ///
    /// See [`Host::propose_command`] for the five outcomes and the words a
    /// `Refused` answer's `code` carries. The daemon is the authority on the
    /// limits — a key of 1 to 64 plain characters, at most
    /// [`limits::PROPOSE_COMMAND_MAX_BYTES`](crate::limits::PROPOSE_COMMAND_MAX_BYTES)
    /// bytes of JSON, and a reason of at most
    /// [`limits::PROPOSE_COMMAND_REASON_MAX_CHARS`](crate::limits::PROPOSE_COMMAND_REASON_MAX_CHARS)
    /// characters, refused (never cut) — so this client checks none of them.
    ///
    /// No deadline: the call lasts until the person answers (Astra's card has
    /// no timeout) or a newer offer from this plugin replaces it, and a
    /// deadline here would cut an offer the person was still reading.
    ///
    /// An `Err` is the gates, not the answer: no `propose_commands` grant, an
    /// account that does not open Astra, or an Astra older than this RPC
    /// (`UNIMPLEMENTED`).
    pub async fn propose_command(
        &self,
        key: &str,
        command_json: &str,
        reason: &str,
    ) -> Result<proto::PluginProposeCommandResponse> {
        let resp = self
            .client
            .clone()
            .propose_command(proto::PluginProposeCommandRequest {
                key: key.to_string(),
                command_json: command_json.to_string(),
                reason: reason.to_string(),
            })
            .await
            .map_err(|s| rpc_failed("ProposeCommand", s))?;
        Ok(resp.into_inner())
    }

    /// Subscribe to daemon events. Permission: `subscribe_events`.
    ///
    /// **From Astra 0.2.9; on 0.2.8 the stream starts silent — wait for
    /// events.** From 0.2.9 the stream opens with a snapshot, not with silence: first
    /// `lock_state_changed` (`locked`, `passcode_set`), then `state_changed`
    /// with `previous == current` — the voice core's state now, which is not a
    /// transition. Both pass the filters a live event passes (the granted
    /// `types`, `event_types`, the lock filter), so while Astra is locked only
    /// the lock event arrives. Every call, a reconnect included, opens this way.
    ///
    /// `exclude_source_id` — if non-empty, ChatMessageSync events from this
    /// source are filtered out server-side.
    pub async fn subscribe_events(
        &self,
        event_types: Vec<String>,
        exclude_source_id: String,
    ) -> Result<tonic::Streaming<proto::PluginEventMsg>> {
        let resp = self
            .client
            .clone()
            .subscribe_events(proto::PluginEventFilter {
                plugin_id: self.plugin_id.clone(),
                event_types,
                exclude_source_id,
            })
            .await
            .map_err(|s| rpc_failed("SubscribeEvents", s))?;
        Ok(resp.into_inner())
    }

    /// Set a variable in the daemon's variable context.
    /// Permission: `set_variable`.
    pub async fn set_variable(&self, name: &str, value: &str, scope: &str) -> Result<()> {
        self.client
            .clone()
            .set_variable(proto::PluginSetVariableRequest {
                plugin_id: self.plugin_id.clone(),
                name: name.into(),
                value: value.into(),
                scope: scope.into(),
            })
            .await
            .map_err(|s| rpc_failed("SetVariable", s))?;
        Ok(())
    }

    /// Get the plugin ID.
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    // ── Logging convenience ──

    /// Log an info message to the daemon.
    pub async fn log_info(&self, msg: &str) -> Result<()> {
        self.log("info", msg).await
    }

    /// Log a warning message to the daemon.
    pub async fn log_warn(&self, msg: &str) -> Result<()> {
        self.log("warn", msg).await
    }

    /// Log an error message to the daemon.
    pub async fn log_error(&self, msg: &str) -> Result<()> {
        self.log("error", msg).await
    }

    /// Push a message to this plugin's UI iframes. Permission: `push_to_ui`.
    pub async fn push_to_ui(&self, event: &str, payload_json: &str) -> Result<()> {
        self.client
            .clone()
            .push_to_ui(proto::PluginUiPushRequest {
                plugin_id: self.plugin_id.clone(),
                event: event.to_string(),
                payload_json: payload_json.to_string(),
            })
            .await
            .map_err(|s| rpc_failed("PushToUi", s))?;
        Ok(())
    }

    /// Send a chat message as this plugin and stream the assistant's reply.
    /// Permission: `send_chat_message`.
    ///
    /// This is the only working chat path for a plugin. The SDK's
    /// [`DaemonClient`](crate::DaemonClient) route through `ChatService` needs a
    /// *client* session, which the daemon grants only to plugins that declared
    /// the `client` capability; this rpc is on `PluginHostService`, which every
    /// plugin's session token is scoped to. Before 0.6 no SDK bound it in any
    /// language, so `client` was a capability nobody could implement.
    ///
    /// # `conversation_id`
    ///
    /// Where the message lands. Pass the EMPTY STRING and it goes to this plugin's
    /// own durable thread: one thread per plugin, kept across calls, so a series of
    /// messages reads as one conversation. That is the right choice for almost every
    /// plugin, and it is what you get by default.
    ///
    /// Pass an id ONLY to answer inside a conversation you were told about in this
    /// same exchange — `PluginChatChunk.conversation_id`, on the chunks of a reply you
    /// are streaming right now. Do NOT store one and send it back later. Threads
    /// rotate and are pruned, so a stored id eventually names a conversation that is
    /// gone, and what happens then depends on the age of the daemon the user is
    /// running: older builds accept it silently and write the exchange where nobody
    /// can see it, newer ones refuse it. Neither is something a plugin can recover
    /// from. Leave it empty and let the daemon place the message.
    ///
    /// There is deliberately no way to ask which conversation the user is looking at.
    pub async fn send_chat_message(
        &self,
        text: &str,
        conversation_id: &str,
        voice_enabled: bool,
    ) -> Result<tonic::Streaming<proto::PluginChatChunk>> {
        let resp = self
            .client
            .clone()
            .send_chat_message(proto::PluginChatRequest {
                text: text.to_string(),
                source_id: self.plugin_id.clone(),
                conversation_id: conversation_id.to_string(),
                voice_enabled,
            })
            .await
            .map_err(|s| rpc_failed("SendChatMessage", s))?;
        Ok(resp.into_inner())
    }

    /// Contribute colours, wallpaper and a shader to the active Astra theme.
    /// Permission: `set_theme_contribution`.
    ///
    /// High-risk by design — it repaints the whole application — so the daemon
    /// refuses it below Tier 1 trust. `plugin_id` is filled in for you.
    pub async fn set_theme_contribution(
        &self,
        theme: proto::PluginThemeContribution,
    ) -> Result<()> {
        self.client
            .clone()
            .set_theme_contribution(proto::PluginThemeContribution {
                plugin_id: self.plugin_id.clone(),
                ..theme
            })
            .await
            .map_err(|s| rpc_failed("SetThemeContribution", s))?;
        Ok(())
    }
}

/// The concrete [`Host`]. Every method forwards to the inherent one above, so
/// the trait adds a vtable hop and nothing else — and a test can substitute a
/// recording fake for the whole surface.
#[async_trait::async_trait]
impl Host for HostClient {
    fn plugin_id(&self) -> &str {
        HostClient::plugin_id(self)
    }

    async fn fire_trigger(&self, trigger_type: &str, payload_json: &str) -> Result<()> {
        HostClient::fire_trigger(self, trigger_type, payload_json).await
    }

    async fn fire_trigger_caused_by(
        &self,
        trigger_type: &str,
        payload_json: &str,
        cause: Option<&str>,
    ) -> Result<()> {
        HostClient::fire_trigger_caused_by(self, trigger_type, payload_json, cause).await
    }

    async fn log(&self, level: &str, message: &str) -> Result<()> {
        HostClient::log(self, level, message).await
    }

    async fn get_config(&self) -> Result<String> {
        HostClient::get_config(self).await
    }

    async fn get_daemon_info(&self) -> Result<proto::PluginDaemonInfoResponse> {
        HostClient::get_daemon_info(self).await
    }

    async fn get_ai_settings(&self) -> Result<proto::PluginAiSettings> {
        HostClient::get_ai_settings(self).await
    }

    async fn speak(&self, text: &str) -> Result<proto::PluginSpeakResponse> {
        HostClient::speak(self, text).await
    }

    async fn stop_speaking(&self) -> Result<()> {
        HostClient::stop_speaking(self).await
    }

    async fn get_user_identity(&self) -> Result<proto::PluginUserIdentity> {
        HostClient::get_user_identity(self).await
    }

    async fn request_settings_change(
        &self,
        changes: &[proto::PluginSettingChange],
        reason: &str,
    ) -> Result<proto::PluginSettingsChangeResponse> {
        HostClient::request_settings_change(self, changes, reason).await
    }

    async fn propose_command(
        &self,
        key: &str,
        command_json: &str,
        reason: &str,
    ) -> Result<proto::PluginProposeCommandResponse> {
        HostClient::propose_command(self, key, command_json, reason).await
    }

    async fn set_variable(&self, name: &str, value: &str, scope: &str) -> Result<()> {
        HostClient::set_variable(self, name, value, scope).await
    }

    async fn push_to_ui(&self, event: &str, payload_json: &str) -> Result<()> {
        HostClient::push_to_ui(self, event, payload_json).await
    }

    async fn send_chat_message(
        &self,
        text: &str,
        conversation_id: &str,
        voice_enabled: bool,
    ) -> Result<ChatStream> {
        let stream = HostClient::send_chat_message(self, text, conversation_id, voice_enabled).await?;
        Ok(Box::pin(stream.map(|r| r.map_err(anyhow::Error::from))))
    }

    async fn set_theme_contribution(&self, theme: proto::PluginThemeContribution) -> Result<()> {
        HostClient::set_theme_contribution(self, theme).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use crate::proto;
    use crate::proto::plugin_host_service_server::{
        PluginHostService, PluginHostServiceServer,
    };

    const TOKEN: &str = "test-session-token";

    /// A stand-in for the daemon that enforces the same rule
    /// `astra-daemon/src/server/auth_interceptor.rs` does: `Register` is exempt,
    /// every other host RPC needs `x-session-token`.
    #[derive(Default)]
    struct FakeDaemon {
        /// Token seen on the last non-Register call, for assertions.
        seen: Arc<Mutex<Option<String>>>,
        /// The protocol generation this fake daemon claims to speak, and the
        /// oldest it accepts. `(0, 0)` in `Default` stands for a daemon from
        /// before the handshake existed; `with_protocol` states them.
        protocol: (u32, u32),
        /// The Register request as it arrived, so a test can assert what the
        /// SDK actually put on the wire.
        registered: Arc<Mutex<Option<proto::PluginRegisterRequest>>>,
        /// Every `Speak` text as it arrived.
        spoken: Arc<Mutex<Vec<String>>>,
        /// What `Speak` answers; `None` = it was heard.
        speak_answer: Option<proto::PluginSpeakResponse>,
        /// Every `RequestSettingsChange` as it arrived.
        asked: Arc<Mutex<Vec<proto::PluginSettingsChangeRequest>>>,
        /// What `RequestSettingsChange` answers; `None` = applied.
        settings_answer: Option<proto::PluginSettingsChangeResponse>,
        /// Every `ProposeCommand` as it arrived.
        offered: Arc<Mutex<Vec<proto::PluginProposeCommandRequest>>>,
        /// What `ProposeCommand` answers; `None` = saved, switched on.
        offer_answer: Option<proto::PluginProposeCommandResponse>,
    }

    impl FakeDaemon {
        fn with_protocol(speaks: u32, floor: u32) -> Self {
            Self {
                protocol: (speaks, floor),
                ..Default::default()
            }
        }

        /// Bind on an OS-assigned loopback port and serve until the returned
        /// handle is aborted.
        async fn serve(self) -> (String, tokio::task::JoinHandle<()>, Arc<Mutex<Option<proto::PluginRegisterRequest>>>) {
            let registered = self.registered.clone();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let handle = tokio::spawn(async move {
                let _ = tonic::transport::Server::builder()
                    .add_service(PluginHostServiceServer::new(self))
                    .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
                    .await;
            });
            (addr, handle, registered)
        }
    }

    // `tonic::Status` is a large Err variant — same as every RPC method here.
    #[allow(clippy::result_large_err)]
    fn require_token<T>(req: &tonic::Request<T>, seen: &Mutex<Option<String>>) -> Result<(), tonic::Status> {
        let token = req
            .metadata()
            .get(crate::wire::SESSION_TOKEN_HEADER)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        *seen.lock().unwrap() = token.clone();
        match token {
            Some(t) if t == TOKEN => Ok(()),
            _ => Err(tonic::Status::unauthenticated("Missing session token")),
        }
    }

    #[tonic::async_trait]
    impl PluginHostService for FakeDaemon {
        async fn register(
            &self,
            req: tonic::Request<proto::PluginRegisterRequest>,
        ) -> Result<tonic::Response<proto::PluginRegisterResponse>, tonic::Status> {
            let req = req.into_inner();
            let declared = req.protocol_version;
            *self.registered.lock().unwrap() = Some(req);

            let (speaks, floor) = self.protocol;
            // The daemon's own rule (`host_service::check_protocol`), mirrored
            // here so the SDK is exercised against the answer a real daemon
            // gives — refusal included — and not against a hand-written one.
            if declared < floor {
                return Ok(tonic::Response::new(proto::PluginRegisterResponse {
                    success: false,
                    error: format!("Plugin speaks protocol {declared}; this daemon accepts {floor} or newer."),
                    daemon_version: "test".into(),
                    protocol_version: speaks,
                    min_supported_protocol: floor,
                    error_detail: Some(proto::PluginError {
                        code: proto::PluginErrorCode::PluginErrorProtocolTooOld as i32,
                        message: format!(
                            "Plugin speaks protocol {declared}; this daemon speaks {speaks} and \
                             accepts {floor} or newer."
                        ),
                        hint: format!(
                            "Rebuild the plugin against an Astra plugin SDK whose \
                             PROTOCOL_VERSION is at least {floor}, then reinstall it."
                        ),
                        ..Default::default()
                    }),
                    ..Default::default()
                }));
            }

            Ok(tonic::Response::new(proto::PluginRegisterResponse {
                success: true,
                error: String::new(),
                config_json: "{}".into(),
                daemon_version: "test".into(),
                client_session_token: TOKEN.into(),
                language: "en".into(),
                protocol_version: speaks,
                min_supported_protocol: floor,
                error_detail: None,
            }))
        }

        async fn plugin_log(
            &self,
            req: tonic::Request<proto::PluginLogRequest>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        async fn fire_trigger(
            &self,
            req: tonic::Request<proto::PluginFireTriggerRequest>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        async fn get_plugin_self_config(
            &self,
            req: tonic::Request<proto::PluginSelfIdRequest>,
        ) -> Result<tonic::Response<proto::PluginSelfConfigResponse>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::PluginSelfConfigResponse {
                config_json: "{}".into(),
            }))
        }

        async fn get_daemon_info(
            &self,
            req: tonic::Request<proto::Empty>,
        ) -> Result<tonic::Response<proto::PluginDaemonInfoResponse>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::PluginDaemonInfoResponse::default()))
        }

        async fn get_ai_settings(
            &self,
            req: tonic::Request<proto::GetAiSettingsRequest>,
        ) -> Result<tonic::Response<proto::PluginAiSettings>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::PluginAiSettings::default()))
        }

        async fn speak(
            &self,
            req: tonic::Request<proto::PluginSpeakRequest>,
        ) -> Result<tonic::Response<proto::PluginSpeakResponse>, tonic::Status> {
            require_token(&req, &self.seen)?;
            self.spoken.lock().unwrap().push(req.into_inner().text);
            Ok(tonic::Response::new(self.speak_answer.clone().unwrap_or(
                proto::PluginSpeakResponse {
                    outcome: proto::PluginSpeechOutcome::Spoken as i32,
                    error: None,
                },
            )))
        }

        async fn stop_speaking(
            &self,
            req: tonic::Request<proto::Empty>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        async fn get_user_identity(
            &self,
            req: tonic::Request<proto::Empty>,
        ) -> Result<tonic::Response<proto::PluginUserIdentity>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::PluginUserIdentity {
                install_id: "install-pseudonym".into(),
                signed_in: true,
                authorized: true,
                account_id: "account-pseudonym".into(),
            }))
        }

        async fn request_settings_change(
            &self,
            req: tonic::Request<proto::PluginSettingsChangeRequest>,
        ) -> Result<tonic::Response<proto::PluginSettingsChangeResponse>, tonic::Status> {
            require_token(&req, &self.seen)?;
            self.asked.lock().unwrap().push(req.into_inner());
            Ok(tonic::Response::new(
                self.settings_answer
                    .clone()
                    .unwrap_or(proto::PluginSettingsChangeResponse {
                        outcome: proto::PluginSettingsChangeOutcome::Applied as i32,
                        ..Default::default()
                    }),
            ))
        }

        async fn propose_command(
            &self,
            req: tonic::Request<proto::PluginProposeCommandRequest>,
        ) -> Result<tonic::Response<proto::PluginProposeCommandResponse>, tonic::Status> {
            require_token(&req, &self.seen)?;
            self.offered.lock().unwrap().push(req.into_inner());
            Ok(tonic::Response::new(self.offer_answer.clone().unwrap_or(
                proto::PluginProposeCommandResponse {
                    outcome: proto::PluginProposeCommandOutcome::Saved as i32,
                    enabled: true,
                    ..Default::default()
                },
            )))
        }

        async fn set_variable(
            &self,
            req: tonic::Request<proto::PluginSetVariableRequest>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        async fn set_theme_contribution(
            &self,
            req: tonic::Request<proto::PluginThemeContribution>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        async fn push_to_ui(
            &self,
            req: tonic::Request<proto::PluginUiPushRequest>,
        ) -> Result<tonic::Response<proto::Empty>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(proto::Empty {}))
        }

        type SubscribeEventsStream = std::pin::Pin<
            Box<dyn tokio_stream::Stream<Item = Result<proto::PluginEventMsg, tonic::Status>> + Send>,
        >;

        async fn subscribe_events(
            &self,
            req: tonic::Request<proto::PluginEventFilter>,
        ) -> Result<tonic::Response<Self::SubscribeEventsStream>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(Box::pin(tokio_stream::empty())))
        }

        type SendChatMessageStream = std::pin::Pin<
            Box<dyn tokio_stream::Stream<Item = Result<proto::PluginChatChunk, tonic::Status>> + Send>,
        >;

        async fn send_chat_message(
            &self,
            req: tonic::Request<proto::PluginChatRequest>,
        ) -> Result<tonic::Response<Self::SendChatMessageStream>, tonic::Status> {
            require_token(&req, &self.seen)?;
            Ok(tonic::Response::new(Box::pin(tokio_stream::empty())))
        }
    }

    /// The whole point of task 0.1: after `register`, host RPCs must carry the
    /// session token. Before the interceptor existed they came back
    /// `unauthenticated`.
    #[tokio::test]
    async fn host_rpcs_after_register_carry_the_session_token() {
        let seen = Arc::new(Mutex::new(None));
        let server = FakeDaemon {
            seen: seen.clone(),
            protocol: (
                crate::protocol::PROTOCOL_VERSION,
                crate::protocol::MIN_SUPPORTED_DAEMON_PROTOCOL,
            ),
            ..Default::default()
        };
        let (addr, handle, _) = server.serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        let (host, resp) = bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
            .expect("register");
        assert_eq!(resp.client_session_token, TOKEN);

        host.log("info", "hello").await.expect("PluginLog must be authenticated");
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));

        host.set_variable("k", "v", "session").await.expect("SetVariable");
        host.push_to_ui("ev", "{}").await.expect("PushToUi");
        host.get_config().await.expect("GetPluginSelfConfig");
        // Through the trait: HostClient's `impl Host` must override the
        // defaulted `get_ai_settings`, or this is the default's error.
        let as_host: &dyn crate::Host = &host;
        as_host
            .get_ai_settings()
            .await
            .expect("Host::get_ai_settings must reach GetAiSettings, not the default");

        // The same for the three defaulted speech and identity methods: each
        // must reach its RPC, carrying the token, through the trait.
        *seen.lock().unwrap() = None;
        let said = as_host
            .speak("hello")
            .await
            .expect("Host::speak must reach Speak, not the default");
        assert_eq!(said.outcome(), proto::PluginSpeechOutcome::Spoken);
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));
        *seen.lock().unwrap() = None;
        as_host
            .stop_speaking()
            .await
            .expect("Host::stop_speaking must reach StopSpeaking, not the default");
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));
        *seen.lock().unwrap() = None;
        let who = as_host
            .get_user_identity()
            .await
            .expect("Host::get_user_identity must reach GetUserIdentity, not the default");
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));
        assert_eq!(who.install_id, "install-pseudonym");
        assert!(who.signed_in && who.authorized);
        assert_eq!(who.account_id, "account-pseudonym");

        // And the defaulted settings request.
        *seen.lock().unwrap() = None;
        let asked = as_host
            .request_settings_change(&[proto::PluginSettingChange::new("ai.model", "m")], "why")
            .await
            .expect(
                "Host::request_settings_change must reach RequestSettingsChange, not the default",
            );
        assert_eq!(asked.outcome(), proto::PluginSettingsChangeOutcome::Applied);
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));

        // And the defaulted command offer.
        *seen.lock().unwrap() = None;
        let offered = as_host
            .propose_command("k", r#"{"name":"x"}"#, "why")
            .await
            .expect("Host::propose_command must reach ProposeCommand, not the default");
        assert_eq!(offered.outcome(), proto::PluginProposeCommandOutcome::Saved);
        assert!(offered.enabled);
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));

        handle.abort();
    }

    /// A `Refused` answer is an `Ok` that carries everything the daemon said —
    /// the code word, the setting it is about, and the `PluginError` with its
    /// `retry_after_ms` — and the request reaches the daemon exactly as
    /// written: the changes in order, each value as JSON, the reason whole.
    /// Nothing is checked or trimmed on the way: nine changes and a 200-
    /// character reason go out as they are, and the daemon's refusal of them
    /// is what the plugin reads.
    #[tokio::test]
    async fn a_refused_settings_request_carries_its_code_path_and_wait() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let server = FakeDaemon {
            asked: asked.clone(),
            settings_answer: Some(proto::PluginSettingsChangeResponse {
                outcome: proto::PluginSettingsChangeOutcome::Refused as i32,
                refused_path: "ai.model".into(),
                code: "rate_limited".into(),
                error: Some(proto::PluginError {
                    code: proto::PluginErrorCode::PluginErrorRateLimited as i32,
                    message: "this plugin asked too often".into(),
                    retry_after_ms: 90_000,
                    ..Default::default()
                }),
            }),
            ..Default::default()
        };
        let (addr, handle, _) = server.serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        let (host, _) = bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
            .expect("register");

        let changes: Vec<_> = (0..9)
            .map(|i| proto::PluginSettingChange::new(format!("path.{i}"), i))
            .chain([proto::PluginSettingChange::new("ai.model", "gpt-4.1")])
            .collect();
        let reason = "é".repeat(200);
        let answer = host
            .request_settings_change(&changes, &reason)
            .await
            .expect("an answer, not an Err");
        assert_eq!(
            answer.outcome(),
            proto::PluginSettingsChangeOutcome::Refused
        );
        assert_eq!(answer.code, "rate_limited");
        assert_eq!(answer.refused_path, "ai.model");
        let why = answer.error.expect("Refused carries the PluginError");
        assert_eq!(why.code(), proto::PluginErrorCode::PluginErrorRateLimited);
        assert_eq!(why.retry_after_ms, 90_000);
        assert_eq!(why.message, "this plugin asked too often");

        let arrived = asked.lock().unwrap().clone();
        assert_eq!(arrived.len(), 1);
        assert_eq!(
            arrived[0].changes, changes,
            "every change, in order, unchecked"
        );
        assert_eq!(arrived[0].changes[9].value_json, r#""gpt-4.1""#);
        assert_eq!(arrived[0].reason, reason, "the reason whole, never cut");

        handle.abort();
    }

    /// A `Refused` offer is an `Ok` that carries everything the daemon said —
    /// the code word and the `PluginError` with its `retry_after_ms` — and the
    /// offer reaches the daemon exactly as written. Nothing is checked or
    /// trimmed on the way: a key the daemon refuses, JSON that is not a
    /// command and a 200-character reason go out as they are, and the
    /// daemon's refusal of them is what the plugin reads.
    #[tokio::test]
    async fn a_refused_command_offer_carries_its_code_and_wait() {
        let offered = Arc::new(Mutex::new(Vec::new()));
        let server = FakeDaemon {
            offered: offered.clone(),
            offer_answer: Some(proto::PluginProposeCommandResponse {
                outcome: proto::PluginProposeCommandOutcome::Refused as i32,
                code: "rate_limited".into(),
                error: Some(proto::PluginError {
                    code: proto::PluginErrorCode::PluginErrorRateLimited as i32,
                    message: "too many command offers".into(),
                    retry_after_ms: 120_000,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let (addr, handle, _) = server.serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        let (host, _) = bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
            .expect("register");

        let key = "not a key / far too long ".repeat(4);
        let json = "[1, 2, 3]";
        let reason = "é".repeat(200);
        let answer = host
            .propose_command(&key, json, &reason)
            .await
            .expect("an answer, not an Err");
        assert_eq!(
            answer.outcome(),
            proto::PluginProposeCommandOutcome::Refused
        );
        assert_eq!(answer.code, "rate_limited");
        assert!(!answer.enabled);
        let why = answer.error.expect("Refused carries the PluginError");
        assert_eq!(why.code(), proto::PluginErrorCode::PluginErrorRateLimited);
        assert_eq!(why.retry_after_ms, 120_000);
        assert_eq!(why.message, "too many command offers");

        let arrived = offered.lock().unwrap().clone();
        assert_eq!(
            arrived,
            vec![proto::PluginProposeCommandRequest {
                key,
                command_json: json.into(),
                reason,
            }],
            "the key, the JSON and the reason whole, unchecked"
        );

        handle.abort();
    }

    /// A `NotSpoken` answer is an `Ok` that carries the daemon's `PluginError`
    /// whole — code, message and `retry_after_ms` — not a transport error, and
    /// not an error with the code flattened into a sentence: a plugin that
    /// was rate-limited needs the number to wait.
    #[tokio::test]
    async fn a_not_spoken_answer_carries_the_plugin_error() {
        let spoken = Arc::new(Mutex::new(Vec::new()));
        let server = FakeDaemon {
            spoken: spoken.clone(),
            speak_answer: Some(proto::PluginSpeakResponse {
                outcome: proto::PluginSpeechOutcome::NotSpoken as i32,
                error: Some(proto::PluginError {
                    code: proto::PluginErrorCode::PluginErrorRateLimited as i32,
                    message: "this plugin has used its speaking time".into(),
                    hint: "wait `retry_after_ms`; what was refused is not queued".into(),
                    retry_after_ms: 1500,
                    ..Default::default()
                }),
            }),
            ..Default::default()
        };
        let (addr, handle, _) = server.serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        let (host, _) = bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
            .expect("register");

        let said = host.speak("The kettle has boiled.").await.expect("an answer, not an Err");
        assert_eq!(said.outcome(), proto::PluginSpeechOutcome::NotSpoken);
        let why = said.error.expect("NotSpoken carries the reason");
        assert_eq!(why.code(), proto::PluginErrorCode::PluginErrorRateLimited);
        assert_eq!(why.retry_after_ms, 1500);
        assert_eq!(why.message, "this plugin has used its speaking time");
        assert_eq!(spoken.lock().unwrap().as_slice(), ["The kettle has boiled."]);

        handle.abort();
    }

    /// 1.3: the handshake has to be on the wire, not just in a constant. A
    /// daemon that never receives `protocol_version` cannot tell an old plugin
    /// from a new one, and its floor stops meaning anything.
    #[tokio::test]
    async fn register_declares_the_protocol_and_the_sdk() {
        let (addr, handle, registered) = FakeDaemon::with_protocol(
            crate::protocol::PROTOCOL_VERSION,
            crate::protocol::MIN_SUPPORTED_DAEMON_PROTOCOL,
        )
        .serve()
        .await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), true)
            .await
            .expect("register");

        let req = registered.lock().unwrap().clone().expect("Register arrived");
        assert_eq!(req.protocol_version, crate::protocol::PROTOCOL_VERSION);
        assert_eq!(req.sdk_name, crate::protocol::SDK_NAME);
        assert_eq!(req.sdk_version, crate::protocol::SDK_VERSION);
        // The author's opt-in (`ai_max_tokens_zero_is_default`) reaches the wire: the daemon
        // sends `max_tokens` 0 only to a plugin that said it reads 0 as its provider's default.
        assert!(req.max_tokens_zero_is_default);

        handle.abort();
    }

    /// THE acceptance case for 1.3, end to end over a real socket: this SDK is
    /// built at protocol 1; the daemon's floor is 2. The plugin gets one
    /// sentence — naming the number to reach and what to do — instead of
    /// registering and then dying at the first RPC one side does not have.
    ///
    /// `run_with` turns this error into `exit(EXIT_PROTOCOL_INCOMPATIBLE)`; the
    /// exit itself is not testable in-process, so the test asserts the error
    /// that reaches that branch and the code the branch uses.
    #[tokio::test]
    async fn a_daemon_whose_floor_is_two_refuses_this_sdk_with_one_sentence() {
        assert_eq!(
            crate::protocol::PROTOCOL_VERSION,
            1,
            "this test is written for an SDK at protocol 1"
        );
        let (addr, handle, _) = FakeDaemon::with_protocol(2, 2).serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "dice-roller".into())
            .await
            .expect("bootstrap connect");
        // `match`, not `expect_err`: the Ok half is `(HostClient, …)`, which is
        // not `Debug` — deliberately, it holds a session token.
        let err = match bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
        {
            Ok(_) => panic!("a daemon at floor 2 must refuse an SDK at 1"),
            Err(e) => e,
        };

        let mismatch = err
            .downcast_ref::<crate::protocol::ProtocolMismatch>()
            .expect("the refusal must arrive as a ProtocolMismatch, not a generic error")
            .to_string();
        assert!(mismatch.contains('2'), "{mismatch}");
        assert!(mismatch.contains("PROTOCOL_VERSION"), "{mismatch}");
        assert_eq!(crate::protocol::EXIT_PROTOCOL_INCOMPATIBLE, 78);

        handle.abort();
    }

    /// The other direction: a daemon too old to report a protocol at all — i.e.
    /// Astra v0.1.0, the released build. It is SERVED, end to end.
    ///
    /// `FakeDaemon::default()` is that daemon exactly: `(0, 0)` for the two
    /// handshake fields, and a session token issued anyway — which is what
    /// v0.1.0's `host_service.rs` does, unconditionally, under `SECURITY(B1)`.
    /// Protocol 1 IS the pre-handshake plugin surface, so there is nothing this
    /// SDK calls that such a daemon lacks; refusing it on the strength of a
    /// missing integer would have killed every plugin built with this SDK on the
    /// only Astra anyone has installed.
    ///
    /// The host RPC at the end is the point: the check that matters is whether
    /// the session token works, not what version number came back.
    #[tokio::test]
    async fn a_daemon_that_reports_no_protocol_is_served_end_to_end() {
        let seen = Arc::new(Mutex::new(None));
        let server = FakeDaemon {
            seen: seen.clone(),
            ..Default::default()
        };
        assert_eq!(server.protocol, (0, 0), "the pre-handshake daemon");
        let (addr, handle, _) = server.serve().await;

        let bootstrap = super::HostClient::connect_bootstrap(&addr, "test".into())
            .await
            .expect("bootstrap connect");
        let (host, resp) = bootstrap
            .register(1234, vec!["tools".into()], "spawn-token".into(), false)
            .await
            .expect("a pre-handshake daemon must be served, not refused");
        assert_eq!(resp.protocol_version, 0, "it reported no protocol");
        assert_eq!(resp.client_session_token, TOKEN);

        host.log("info", "hello").await.expect("PluginLog must be authenticated");
        assert_eq!(seen.lock().unwrap().as_deref(), Some(TOKEN));

        handle.abort();
    }
}
