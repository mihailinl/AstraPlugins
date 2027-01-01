use std::fmt;
use std::sync::Arc;

use astra_plugin_sdk::Host;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::state::BotState;

/// The `conversation_id` that asks the daemon to open a **new** conversation.
///
/// `PluginHostService.SendChatMessage` reads the field three ways, and the
/// difference is the whole of how this bridge works:
///
/// * **empty** — this plugin's own durable thread. One per plugin, filed under
///   Astra's automation threads, rotated by the daemon after a while. It is the
///   documented default and it is the fallback below, but it gives a chat
///   bridge no way to start over, no thread the user can point at, and — the
///   reason this plugin cannot use it as its main path — only ONE of them, so
///   every Telegram chat would be talking into the same memory.
/// * **the nil UUID** — `chat_processor::process` reads it as *mint a fresh
///   `Main` conversation*, titled from this first message. That is a normal
///   chat: it appears in Astra's sidebar, the user can open it, and it does not
///   rotate underneath us. It is how each Telegram chat gets a conversation of
///   its own.
/// * **any other UUID** — that conversation, which must exist. The daemon
///   refuses an id that names nothing rather than answering into a void
///   (`chat_processor.rs`, "An explicit id must NAME a conversation"), and says
///   so as NOT_FOUND — see [`crate::bot::conversation_is_gone`].
///
/// So the bridge mints once **per Telegram chat**, remembers the id the reply
/// came back on, and keeps using it until `/new`. The SDK's advice is "leave it
/// empty and never store the id back", and the reason it gives is thread
/// rotation — which is a property of the durable thread, not of a `Main`
/// conversation. The daemon states the rule for a stored id in `plugin.proto`:
/// an id the plugin was *told* may be stored across restarts, and a gone one is
/// refused rather than redirected. Both ways this can be wrong are recoverable
/// and are recovered from in [`crate::bot`]: a daemon that refuses the nil id
/// falls back to the durable thread, and a remembered id whose conversation the
/// user has deleted is dropped and minted again.
pub const NEW_CONVERSATION: &str = "00000000-0000-0000-0000-000000000000";

/// This plugin's own durable thread — see [`NEW_CONVERSATION`].
pub const PLUGIN_THREAD: &str = "";

/// One Telegram conversation, and the unit this bridge keeps one Astra
/// conversation — one queue, one reply at a time, one draft — for.
///
/// **`thread_id` is the raw `message_thread_id`, not only a forum topic.** In a
/// forum that is the topic the message was written in, which is what version
/// 0.1 keyed its `topic_map` on and what a user means by "a chat". Telegram also
/// sets it on a reply thread in an ordinary supergroup, and keying on it there
/// gives each of those its own Astra conversation too — which is the same
/// answer to the same question, and it keeps one notion of "where this went"
/// rather than two: the id this bridge files a conversation under is the id it
/// sends the reply back to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChatKey {
    pub chat_id: i64,
    pub thread_id: Option<i64>,
}

impl ChatKey {
    pub fn new(chat_id: i64, thread_id: Option<i64>) -> Self {
        Self { chat_id, thread_id }
    }

    /// Where this message came from, which is also where its reply goes.
    pub fn of(msg: &frankenstein::types::Message) -> Self {
        Self::new(msg.chat.id, msg.message_thread_id.map(i64::from))
    }

    /// What `sendMessage` and friends want: `message_thread_id`, which Telegram
    /// declares as a 32-bit integer.
    pub fn thread(&self) -> Option<i32> {
        self.thread_id.map(|t| t as i32)
    }

    /// A link a person can follow to this topic.
    ///
    /// `/new` opens a conversation somewhere other than the chat the command was
    /// typed in, so it has to be able to say where. Telegram addresses a topic of
    /// a private supergroup as `t.me/c/<id>/<topic>`, with the `-100` prefix of
    /// the chat id cut off — and only a supergroup has that form, so a chat with
    /// no thread, or one whose id is not a supergroup's, has no link and says so
    /// rather than composing one that opens nothing.
    pub fn topic_link(&self) -> Option<String> {
        let thread = self.thread_id?;
        let id = self.chat_id.to_string();
        let internal = id.strip_prefix("-100")?;
        Some(format!("https://t.me/c/{internal}/{thread}"))
    }
}

/// How a chat is written into `state.json`, and read back out of it.
///
/// A JSON object's keys are strings, so the map of remembered conversations is
/// keyed on this. `811091354` is a chat with no thread; `-1001234567890:57` is
/// topic 57 of that group.
impl fmt::Display for ChatKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.thread_id {
            Some(thread) => write!(f, "{}:{thread}", self.chat_id),
            None => write!(f, "{}", self.chat_id),
        }
    }
}

