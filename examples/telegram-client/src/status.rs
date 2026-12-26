//! What the bot is doing, in one place: the page in Astra and the health check both read it.
//!
//! Astra's card says "Running" as soon as the plugin's process runs, and that is true of a plugin
//! whose bot was never started for want of a token. The word on the card is Astra's; this is what
//! the plugin itself can say about it.

use std::sync::{Arc, Mutex};

use astra_plugin_sdk::I18n;
use serde_json::{Value, json};

use crate::telegram::PollError;
use crate::types::BotConfig;

/// What the last poll said about the way to Telegram.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    /// Started, and Telegram has not answered yet.
    #[default]
    Connecting,
    Up,
    /// Telegram does not know this token: mistyped, or replaced at @BotFather.
    TokenRefused,
    /// Another program reads this bot's messages (a second Astra, another bot host).
    UsedElsewhere,
    Unreachable,
}

impl Link {
    pub fn after(error: &PollError) -> Self {
        match error {
            // 404 is what a token without its shape gets: no such address.
            PollError::Refused {
                code: 401 | 404, ..
            } => Self::TokenRefused,
            PollError::Refused { code: 409, .. } => Self::UsedElsewhere,
            _ => Self::Unreachable,
        }
    }
}

/// The [`Link`], written by the polling loop and read by whoever asks.
#[derive(Debug, Clone, Default)]
pub struct SharedLink(Arc<Mutex<Link>>);

impl SharedLink {
    pub fn set(&self, link: Link) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = link;
    }

    pub fn get(&self) -> Link {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Where the bot stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    NoToken,
    /// The proxy settings cannot be read, so the bot was not started rather than sent out directly.
    BadProxy,
    /// It has a token and is not running for another reason; the log has it.
    Stopped,
    Link(Link),
    /// "Allowed users" has entries nobody on Telegram can be called.
    ImpossibleNames(String),
    /// Connected, and nobody may use it yet.
    NobodyYet,
    Serving(usize),
}

impl Standing {
    pub fn of(config: &BotConfig, running: bool, link: Link, owned: bool, chats: usize) -> Self {
        if config.bot_token.is_empty() {
            return Self::NoToken;
        }
        if !running {
            return match config.proxy().proxy() {
                Err(_) => Self::BadProxy,
                Ok(_) => Self::Stopped,
            };
        }
        if link != Link::Up {
            return Self::Link(link);
        }
        let allowed = config.allowlist();
        let impossible = allowed.impossible();
        if !impossible.is_empty() {
            Self::ImpossibleNames(impossible.join(", "))
        } else if !owned && allowed.is_empty() {
            Self::NobodyYet
        } else {
            Self::Serving(chats)
        }
    }

    /// The health check's answer. **Unconfigured is not unhealthy**: a freshly installed plugin
    /// has no token, and `false` there made Astra call it failing.
    pub fn health(&self) -> (bool, String) {
        match self {
            Self::NoToken => (true, "ok - waiting for a bot token".into()),
            Self::BadProxy => (
                false,
                "bot not running: the proxy settings cannot be used".into(),
            ),
            Self::Stopped => (false, "bot not running".into()),
            Self::Link(Link::TokenRefused) => {
                (false, "Telegram does not know this bot token".into())
            }
            Self::Link(Link::UsedElsewhere) => (
                false,
                "another program is reading this bot's messages".into(),
            ),
            Self::Link(Link::Unreachable) => {
                (true, "ok - Telegram cannot be reached, trying again".into())
            }
            Self::Link(Link::Connecting | Link::Up) => (true, "ok - connecting to Telegram".into()),
            Self::ImpossibleNames(names) => (
                true,
                format!(
                    "ok - but in Allowed users, nobody on Telegram can be called {names}: \
                     separate several with commas"
                ),
            ),
            Self::NobodyYet => (
                true,
                "ok - nobody may use the bot yet: write to it and follow its answer".into(),
            ),
            Self::Serving(0) => (true, "ok - no conversation opened yet".into()),
            Self::Serving(chats) => (true, format!("ok - bridged to {chats} conversation(s)")),
        }
    }

    /// The key its texts begin with, how it looks, and how many steps it asks for.
    fn text(&self) -> (&'static str, &'static str, usize) {
        match self {
            Self::NoToken => ("page.no_token", "todo", 4),
            Self::BadProxy => ("page.bad_proxy", "problem", 0),
            Self::Stopped => ("page.stopped", "problem", 0),
            Self::Link(Link::TokenRefused) => ("page.token_refused", "problem", 2),
            Self::Link(Link::UsedElsewhere) => ("page.used_elsewhere", "problem", 0),
            Self::Link(Link::Unreachable) => ("page.unreachable", "problem", 0),
            Self::Link(Link::Connecting | Link::Up) => ("page.connecting", "wait", 0),
            Self::ImpossibleNames(_) => ("page.impossible_names", "problem", 0),
            Self::NobodyYet => ("page.nobody_yet", "todo", 2),
            Self::Serving(_) => ("page.serving", "ok", 0),
        }
    }

