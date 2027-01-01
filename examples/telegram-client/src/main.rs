mod bot;
mod files;
mod inbox;
mod proxy;
mod screen;
mod state;
mod status;
mod tasks;
mod telegram;
mod tools;
mod types;

use std::sync::Arc;

use astra_plugin_sdk::prelude::*;
use tokio::sync::{Mutex, RwLock, watch};
use tracing::{error, info, warn};

use state::BotState;
use status::{Link, SharedLink, Standing};
use telegram::TelegramApi;
use types::{BotConfig, SharedConfig, SharedHost, SharedI18n};

struct TelegramBotPlugin {
    config: SharedConfig,
    state: types::SharedState,
    i18n: SharedI18n,
    telegram: Arc<Mutex<Option<Arc<TelegramApi>>>>,
    link: SharedLink,
    shutdown_tx: Arc<Mutex<Option<watch::Sender<bool>>>>,
    polling_handle: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
}

impl Default for TelegramBotPlugin {
    fn default() -> Self {
        Self {
            config: Arc::new(RwLock::new(BotConfig::default())),
            state: Arc::new(RwLock::new(
                BotState::at_start(&BotState::state_file_path()),
            )),
            // `discover()`: $ASTRA_PLUGIN_DIR/locales when the daemon sets it,
            // else ./locales. The bare path worked only because the daemon
            // happens to spawn a plugin with its install directory as the cwd.
            i18n: Arc::new(I18n::discover()),
            telegram: Arc::new(Mutex::new(None)),
            link: SharedLink::default(),
            shutdown_tx: Arc::new(Mutex::new(None)),
            polling_handle: Arc::new(Mutex::new(None)),
        }
    }
}

impl TelegramBotPlugin {
    async fn start_bot(&self, host: SharedHost) {
        let cfg = self.config.read().await.clone();
        // The previous instance stops FIRST, whatever happens next: a bot whose token was just
        // cleared, or whose proxy can no longer be read, must not go on running on the settings
        // it was started with.
        self.stop_bot().await;
        if cfg.bot_token.is_empty() {
            info!("Bot token not configured, not starting");
            return;
        }

        // A proxy that cannot be read stops the bot rather than letting it connect directly:
        // whoever set one did so because the direct route fails or must not be used.
        let proxy = match cfg.proxy().proxy() {
            Ok(proxy) => proxy,
            Err(e) => {
                error!("Not starting the bot: {e}");
                return;
            }
        };
        let via = if proxy.is_some() {
            " through the proxy"
        } else {
            ""
        };
        let tg = match TelegramApi::new(&cfg.bot_token, proxy) {
            Ok(tg) => Arc::new(tg),
            Err(e) => {
                error!("Not starting the bot: its HTTP client could not be built: {e:#}");
                return;
            }
        };
        *self.telegram.lock().await = Some(tg.clone());

        self.link.set(Link::Connecting);
        let (tx, rx) = watch::channel(false);
        *self.shutdown_tx.lock().await = Some(tx);

        let state = self.state.clone();
        let config = self.config.clone();
        let i18n = self.i18n.clone();
        let link = self.link.clone();

        let handle = tokio::spawn(async move {
            bot::run_polling_loop(tg, state, host, config, i18n, link, rx).await;
        });
        *self.polling_handle.lock().await = Some(handle);

        info!(
            "Telegram bot started{via} ({} chat(s) remembered)",
            self.state.read().await.conversations.len()
        );
    }

    async fn stop_bot(&self) {
        if let Some(tx) = self.shutdown_tx.lock().await.take() {
            let _ = tx.send(true);
        }
        // Logged only when a bot was running: `start_bot` stops before every start.
        if let Some(handle) = self.polling_handle.lock().await.take() {
            handle.abort();
            let _ = handle.await;
            info!("Telegram bot stopped");
        }
        *self.telegram.lock().await = None;
    }

    async fn standing(&self) -> Standing {
        let running = self.telegram.lock().await.is_some();
        let (chats, owned) = {
            let state = self.state.read().await;
            (state.conversations.len(), state.owner_user_id.is_some())
        };
        let config = self.config.read().await;
        Standing::of(&config, running, self.link.get(), owned, chats)
    }
}