impl std::str::FromStr for ChatKey {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.split_once(':') {
            Some((chat, thread)) => Ok(Self::new(
                chat.parse().map_err(|_| ())?,
                Some(thread.parse().map_err(|_| ())?),
            )),
            None => Ok(Self::new(text.parse().map_err(|_| ())?, None)),
        }
    }
}

/// Plugin config from the daemon.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotConfig {
    #[serde(default)]
    pub dev_user_id: String,
    #[serde(default)]
    pub dev_project: String,
    #[serde(default)]
    pub allow_files: bool,
    #[serde(default)]
    pub bot_token: String,
    #[serde(default)]
    pub allowed_usernames: String,
    /// Whether `/screenshot` works. **Off unless switched on**, and the default
    /// is the point: every other thing this bridge does is a conversation with
    /// an AI, and this one is a live picture of the desktop. Anyone who can
    /// reach the bot can run it, which with an empty allowlist is the one person
    /// it bound itself to — so the two settings are read together or neither is
    /// read.
    #[serde(default)]
    pub allow_screenshot: bool,
    /// The proxy the bot reaches Telegram through: `scheme://host:port` (`socks5`, `socks5h`,
    /// `http`, `https`), empty for a direct connection. Read by [`BotConfig::proxy`].
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default)]
    pub proxy_username: String,
    #[serde(default)]
    pub proxy_password: String,
}

impl BotConfig {
    /// Whether `other` connects to Telegram differently: another token, or another proxy. Every
    /// setting [`crate::telegram::TelegramApi::new`] is built from is here, so none can change
    /// under a running bot without restarting it.
    pub fn connects_differently(&self, other: &BotConfig) -> bool {
        self.bot_token != other.bot_token
            || self.proxy_url != other.proxy_url
            || self.proxy_username != other.proxy_username
            || self.proxy_password != other.proxy_password
    }

    /// The proxy settings, read together ([`crate::proxy`]).
    pub fn proxy(&self) -> crate::proxy::ProxySettings<'_> {
        crate::proxy::ProxySettings {
            url: &self.proxy_url,
            username: &self.proxy_username,
            password: &self.proxy_password,
        }
    }

    /// The allowlist, read out of the one comma-separated setting. Each entry is a Telegram
    /// **username** (any case, a pasted `@` is not a typo) or a numeric Telegram **user id**.
    /// The two cannot be confused: a Telegram username has to start with a letter, so an entry
    /// that is all digits can only be an id. An id is the steadier of the two — a username can
    /// be changed, or dropped and taken by somebody else, and the id stays with the account.
    pub fn allowlist(&self) -> Allowlist {
        let mut list = Allowlist::default();
        for entry in self.allowed_usernames.split(',').filter_map(Entry::parse) {
            list.insert(entry);
        }
        list
    }
}

/// One person on an allowlist, as it was written: a numeric Telegram user id, or a username
/// (lowercase, without `@`). The settings field and `/allow` read an entry the same way.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entry {
    Id(u64),
    Username(String),
}

impl Entry {
    /// An entry out of what a person typed — `12345`, `@Name`, `name`. `None` for nothing, or
    /// for something that is neither an id nor a possible username (spaces, punctuation), so a
    /// typo is refused rather than stored as a name nobody can have.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches('@');
        if text.is_empty() {
            return None;
        }
        if text.bytes().all(|b| b.is_ascii_digit()) {
            return text.parse().ok().map(Entry::Id);
        }
        // What the settings field has always taken: anything else is a username.
        Some(Entry::Username(text.to_lowercase()))
    }

    /// An entry out of a `/allow` or `/deny` argument: [`Entry::parse`], refusing what cannot
    /// be a Telegram username (letters, digits and `_`, starting with a letter, 4-32 long — a
    /// typo or a second word must not be stored as a name nobody can have).
    pub fn typed(text: &str) -> Option<Self> {
        match Self::parse(text)? {
            Entry::Username(name) => {
                let mut chars = name.chars();
                let starts = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
                let rest = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                (starts && rest && (4..=32).contains(&name.len())).then_some(Entry::Username(name))
            }
            id => Some(id),
        }
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Entry::Id(id) => write!(f, "{id}"),
            Entry::Username(name) => write!(f, "@{name}"),
        }
    }
}

/// Who may use the bot when the user has said so: [`BotConfig::allowlist`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Allowlist {
    /// Lowercase, without `@`.
    pub usernames: Vec<String>,
    pub ids: Vec<u64>,
}

impl Allowlist {
    pub fn is_empty(&self) -> bool {
        self.usernames.is_empty() && self.ids.is_empty()
    }

