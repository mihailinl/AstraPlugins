//! The agent key (contract ID-78): the one credential this CLI will hold, for
//! the length of one command, and the two calls it makes with it.
//!
//! An author creates a key on the Minice site and hands it to an agent. With
//! it, `publish --agent-key` submits a release and `init-ci --agent-key` mints
//! a binding token — the two things the author would otherwise click in the
//! panel. A key can do nothing else: the plugins service answers `not_owner`
//! to any other door, and to a repository outside the key's scope.
//!
//! # What this file promises about the secret
//!
//! ID-78: the CLI MUST NOT write the key to a file, a log or its arguments.
//!
//! * **Arguments.** `--agent-key` takes no value. The key comes from
//!   `ASTRA_AGENT_KEY`, or from one line of stdin when stdin is not a
//!   terminal — never argv, so never shell history or `ps`.
//! * **Logs.** The key and the access token live in [`Secret`], whose `Debug`
//!   and `Display` print `mak_…(redacted)`, so a `tracing` field, an `anyhow`
//!   context or a `{:?}` cannot carry them. ureq's own wire trace prints the
//!   raw request bytes in 16-byte rows (`ureq_proto` at TRACE), which would
//!   carry both; `main::init_tracing` drops every event from the HTTP stack
//!   below INFO whatever `RUST_LOG` says. `tests/agent_key.rs` runs the binary
//!   with `RUST_LOG=trace` and looks for any ten-character piece of either.
//! * **Files.** Nothing is written but the binding line `run_binding` has
//!   always written. No cache, no token file: every run exchanges afresh, and
//!   the access token (≤ 300 s) dies with the process.
//!
//! The minted binding token is not a secret: it is public once pushed, and
//! `run_binding` prints the line it writes, as it always has.
//!
//! # Where it calls
//!
//! `{ASTRA_ID_URL}/agent/v1/token` and `{ASTRA_PLUGINS_URL}/panel/…`, defaults
//! below. Both overrides must be `https://`, except `http://127.0.0.1` and
//! `http://localhost`, which are what the tests use. Twenty seconds per call;
//! one retry of the exchange after a transport error; never a retry of a mint
//! or a submission, which are not idempotent. Redirects are not followed: a
//! POST that carries a credential goes where it was addressed or nowhere.

use std::fmt;
use std::io::{BufRead, IsTerminal};
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{Map, Value, json};

use crate::output::Rejected;

/// Where the key is read from first.
pub const ENV_KEY: &str = "ASTRA_AGENT_KEY";
/// Override of minice-id's base URL (the RU contour, and tests).
pub const ENV_ID_URL: &str = "ASTRA_ID_URL";
/// Override of the plugins service's base URL.
pub const ENV_PLUGINS_URL: &str = "ASTRA_PLUGINS_URL";

const DEFAULT_ID_URL: &str = "https://auth.minice.ai";
const DEFAULT_PLUGINS_URL: &str = "https://api.minice.ai/plugins/v1";

/// The exchange's grant type (ID-78).
const GRANT_TYPE: &str = "urn:minice:agent-key";
/// What a mint answers with. Anything else is not a token this CLI writes.
const MINTED_SCHEMA: &str = "astra.plugins.panel-binding-minted/1";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Where the site keeps the author's keys, for the refusals that need one.
pub const KEYS_DOCS_URL: &str = "https://github.com/mihailinl/AstraPlugins/blob/master/docs/en/5-publish/get-listed.md#give-an-agent-access";

// ── the secret ──────────────────────────────────────────────────────────────

/// A credential that prints as `mak_…(redacted)` however it is formatted.
///
/// Deliberately no `Clone`, no `Serialize`, no `Deref<Target = str>`: the
/// only way to the value is [`Secret::expose`], and every call of it is a
/// place the value leaves this type on purpose.
pub struct Secret(String);

impl Secret {
    fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("mak_…(redacted)")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("mak_…(redacted)")
    }
}