#[async_trait]
impl PluginCapability for TelegramBotPlugin {
    type Config = BotConfig;
    async fn list_tools(&self) -> Vec<astra_plugin_sdk::ToolDef> {
        tools::definitions()
    }
    async fn call_tool(
        &self,
        ctx: &PluginContext,
        name: &str,
        args: &str,
    ) -> Result<String, ToolError> {
        self.dispatch(ctx, name, args).await
    }

    /// What this plugin is: a chat front-end. `spec/hooks.yaml` files
    /// `SendChatMessage` under the `client` capability, so the manifest
    /// declares it and so does this.
    ///
    /// It does **not** mean `ctx.daemon()` is used. That client speaks to
    /// `ChatService`, which a plugin's session token cannot reach — see
    /// [`types::SharedHost`].
    fn is_client(&self) -> bool {
        true
    }

    /// Config has already been applied by the time this runs, so the bot token
    /// is there and the bot starts once, in one place.
    async fn on_start(&self, ctx: &PluginContext) -> anyhow::Result<()> {
        // The state is read before the log exists: Astra drops the previous version's folder at the
        // plugin's first line of output, and that folder may hold the state. So it is said here.
        {
            let state = self.state.read().await;
            let owner = match state.owner_user_id {
                Some(id) => id.to_string(),
                None if state.owner_lost => "lost, its state could not be read".into(),
                None => "nobody".into(),
            };
            let chats = state.conversations.len();
            info!("Loaded state: owner {owner}, {chats} chat(s) with a conversation");
        }
        let host = ctx.host().clone();
        *HOST.lock().await = Some(host.clone());
        self.start_bot(host).await;
        Ok(())
    }

    /// The page that says whether the bot runs and what it is waiting for: Astra's card says
    /// "Running" of the process, token or not.
    async fn ui_contributions(&self) -> Vec<UiContribution> {
        vec![UiContribution::page("status", "Telegram Bot", "index.html")]
    }

    async fn handle_ui_call(
        &self,
        _ctx: &PluginContext,
        method: &str,
        _params_json: &str,
    ) -> Result<String, ToolError> {
        match method {
            "status" => Ok(self.standing().await.page(&self.i18n).to_string()),
            _ => Err(ToolError::NotFound(format!("no UI method `{method}`"))),
        }
    }

    async fn on_language_changed(&self, _ctx: &PluginContext, language: &str) {
        self.i18n.set_language(language);
        info!("Language changed to: {}", language);
    }

    /// Typed: the SDK parsed `BotConfig` and told the user if it did not fit.
    async fn on_config(&self, _ctx: &PluginContext, new_config: BotConfig) {
        // The token AND the proxy decide how the bot connects: a proxy set, changed or cleared
        // while it runs must take effect now, or it would go on reaching Telegram directly while
        // the settings say it goes through the proxy.
        let reconnect = self.config.read().await.connects_differently(&new_config);
        let allowed = new_config.allowlist();
        *self.config.write().await = new_config;
        if !allowed.is_empty() {
            let impossible = allowed.impossible();
            if !impossible.is_empty() {
                warn!(
                    "Allowed users: nobody on Telegram can be called {}",
                    impossible.join(", ")
                );
            }
            let mut state = self.state.write().await;
            state.owned_by_the_settings(&BotState::state_file_path());
        }
        if reconnect && let Some(host) = HOST.lock().await.clone() {
            info!("Bot token or proxy changed, restarting bot");
            self.start_bot(host).await;
        }
    }

    async fn on_shutdown(&self, _ctx: &PluginContext) {
        self.stop_bot().await;
        let state = self.state.read().await;
        state.save(&BotState::state_file_path());
    }

    async fn health_check(&self) -> (bool, String) {
        self.standing().await.health()
    }
}

/// `on_config` can fire before `on_start` (it does, at startup) and again long
/// after, so the one thing it needs from the context is parked here rather than
/// threaded through every field. `astra_plugin_sdk::ctx()` is the general
/// answer; this plugin only needs the host handle.
static HOST: Mutex<Option<SharedHost>> = Mutex::const_new(None);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    astra_plugin_sdk::run(TelegramBotPlugin::default()).await
}