    /// The entries that can never match a person: a typo, a name with a space, two entries
    /// without a comma between them, a group's id.
    pub fn impossible(&self) -> Vec<String> {
        self.entries()
            .filter(|entry| match entry {
                Entry::Id(id) => *id == 0,
                Entry::Username(name) => Entry::typed(name).is_none(),
            })
            .map(|entry| match entry {
                Entry::Id(id) => id.to_string(),
                Entry::Username(name) => format!("\"{name}\""),
            })
            .collect()
    }

    /// Whether this exact entry is on the list.
    pub fn contains(&self, entry: &Entry) -> bool {
        match entry {
            Entry::Id(id) => self.ids.contains(id),
            Entry::Username(name) => self.usernames.contains(name),
        }
    }

    /// Put an entry on the list; `false` when it was already there.
    pub fn insert(&mut self, entry: Entry) -> bool {
        if self.contains(&entry) {
            return false;
        }
        match entry {
            Entry::Id(id) => self.ids.push(id),
            Entry::Username(name) => self.usernames.push(name),
        }
        true
    }

    /// Every entry, ids first, each in the order it was added.
    pub fn entries(&self) -> impl Iterator<Item = Entry> + '_ {
        self.ids
            .iter()
            .copied()
            .map(Entry::Id)
            .chain(self.usernames.iter().cloned().map(Entry::Username))
    }

    /// Whether this account is on the list — by its id, or by its username when it has one.
    pub fn admits(&self, user_id: u64, username: Option<&str>) -> bool {
        if self.ids.contains(&user_id) {
            return true;
        }
        username
            .map(str::to_lowercase)
            .is_some_and(|name| !name.is_empty() && self.usernames.contains(&name))
    }
}

/// Astra, as a plugin sees it: `PluginHostService`, and nothing else.
///
/// This used to be `Arc<dyn Daemon>` off `PluginContext::daemon`. That client
/// speaks to `ChatService`, and the daemon registers every plugin as
/// `ClientType::PluginClient`, whose session token its auth interceptor refuses
/// on any path outside `/astra.PluginHostService/` — so every call through it
/// came back `PermissionDenied` and this plugin could not send a single
/// message. `Host::send_chat_message` is on the host service and works.
pub type SharedHost = Arc<dyn Host>;
pub type SharedState = Arc<RwLock<BotState>>;
pub type SharedConfig = Arc<RwLock<BotConfig>>;
pub type SharedI18n = Arc<astra_plugin_sdk::I18n>;

#[cfg(test)]
mod tests {

    /// The token and every proxy field restart the bot; the allowlist and `/screenshot` are read
    /// per message and need no restart.
    #[test]
    fn a_proxy_change_reconnects_the_bot() {
        let base = BotConfig {
            bot_token: "t".into(),
            ..BotConfig::default()
        };
        let with = |f: fn(&mut BotConfig)| {
            let mut c = base.clone();
            f(&mut c);
            c
        };
        assert!(!base.connects_differently(&base.clone()));
        assert!(base.connects_differently(&with(|c| c.bot_token = "u".into())));
        assert!(base.connects_differently(&with(|c| c.proxy_url = "socks5h://h:1080".into())));
        assert!(base.connects_differently(&with(|c| c.proxy_username = "u".into())));
        assert!(base.connects_differently(&with(|c| c.proxy_password = "p".into())));
        assert!(!base.connects_differently(&with(|c| c.allowed_usernames = "a".into())));
        assert!(!base.connects_differently(&with(|c| c.allow_screenshot = true)));
    }
    use super::*;

    #[test]
    fn an_entry_that_can_be_nobody_is_named() {
        let of = |text: &str| {
            let config = BotConfig {
                allowed_usernames: text.into(),
                ..BotConfig::default()
            };
            config.allowlist().impossible()
        };
        assert!(of("@Some_Name, 12345").is_empty());
        assert_eq!(of("0, 12345"), ["0"]);
        for typo in ["-100123", "my name", "7;8", "7 8"] {
            assert_eq!(of(typo), [format!("\"{typo}\"")]);
        }
    }

    /// What a person types after `/allow`, read the way the settings field reads an entry, and
    /// refused when it cannot be a Telegram account.
    #[test]
    fn a_typed_entry_is_an_id_or_a_possible_username() {
        assert_eq!(Entry::typed("12345"), Some(Entry::Id(12345)));
        assert_eq!(
            Entry::typed(" @Some_Name "),
            Some(Entry::Username("some_name".into()))
        );
        for refused in [
            "",
            "@",
            "abc",
            "1abc_def",
            "name-with-dash",
            "имя_человека",
            "a b",
        ] {
            assert_eq!(Entry::typed(refused), None, "{refused:?}");
        }
        // The settings field keeps reading what it always read.
        assert_eq!(
            Entry::parse("name-with-dash"),
            Some(Entry::Username("name-with-dash".into()))
        );
    }
}
