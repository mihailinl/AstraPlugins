//! The proxy the bot reaches Telegram through, when its settings name one.
//!
//! Where Telegram is blocked or slowed down, a bot that talks to `api.telegram.org` directly
//! never receives a message. Every request this plugin makes — the long poll, every send, the
//! screenshot upload — goes through one HTTP client, and that client is built here.
//!
//! **SOCKS5 and HTTP(S) only, never MTProto.** An MTProto proxy speaks Telegram's own client
//! protocol, the one the Telegram apps use. A bot speaks the Bot API, which is HTTPS to
//! `api.telegram.org`, and that cannot be carried by an MTProto proxy at all. The settings say so.
//!
//! The address and the login are three settings rather than one URL, as in Astra's own AI proxy
//! (`AiProxySettings`): the address can then be shown, and the password masked like the token.
//!
//! **A proxy that cannot be read stops the bot; it never falls back to a direct connection.**
//! Someone who set a proxy did so because the direct path fails or must not be used, and a guess
//! that fails open would send the bot token past the proxy they asked for.

use std::fmt;

use reqwest::{Proxy, Url};

/// The schemes a proxy address may start with. `socks5h` asks the proxy to resolve
/// `api.telegram.org` itself, which matters where the local resolver is the thing that blocks it.
pub const SCHEMES: &[&str] = &["socks5", "socks5h", "http", "https"];

/// The proxy settings as they were typed. All empty = no proxy.
#[derive(Debug, Clone, Copy)]
pub struct ProxySettings<'a> {
    pub url: &'a str,
    pub username: &'a str,
    pub password: &'a str,
}

/// Why the proxy settings cannot be used. Shown in the plugin's log, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyError {
    /// A login, but no address to log in to.
    LoginWithoutAddress,
    /// A password with no username.
    PasswordWithoutUsername,
    /// Not `scheme://host:port`. **What was typed is not kept**: an address that cannot be read
    /// is often one with the login in it (`user:pass@host:1080`, `host:1080:user:pass`), and
    /// this error is written into the log.
    NotAnAddress,
    /// A scheme this bot cannot use — `mtproto`/`tg` among them.
    Scheme(String),
    /// `user:pass@` inside the address.
    LoginInAddress,
    /// No port.
    NoPort(String),
}

impl fmt::Display for ProxyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LoginWithoutAddress => {
                write!(
                    f,
                    "a proxy username or password is set, but the proxy address is empty"
                )
            }
            Self::PasswordWithoutUsername => {
                write!(f, "a proxy password is set without a username")
            }
            Self::NotAnAddress => write!(
                f,
                "the proxy address must be exactly scheme://host:port, for example socks5h://127.0.0.1:1080"
            ),
            Self::Scheme(scheme) => write!(
                f,
                "proxy scheme '{scheme}' cannot be used: a bot reaches Telegram over HTTPS (the Bot API), \
                 which an MTProto proxy does not carry. Use one of: {}",
                SCHEMES.join(", ")
            ),
            Self::LoginInAddress => write!(
                f,
                "the proxy address must not carry a login; put it in the proxy username and password settings"
            ),
            Self::NoPort(url) => write!(f, "proxy '{url}' needs a port, for example :1080"),
        }
    }
}

impl std::error::Error for ProxyError {}