    /// What the page draws, already in the person's language.
    pub fn page(&self, i18n: &I18n) -> Value {
        let (key, look, steps) = self.text();
        let names = match self {
            Self::ImpossibleNames(names) => names.as_str(),
            _ => "",
        };
        json!({
            "look": look,
            "title": i18n.t(&format!("{key}.title")),
            "text": i18n.ta(&format!("{key}.text"), &[("names", names)]),
            "steps": (1..=steps).map(|n| i18n.t(&format!("{key}.step{n}"))).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(token: &str, allowed: &str, proxy: &str) -> BotConfig {
        BotConfig {
            bot_token: token.into(),
            allowed_usernames: allowed.into(),
            proxy_url: proxy.into(),
            ..BotConfig::default()
        }
    }

    fn every_standing() -> Vec<Standing> {
        vec![
            Standing::NoToken,
            Standing::BadProxy,
            Standing::Stopped,
            Standing::Link(Link::Connecting),
            Standing::Link(Link::TokenRefused),
            Standing::Link(Link::UsedElsewhere),
            Standing::Link(Link::Unreachable),
            Standing::ImpossibleNames("\"two people\"".into()),
            Standing::NobodyYet,
            Standing::Serving(0),
            Standing::Serving(3),
        ]
    }

    #[test]
    fn a_missing_token_comes_before_everything_else() {
        let bare = Standing::of(&with("", "", "nonsense"), false, Link::Connecting, false, 0);
        assert_eq!(bare, Standing::NoToken);
        assert!(bare.health().0, "not set up is not broken");
    }

    #[test]
    fn a_bot_that_did_not_start_says_whether_the_proxy_is_why() {
        let of = |c| Standing::of(&c, false, Link::Connecting, false, 0);
        assert_eq!(of(with("t", "", "mtproto://h:1")), Standing::BadProxy);
        assert_eq!(of(with("t", "", "")), Standing::Stopped);
    }

    /// Until 0.6.5 a bot with a wrong token was "ok - no conversation opened yet" for ever.
    #[test]
    fn a_refused_token_is_never_a_working_bot() {
        for code in [401, 404] {
            let link = Link::after(&PollError::Refused {
                code,
                why: "Unauthorized".into(),
            });
            let it = Standing::of(&with("t", "", ""), true, link, true, 5);
            assert_eq!(it, Standing::Link(Link::TokenRefused));
            assert!(!it.health().0);
        }
        let other = Link::after(&PollError::Refused {
            code: 409,
            why: "Conflict".into(),
        });
        assert_eq!(other, Link::UsedElsewhere);
        let gone = Link::after(&PollError::Unreachable("timed out".into()));
        assert_eq!(gone, Link::Unreachable);
    }

    #[test]
    fn a_connected_bot_says_who_may_use_it() {
        let of = |c, owned, chats| Standing::of(&c, true, Link::Up, owned, chats);
        assert_eq!(of(with("t", "", ""), false, 0), Standing::NobodyYet);
        assert_eq!(of(with("t", "", ""), true, 2), Standing::Serving(2));
        assert_eq!(
            of(with("t", "somebody", ""), false, 0),
            Standing::Serving(0)
        );
        let names = of(with("t", "two people", ""), true, 2);
        assert_eq!(names, Standing::ImpossibleNames("\"two people\"".into()));
    }

    /// Every sentence the page can draw exists in both languages, and none shows its key.
    #[test]
    fn the_page_has_its_words_in_both_languages() {
        for language in ["en", "ru"] {
            let i18n = I18n::load(concat!(env!("CARGO_MANIFEST_DIR"), "/locales").as_ref());
            i18n.set_language(language);
            let mut titles = Vec::new();
            for standing in every_standing() {
                let page = standing.page(&i18n);
                let drawn = page.to_string();
                assert!(!drawn.contains("page."), "{language} {standing:?}: {drawn}");
                assert!(
                    !drawn.contains("{names}"),
                    "{language} {standing:?}: {drawn}"
                );
                titles.push(page["title"].as_str().unwrap().to_owned());
            }
            assert!(titles.iter().all(|t| !t.is_empty()));
        }
        let steps = |language| {
            let i18n = I18n::load(concat!(env!("CARGO_MANIFEST_DIR"), "/locales").as_ref());
            i18n.set_language(language);
            Standing::NoToken.page(&i18n)["steps"].to_string()
        };
        assert_ne!(steps("en"), steps("ru"));
        assert!(steps("en").contains("@BotFather") && steps("ru").contains("@BotFather"));
    }
}