/// `mak_` + 43 base64url characters: 32 random bytes, unpadded.
pub fn shape_ok(raw: &str) -> bool {
    raw.len() == 47
        && raw.starts_with("mak_")
        && raw[4..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The key, shape-checked. The refusal never repeats what it was given: a
/// key pasted with one character wrong is still most of a key.
pub fn parse_key(raw: &str) -> Result<Secret> {
    let raw = raw.trim();
    if !shape_ok(raw) {
        return Err(Rejected::err(format!(
            "That is not an agent key: one is `mak_` followed by 43 letters, digits, `-` or `_` \
             ({} characters given; the value is not shown). Copy it again from the key list on \
             the Minice site.",
            raw.chars().count()
        )));
    }
    Ok(Secret(raw.to_string()))
}

/// The key for this run, if there is one.
///
/// `ASTRA_AGENT_KEY` first; else, when `--agent-key` was given, one line of
/// stdin. `--agent-key` with neither is a refusal naming both, not a prompt:
/// a prompt would echo nothing useful to an agent and invite a paste into a
/// terminal's scrollback.
pub fn load(flag: bool) -> Result<Option<Secret>> {
    if let Ok(v) = std::env::var(ENV_KEY)
        && !v.trim().is_empty()
    {
        return parse_key(&v)
            .map(Some)
            .with_context(|| format!("{ENV_KEY} is set"));
    }
    if !flag {
        return Ok(None);
    }
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        anyhow::bail!(
            "--agent-key takes no value: the key would land in your shell history. Set {ENV_KEY}, \
             or pipe the key in on stdin."
        );
    }
    let mut line = String::new();
    stdin
        .lock()
        .read_line(&mut line)
        .context("Could not read the agent key from stdin")?;
    if line.trim().is_empty() {
        anyhow::bail!(
            "--agent-key read an empty line from stdin. Set {ENV_KEY}, or pipe the key in."
        );
    }
    parse_key(&line).map(Some)
}

// ── the two addresses ───────────────────────────────────────────────────────

/// minice-id's and the plugins service's base URLs, without a trailing `/`.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub id: String,
    pub plugins: String,
}

impl Endpoints {
    /// The defaults, or the two overrides, each checked by [`base_url_ok`].
    pub fn from_env() -> Result<Self> {
        let pick = |name: &str, default: &str| -> Result<String> {
            let v = std::env::var(name).ok().filter(|v| !v.trim().is_empty());
            let url = v
                .as_deref()
                .unwrap_or(default)
                .trim()
                .trim_end_matches('/')
                .to_string();
            if !base_url_ok(&url) {
                anyhow::bail!(
                    "{name} must be an https:// URL (http:// only for 127.0.0.1 or localhost); \
                     it is `{url}`"
                );
            }
            Ok(url)
        };
        Ok(Self {
            id: pick(ENV_ID_URL, DEFAULT_ID_URL)?,
            plugins: pick(ENV_PLUGINS_URL, DEFAULT_PLUGINS_URL)?,
        })
    }
}