impl ProxySettings<'_> {
    /// The proxy to build the client with: `Ok(None)` for none, an error for settings that cannot
    /// be read (never a guess).
    pub fn proxy(&self) -> Result<Option<Proxy>, ProxyError> {
        let Some(url) = self.address()? else {
            return Ok(None);
        };
        // `Proxy::all` only fails on a URL it cannot parse, and `address` has parsed it already.
        let proxy = Proxy::all(url.as_str()).map_err(|_| ProxyError::NotAnAddress)?;
        let username = self.username.trim();
        Ok(Some(if username.is_empty() {
            proxy
        } else {
            proxy.basic_auth(username, self.password)
        }))
    }

    /// The checked address, without the login. Separate from [`Self::proxy`] so a test can see
    /// what was accepted (`reqwest::Proxy` shows nothing of itself).
    pub fn address(&self) -> Result<Option<Url>, ProxyError> {
        let url = self.url.trim();
        let username = self.username.trim();
        if url.is_empty() {
            return if username.is_empty() && self.password.is_empty() {
                Ok(None)
            } else {
                Err(ProxyError::LoginWithoutAddress)
            };
        }
        if username.is_empty() && !self.password.is_empty() {
            return Err(ProxyError::PasswordWithoutUsername);
        }
        let Some((scheme, _)) = url.split_once("://") else {
            return Err(ProxyError::NotAnAddress);
        };
        // The scheme is quoted back below, so it has to be one in shape: in
        // `user:pass@socks5://host` everything before `://` holds the password.
        if !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        {
            return Err(ProxyError::NotAnAddress);
        }
        let scheme = scheme.to_ascii_lowercase();
        if !SCHEMES.contains(&scheme.as_str()) {
            return Err(ProxyError::Scheme(scheme));
        }
        let parsed = Url::parse(url).map_err(|_| ProxyError::NotAnAddress)?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(ProxyError::LoginInAddress);
        }
        let bare = matches!(parsed.path(), "" | "/")
            && parsed.query().is_none()
            && parsed.fragment().is_none();
        if !bare || parsed.host_str().is_none_or(str::is_empty) {
            return Err(ProxyError::NotAnAddress);
        }
        // `Url` drops a port that is the scheme's default, so it is read from what was typed:
        // after the host (after `]` for an IPv6 literal, whose own colons are not a port).
        let authority = url
            .split_once("://")
            .map_or(url, |(_, rest)| rest)
            .trim_end_matches('/');
        let tail = authority
            .rfind(']')
            .map_or(authority, |at| &authority[at + 1..]);
        let has_port = tail
            .rsplit_once(':')
            .is_some_and(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()));
        if !has_port {
            return Err(ProxyError::NoPort(url.to_string()));
        }
        Ok(Some(parsed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings<'a>(url: &'a str, username: &'a str, password: &'a str) -> ProxySettings<'a> {
        ProxySettings {
            url,
            username,
            password,
        }
    }

    #[test]
    fn nothing_set_is_no_proxy() {
        assert!(settings("", "", "").proxy().unwrap().is_none());
        assert!(settings("  ", " ", "").proxy().unwrap().is_none());
    }

    #[test]
    fn every_supported_scheme_with_a_port_is_a_proxy() {
        for url in [
            "socks5://127.0.0.1:1080",
            "socks5h://proxy.example.com:1080",
            "SOCKS5H://proxy.example.com:1080/",
            "http://10.0.0.2:3128",
            "https://proxy.example.com:443",
            "socks5://[::1]:1080",
        ] {
            let address = settings(url, "", "").address();
            assert!(matches!(address, Ok(Some(_))), "{url}: {address:?}");
            assert!(
                settings(url, "user", "pass").proxy().unwrap().is_some(),
                "{url}"
            );
        }
    }

    #[test]
    fn an_mtproto_link_is_refused_and_says_why() {
        for url in [
            "mtproto://1.2.3.4:443",
            "tg://proxy?server=1.2.3.4&port=443&secret=ee00",
        ] {
            let err = settings(url, "", "").proxy().unwrap_err();
            assert!(matches!(err, ProxyError::Scheme(_)), "{url}: {err:?}");
            assert!(err.to_string().contains("MTProto"), "{err}");
        }
    }

    #[test]
    fn what_is_not_exactly_an_address_is_refused_never_guessed() {
        for url in [
            "127.0.0.1:1080",
            "socks5://",
            "socks5://host",
            "socks5://host:",
            "http://host:80/path",
            "http://host:3128?x=1",
            "socks5://[::1]",
            "ftp://host:21",
        ] {
            assert!(settings(url, "", "").proxy().is_err(), "{url} was accepted");
        }
    }

    #[test]
    fn the_login_lives_beside_the_address_not_inside_it() {
        assert_eq!(
            settings("socks5://user:pass@host:1080", "", "")
                .address()
                .unwrap_err(),
            ProxyError::LoginInAddress
        );
        assert_eq!(
            settings("", "user", "").address().unwrap_err(),
            ProxyError::LoginWithoutAddress
        );
        assert_eq!(
            settings("", "", "pass").address().unwrap_err(),
            ProxyError::LoginWithoutAddress
        );
        assert_eq!(
            settings("socks5://host:1080", "", "pass")
                .address()
                .unwrap_err(),
            ProxyError::PasswordWithoutUsername
        );
    }

    /// The refusal is logged, so it must not quote a password that was typed into the address.
    #[test]
    fn a_refused_address_never_repeats_a_password_typed_into_it() {
        const FAKE: &str = "not-a-real-proxy-password";
        for url in [
            format!("user:{FAKE}@host:1080"),
            format!("socks5://host:1080:user:{FAKE}"),
            format!("socks5://user:{FAKE}#x@host:1080"),
            format!("socks5://user:{FAKE}"),
            format!("user:{FAKE}@socks5://host:1080"),
            format!("socks5://user:{FAKE}@host:1080"),
            format!("socks5://host:1080/{FAKE}"),
        ] {
            let err = settings(&url, "", "").proxy().unwrap_err();
            let shown = format!("{err} {err:?}");
            assert!(!shown.contains(FAKE), "{url}: {shown}");
        }
    }

    /// The address a test accepted is the one the client will use, not a rewrite of it.
    #[test]
    fn the_accepted_address_is_what_was_typed() {
        let url = settings(" socks5h://proxy.example.com:1080 ", "", "")
            .address()
            .unwrap()
            .unwrap();
        assert_eq!(url.scheme(), "socks5h");
        assert_eq!(url.host_str(), Some("proxy.example.com"));
        assert_eq!(url.port_or_known_default(), Some(1080));
    }
}