/// `https://…`, or plain http to the loopback and nowhere else.
/// `http://localhost.example.com` is not the loopback.
pub fn base_url_ok(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if let Some(rest) = url.strip_prefix("https://") {
        return !rest.is_empty() && !rest.starts_with('/');
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    ["127.0.0.1", "localhost"].iter().any(|host| {
        rest.strip_prefix(host).is_some_and(|after| {
            after.is_empty() || after.starts_with(':') || after.starts_with('/')
        })
    })
}

// ── the calls ───────────────────────────────────────────────────────────────

/// An exchanged access token and the client that carries it.
pub struct Session {
    agent: ureq::Agent,
    plugins: String,
    access: Secret,
}

/// What a mint answered. `token` is the binding token: public once pushed.
pub struct Minted {
    pub token: String,
    /// The answer's other members (`ref`, `repository`, `minted_at`,
    /// `expires_at`), for `--json`.
    pub rest: Map<String, Value>,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent(concat!("astra-plugin/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// ID-78's exchange: the key for an access token of at most 300 s.
pub fn exchange(ep: &Endpoints, key: &Secret) -> Result<Session> {
    let agent = agent();
    let url = format!("{}/agent/v1/token", ep.id);
    let send = || {
        agent
            .post(&url)
            .send_form([("grant_type", GRANT_TYPE), ("key", key.expose())])
    };
    // One retry after a transport error and none after an answer: an answer
    // is the service's decision, and a second exchange would get the same one.
    let mut resp = match send() {
        Ok(r) => r,
        Err(first) => {
            tracing::debug!(error = %first, "agent-key exchange: transport error, retrying once");
            send().map_err(|e| transport(&url, e))?
        }
    };
    let status = resp.status().as_u16();
    let body: Value = read_json(&mut resp, &url)?;
    if status != 200 {
        return Err(exchange_refusal(status, &body, key));
    }
    let access = body
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| anyhow::anyhow!("{url} answered 200 without an access_token"))?;
    let token_type = body.get("token_type").and_then(Value::as_str).unwrap_or("");
    let expires_in = body.get("expires_in").and_then(Value::as_u64).unwrap_or(0);
    tracing::debug!(
        token_type,
        expires_in,
        "agent-key exchange: access token received"
    );
    Ok(Session {
        agent,
        plugins: ep.plugins.clone(),
        access: Secret(access.to_string()),
    })
}

impl Session {
    /// `POST /panel/bindings`: a binding token for `repository`. Never retried.
    pub fn mint(&self, repository: &str) -> Result<Minted> {
        let mut body = self.post(
            "/panel/bindings",
            json!({ "repository": repository }),
            repository,
        )?;
        if body.get("schema").and_then(Value::as_str) != Some(MINTED_SCHEMA) {
            anyhow::bail!(
                "The plugins service answered the mint with a document this CLI does not know \
                 (schema {:?}, expected {MINTED_SCHEMA}). Update astra-plugin.",
                body.get("schema").and_then(Value::as_str).unwrap_or("none")
            );
        }
        let token = match body.remove("token") {
            Some(Value::String(t)) => t,
            _ => anyhow::bail!("The plugins service answered the mint without a token."),
        };
        Ok(Minted { token, rest: body })
    }

    /// `POST /panel/submissions`: submit `repository@tag`. Never retried.
    pub fn submit(&self, repository: &str, tag: &str) -> Result<Map<String, Value>> {
        self.post(
            "/panel/submissions",
            json!({ "repository": repository, "tag": tag }),
            repository,
        )
    }

    fn post(&self, path: &str, body: Value, repository: &str) -> Result<Map<String, Value>> {
        let url = format!("{}{path}", self.plugins);
        let mut resp = self
            .agent
            .post(&url)
            .header("Authorization", &format!("Bearer {}", self.access.expose()))
            .send_json(&body)
            .map_err(|e| transport(&url, e))?;
        let status = resp.status().as_u16();
        let answer = read_json(&mut resp, &url)?;
        if !(200..300).contains(&status) {
            return Err(service_refusal(status, &answer, repository));
        }
        match answer {
            Value::Object(m) => Ok(m),
            _ => anyhow::bail!("{url} answered {status} with something other than a JSON object"),
        }
    }
}

/// The body as JSON, or `null` when it is empty or not JSON. The body itself
/// never reaches an error message: only the members this file picks out do.
fn read_json(resp: &mut ureq::http::Response<ureq::Body>, url: &str) -> Result<Value> {
    let text = resp
        .body_mut()
        .with_config()
        .limit(1 << 20)
        .read_to_string()
        .map_err(|e| transport(url, e))?;
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// A transport failure: exit 2, the CLI could not get an answer. ureq's
/// `Display` names the failure and never a request body.
fn transport(url: &str, e: ureq::Error) -> anyhow::Error {
    anyhow::anyhow!("Could not reach {url}: {e}")
}

/// A short, printable member of an error body. Anything that is not a plain
/// one-line string of sane length is dropped, so a service that echoed
/// something odd cannot make this CLI print it.
fn member<'a>(body: &'a Value, names: &[&str]) -> Option<&'a str> {
    names.iter().find_map(|n| {
        body.get(*n)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 500 && !s.chars().any(char::is_control))
    })
}

fn exchange_refusal(status: u16, body: &Value, key: &Secret) -> anyhow::Error {
    // No OAuth error document at all: not minice-id refusing the key, but an
    // address that is not its exchange — a wrong override, a proxy page.
    let Some(error) = member(body, &["error"]) else {
        return anyhow::anyhow!(
            "minice-id's exchange answered HTTP {status} without an OAuth error. If {ENV_ID_URL} \
             is set, check it."
        );
    };
    let description = member(body, &["error_description"])
        .map(|d| d.replace(key.expose(), "mak_…(redacted)"))
        .unwrap_or_default();
    let said = if description.is_empty() {
        error.to_string()
    } else {
        format!("{error}: {description}")
    };
    if status >= 500 {
        return anyhow::anyhow!(
            "minice-id could not exchange the agent key (HTTP {status}, {said}). Try again later."
        );
    }
    let hint = if status == 429 {
        "Too many exchanges this minute; wait and retry.".to_string()
    } else {
        format!(
            "The key is unknown, revoked or expired, or its account cannot use it. Check it on \
             the Minice site's key list, or make a new one:\n  {KEYS_DOCS_URL}"
        )
    };
    Rejected::err(format!(
        "minice-id refused the agent key (HTTP {status}) — {said}\n{hint}"
    ))
}

fn service_refusal(status: u16, body: &Value, repository: &str) -> anyhow::Error {
    let Some(code) = member(body, &["error", "code"]) else {
        return anyhow::anyhow!(
            "The plugins service answered HTTP {status} without an error code. If \
             {ENV_PLUGINS_URL} is set, check it; otherwise check the panel before you run this \
             again."
        );
    };
    let detail = member(body, &["error_description", "message", "detail"]);
    let said = match detail {
        Some(d) => format!("{code}: {d}"),
        None => code.to_string(),
    };
    if status >= 500 {
        return anyhow::anyhow!(
            "The plugins service failed (HTTP {status}, {said}). Nothing is known to have been \
             done; check the panel before you run this again."
        );
    }
    let plain = match code {
        "not_owner" => format!(
            "This agent key cannot do this for {repository}: either its scope does not cover \
             that repository, or a key cannot do this at all (a key mints bindings and submits \
             releases, nothing else). Widen the key's scope on the Minice site, or do it yourself \
             in the panel."
        ),
        _ if status == 401 => "The plugins service did not accept the exchanged token. Run the \
                               command again; if it persists, the key may have just been revoked."
            .to_string(),
        _ => "The plugins service refused this request; the code above is its reason.".to_string(),
    };
    Rejected::err(format!(
        "The plugins service refused (HTTP {status}) — {said}\n{plain}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "mak_AbCdEfGhIjKlMnOpQrStUvWxYz0123456789-_AbCdE";

    #[test]
    fn a_key_is_mak_and_43_base64url_characters() {
        assert_eq!(KEY.len(), 47);
        assert!(shape_ok(KEY));
        assert!(!shape_ok(&KEY[..46]), "42 characters");
        assert!(!shape_ok(&format!("{KEY}A")), "44 characters");
        assert!(
            !shape_ok(&KEY.replacen("mak_", "mk__", 1)),
            "another prefix"
        );
        assert!(
            !shape_ok(&KEY.replacen('-', "+", 1)),
            "base64, not base64url"
        );
        assert!(!shape_ok(&KEY.replacen('A', "=", 1)), "padding");
        assert!(!shape_ok(&KEY.replacen('b', "é", 1)), "non-ASCII");
        assert!(
            parse_key(&format!("  {KEY}\n")).is_ok(),
            "one line of stdin, trimmed"
        );
    }

    #[test]
    fn a_refused_key_is_not_repeated_back() {
        let wrong = &KEY[..46];
        let err = parse_key(wrong).expect_err("a 46-character key is refused");
        let msg = format!("{err:#} {err:?}");
        assert!(
            !msg.contains(&wrong[4..20]),
            "the refusal echoed the key: {msg}"
        );
        assert_eq!(
            crate::output::code_for(&err),
            1,
            "a bad key is the user's error, exit 1"
        );
    }

    #[test]
    fn a_secret_never_formats_as_its_value() {
        let s = parse_key(KEY).unwrap();
        for shown in [format!("{s}"), format!("{s:?}"), format!("{s:#?}")] {
            assert_eq!(shown, "mak_…(redacted)");
        }
        let in_context = anyhow::anyhow!("while holding {s:?}").context(format!("{s}"));
        assert!(!format!("{in_context:#} {in_context:?}").contains(&KEY[4..]));
    }

    #[test]
    fn an_override_is_https_or_the_loopback() {
        for ok in [
            "https://auth.example",
            "https://id.example:8443/base",
            "http://127.0.0.1:4000",
            "http://localhost",
            "http://localhost:8080/plugins/v1",
        ] {
            assert!(base_url_ok(ok), "{ok}");
        }
        for bad in [
            "http://auth.example",
            "http://localhost.evil.example",
            "http://127.0.0.1.evil.example",
            "ftp://127.0.0.1",
            "https://",
            "https:///path",
            "https://a b",
            "auth.example",
        ] {
            assert!(!base_url_ok(bad), "{bad}");
        }
    }
}
