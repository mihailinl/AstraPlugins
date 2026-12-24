//! The agent key end to end: the real binary against a fake minice-id and a
//! fake plugins service on 127.0.0.1 (contract ID-78; neither service is
//! deployed with these doors yet, so nothing here can reach a real one).
//!
//! The fake is a dozen lines of `TcpListener` rather than a crate: C26 reads
//! `Cargo.lock`, dev-dependencies included, and an HTTP server pulled in for a
//! test is still an HTTP crate in the lockfile.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};

const KEY: &str = "mak_q7Hf2Lw9ZkP0xN3vR8sT1bC4dE6gJ5mY-aU_iO2eW8r";
const ACCESS: &str = "eyJhbGciOiJFZERTQSJ9.at-9f3K2pQ7wX1zL8mN4vB6cR0tY5uH";
const MINTED: &str = "k3Vq9ZtW2xLr8NfBcY5pHdM7";

// ── the fake ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Req {
    path: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Req {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// `(status, body)`; status 0 closes the connection without an answer.
type Reply = (u16, String);

struct Fake {
    base: String,
    seen: Arc<Mutex<Vec<Req>>>,
}

impl Fake {
    /// Each route answers its replies in order, the last one for ever after.
    fn start(routes: Vec<(&'static str, Vec<Reply>)>) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let routes = Arc::new(Mutex::new(routes));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let Some(req) = read_request(&mut stream) else {
                    continue;
                };
                let reply = {
                    let mut routes = routes.lock().unwrap();
                    match routes.iter_mut().find(|(p, _)| req.path.ends_with(p)) {
                        Some((_, replies)) if replies.len() > 1 => replies.remove(0),
                        Some((_, replies)) => replies[0].clone(),
                        None => (404, r#"{"error":"no_such_door"}"#.into()),
                    }
                };
                log.lock().unwrap().push(req);
                if reply.0 == 0 {
                    drop(stream);
                    continue;
                }
                let _ = write!(
                    stream,
                    "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    reply.0,
                    reply.1.len(),
                    reply.1
                );
            }
        });
        Fake { base, seen }
    }

    fn seen(&self) -> Vec<Req> {
        self.seen.lock().unwrap().clone()
    }

    fn calls_to(&self, path: &str) -> Vec<Req> {
        self.seen()
            .into_iter()
            .filter(|r| r.path.ends_with(path))
            .collect()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<Req> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_string();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':')?;
        headers.push((k.trim().to_string(), v.trim().to_string()));
    }
    let get = |n: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(n))
            .map(|(_, v)| v.clone())
    };
    let mut body = Vec::new();
    if let Some(len) = get("content-length").and_then(|v| v.parse::<usize>().ok()) {
        body.resize(len, 0);
        reader.read_exact(&mut body).ok()?;
    } else if get("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        loop {
            line.clear();
            reader.read_line(&mut line).ok()?;
            let n = usize::from_str_radix(line.trim(), 16).ok()?;
            let mut chunk = vec![0; n + 2];
            reader.read_exact(&mut chunk).ok()?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..n]);
        }
    }
    Some(Req {
        path,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn token_ok() -> Reply {
    (
        200,
        format!(r#"{{"access_token":"{ACCESS}","token_type":"Bearer","expires_in":300}}"#),
    )
}

fn minted_ok() -> Reply {
    (
        200,
        format!(
            r#"{{"schema":"astra.plugins.panel-binding-minted/1","token":"{MINTED}","ref":"bnd_01","repository":"you/chess","minted_at":"2026-12-01T10:00:00Z","expires_at":"2026-12-31T10:00:00Z"}}"#
        ),
    )
}

fn submitted_ok() -> Reply {
    (
        200,
        r#"{"submission":{"id":"sub_7Qx","state":"queued","repository":"you/chess","tag":"v0.1.0"}}"#
            .into(),
    )
}

// ── the plugin and the binary ───────────────────────────────────────────────

/// A git repository whose `origin` is `you/chess`, holding a minimal plugin.
fn plugin_repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("astra-agent-key-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        "[plugin]\nid = \"chess\"\nname = \"Chess\"\nversion = \"0.1.0\"\n\
         description = \"Plays chess against a local bot\"\n\n\
         [entry]\ncommand = \"./chess\"\n\n[capabilities]\ntools = true\n",
    )
    .unwrap();
    std::fs::write(dir.join("chess"), "").unwrap();
    for args in [
        &["init", "-q"][..],
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/you/chess.git",
        ][..],
    ] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .status()
            .unwrap();
        assert!(ok.success(), "git {args:?}");
    }
    dir
}

/// Make `dir` a plugin whose `v0.1.0` is already released: committed, tagged,
/// and on an `origin` this test can reach. `publish` then has nothing to tag
/// (`commands/release_tests.rs` covers that half) and, with `--no-wait`,
/// nothing to ask GitHub, so what is left is the submission.
fn released(dir: &Path) {
    let origin = dir.with_extension("origin");
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(ok.success(), "git {args:?}");
    };
    let _ = std::fs::remove_dir_all(&origin);
    git(&["init", "-q", "--bare", origin.to_str().unwrap()]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "--allow-empty", "-m", "plugin"]);
    git(&["remote", "set-url", "origin", origin.to_str().unwrap()]);
    git(&["tag", "v0.1.0"]);
    git(&["push", "-q", "origin", "v0.1.0"]);
}

/// `publish` of a [`released`] plugin. `origin` is now a local path, so the
/// repository is named.
const PUBLISH_RELEASED: [&str; 5] = ["--no-wait", "--repo", "you/chess", "--tag", "v0.1.0"];

/// The CLI with only this test's environment for the parts that matter.
fn cli(fake: &Fake, dir: &Path, key_in_env: bool) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_astra-plugin"));
    c.current_dir(dir)
        .env("ASTRA_ID_URL", &fake.base)
        .env("ASTRA_PLUGINS_URL", format!("{}/plugins/v1", fake.base))
        .env_remove("ASTRA_AGENT_KEY")
        .env_remove("RUST_LOG")
        .env("NO_PROXY", "*")
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env_remove("ALL_PROXY")
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("all_proxy")
        .stdin(Stdio::null());
    if key_in_env {
        c.env("ASTRA_AGENT_KEY", KEY);
    }
    c
}

fn run(mut c: Command) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = c.output().unwrap();
    (
        status.code().unwrap_or(-1),
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn publish(fake: &Fake, dir: &Path, extra: &[&str]) -> (i32, String, String) {
    released(dir);
    let mut c = cli(fake, dir, true);
    c.args(["publish", ".", "--agent-key"])
        .args(PUBLISH_RELEASED)
        .args(extra);
    run(c)
}

// ── the exchange ────────────────────────────────────────────────────────────

/// The exchange is ID-78's form, and the access token is what the next call
/// carries — nothing else, and no CSRF header.
#[test]
fn publish_exchanges_the_key_and_submits_repo_and_tag() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/submissions", vec![submitted_ok()]),
    ]);
    let dir = plugin_repo("submit");
    let (code, out, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("submission sub_7Qx, state queued"), "{out}");

    let ex = fake.calls_to("/agent/v1/token");
    assert_eq!(ex.len(), 1);
    assert_eq!(
        ex[0].header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        ex[0].body,
        format!("grant_type=urn%3Aminice%3Aagent-key&key={KEY}")
    );

    let sub = fake.calls_to("/panel/submissions");
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].path, "/plugins/v1/panel/submissions");
    assert_eq!(
        sub[0].header("authorization"),
        Some(format!("Bearer {ACCESS}").as_str())
    );
    let body: serde_json::Value = serde_json::from_str(&sub[0].body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"repository": "you/chess", "tag": "v0.1.0"})
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--json` carries the service's answer member for member.
#[test]
fn publish_json_carries_the_answer() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/submissions", vec![submitted_ok()]),
    ]);
    let dir = plugin_repo("json");
    let (code, out, err) = publish(&fake, &dir, &["--json"]);
    assert_eq!(code, 0, "{out}\n{err}");
    let doc: serde_json::Value = serde_json::from_str(&out).expect("one JSON document");
    assert_eq!(doc["command"], "publish");
    assert_eq!(doc["submission"]["id"], "sub_7Qx");
    assert_eq!(doc["submission"]["state"], "queued");
    assert_eq!(doc["url"], serde_json::Value::Null);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_refused_exchange_shows_the_code_and_description() {
    let fake = Fake::start(vec![(
        "/agent/v1/token",
        vec![(
            422,
            r#"{"error":"invalid_grant","error_description":"the key is revoked"}"#.into(),
        )],
    )]);
    let dir = plugin_repo("ex422");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 1, "a refusal is the user's error class: {err}");
    assert!(err.contains("invalid_grant: the key is revoked"), "{err}");
    assert!(
        fake.calls_to("/panel/submissions").is_empty(),
        "no submission after a refusal"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rate_limited_exchange_says_wait() {
    let fake = Fake::start(vec![(
        "/agent/v1/token",
        vec![(
            429,
            r#"{"error":"slow_down","error_description":"10 per minute"}"#.into(),
        )],
    )]);
    let dir = plugin_repo("ex429");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("slow_down: 10 per minute"), "{err}");
    assert!(
        err.contains("Too many exchanges this minute; wait and retry."),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A connection dropped after the request went out is not repeated, for the
/// exchange or a submission: the server may have acted. (A refused connection,
/// which certainly did not, is retried once: `never_sent`'s unit test.)
#[test]
fn nothing_is_retried_after_a_drop() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![(0, String::new()), token_ok()]),
        (
            "/panel/submissions",
            vec![(0, String::new()), submitted_ok()],
        ),
    ]);
    let dir = plugin_repo("retry");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(
        code, 2,
        "no answer is the CLI's failure, not the user's: {err}"
    );
    assert_eq!(
        fake.calls_to("/agent/v1/token").len(),
        1,
        "exchange not repeated after a drop"
    );
    assert_eq!(fake.calls_to("/panel/submissions").len(), 0);
    let _ = std::fs::remove_dir_all(&dir);

    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        (
            "/panel/submissions",
            vec![(0, String::new()), submitted_ok()],
        ),
    ]);
    let dir = plugin_repo("retry2");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 2, "{err}");
    assert_eq!(
        fake.calls_to("/panel/submissions").len(),
        1,
        "submission never retried"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ── the key itself ──────────────────────────────────────────────────────────

/// A wrong shape is refused before any call, and not repeated back.
#[test]
fn a_malformed_key_makes_no_call() {
    let fake = Fake::start(vec![("/agent/v1/token", vec![token_ok()])]);
    let dir = plugin_repo("shape");
    let bad = &KEY[..40];
    let mut c = cli(&fake, &dir, false);
    c.env("ASTRA_AGENT_KEY", bad)
        .args(["publish", ".", "--tag", "v0.1.0", "--agent-key"]);
    let (code, out, err) = run(c);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("not an agent key"), "{err}");
    assert!(
        !format!("{out}{err}").contains(&bad[4..]),
        "the refusal echoed the key: {err}"
    );
    assert!(
        fake.seen().is_empty(),
        "a malformed key reached the network"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dry_run_wins_over_a_key() {
    let fake = Fake::start(vec![("/agent/v1/token", vec![token_ok()])]);
    let dir = plugin_repo("dry");
    let _ = publish(&fake, &dir, &["--dry-run"]);
    assert!(fake.seen().is_empty(), "--dry-run touched the network");
    let _ = std::fs::remove_dir_all(&dir);
}

/// ID-78: not in stdout, not in stderr, not in a `RUST_LOG=trace` — and not
/// in pieces either: ureq's wire trace prints 16 bytes to a row, so a whole
/// key never appears while every part of it does.
#[test]
fn rust_log_trace_shows_neither_the_key_nor_the_access_token() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/submissions", vec![submitted_ok()]),
    ]);
    let dir = plugin_repo("trace");
    released(&dir);
    let mut c = cli(&fake, &dir, true);
    c.env("RUST_LOG", "trace")
        .args(["publish", ".", "--agent-key"])
        .args(PUBLISH_RELEASED);
    let (code, out, err) = run(c);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(
        err.contains("TRACE") || err.contains("DEBUG"),
        "RUST_LOG=trace printed nothing: {err}"
    );
    let all = format!("{out}\n{err}");
    for secret in [&KEY[4..], ACCESS] {
        for piece in secret.as_bytes().windows(10) {
            let piece = std::str::from_utf8(piece).unwrap();
            assert!(
                !all.contains(piece),
                "`{piece}` of a secret is in the output:\n{all}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// ── the service's refusals ──────────────────────────────────────────────────

/// The service may say `not_owner` with 403 or 422; the user must read the
/// same sentence either way.
#[test]
fn not_owner_says_the_scope_does_not_cover_it() {
    for status in [403, 422] {
        let fake = Fake::start(vec![
            ("/agent/v1/token", vec![token_ok()]),
            (
                "/panel/submissions",
                vec![(status, r#"{"error":"not_owner"}"#.into())],
            ),
        ]);
        let dir = plugin_repo(&format!("owner{status}"));
        let (code, _, err) = publish(&fake, &dir, &[]);
        assert_eq!(code, 1, "{status}: {err}");
        assert!(err.contains("not_owner"), "{status}: {err}");
        assert!(
            err.contains("its scope does not cover that repository"),
            "{status}: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ── init-ci --agent-key ─────────────────────────────────────────────────────

/// The key on stdin, a mint for `origin`, and the line `--binding` writes.
#[test]
fn init_ci_mints_for_origin_and_writes_the_line() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/bindings", vec![minted_ok()]),
    ]);
    let dir = plugin_repo("mint");
    let mut c = cli(&fake, &dir, false);
    c.args(["init-ci", "--agent-key"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    writeln!(child.stdin.take().unwrap(), "{KEY}").unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output().unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr),
    );
    assert!(status.success(), "{out}\n{err}");

    let file = std::fs::read_to_string(dir.join(".well-known/astra-plugin-owner")).unwrap();
    assert_eq!(
        file.lines().next(),
        Some(format!("astra-binding: {MINTED}").as_str())
    );
    assert!(
        out.contains(&format!("line 1   astra-binding: {MINTED}")),
        "{out}"
    );

    let mint = fake.calls_to("/panel/bindings");
    assert_eq!(mint.len(), 1);
    assert_eq!(
        mint[0].header("authorization"),
        Some(format!("Bearer {ACCESS}").as_str())
    );
    let body: serde_json::Value = serde_json::from_str(&mint[0].body).unwrap();
    assert_eq!(body, serde_json::json!({"repository": "you/chess"}));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Plain `init-ci` with a key in the environment still writes the workflow:
/// the environment variable selects the mint only with `--agent-key`.
#[test]
fn init_ci_without_the_flag_does_not_mint() {
    let fake = Fake::start(vec![("/agent/v1/token", vec![token_ok()])]);
    let dir = plugin_repo("noflag");
    let mut c = cli(&fake, &dir, true);
    c.args([
        "init-ci",
        "--ref",
        "0123456789abcdef0123456789abcdef01234567",
    ]);
    let (code, out, err) = run(c);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(dir.join(".github/workflows/release.yml").is_file());
    assert!(fake.seen().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// ── review round: the flag, argv, redaction, the proxy ─────────────────────

/// The key exported for an agent must not turn an author's own `publish`
/// into a submission: without `--agent-key` it is the panel's page, as ever.
/// Linux only, because a plain `publish` opens a browser and this replaces
/// `xdg-open` on `PATH` with one that does nothing.
#[cfg(target_os = "linux")]
#[test]
fn the_variable_alone_does_not_submit() {
    use std::os::unix::fs::PermissionsExt;
    let fake = Fake::start(vec![("/agent/v1/token", vec![token_ok()])]);
    let dir = plugin_repo("envonly");
    let bin = dir.join("fake-bin");
    std::fs::create_dir_all(&bin).unwrap();
    let opener = bin.join("xdg-open");
    std::fs::write(&opener, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&opener, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut c = cli(&fake, &dir, true);
    released(&dir);
    c.env("PATH", path)
        .args(["publish", "."])
        .args(PUBLISH_RELEASED);
    let (code, out, err) = run(c);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("/_/submit?repo=you/chess&tag=v0.1.0"), "{out}");
    assert!(
        fake.seen().is_empty(),
        "ASTRA_AGENT_KEY alone reached the network"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A key typed into argv — as PATH or as `--agent-key=` — is refused before
/// clap, and never printed back, `--json` or not.
#[test]
fn a_key_on_the_command_line_is_refused_and_not_echoed() {
    let fake = Fake::start(vec![("/agent/v1/token", vec![token_ok()])]);
    let dir = plugin_repo("argv");
    let eq = format!("--agent-key={KEY}");
    for args in [
        vec!["publish", "--agent-key", KEY],
        vec!["publish", eq.as_str()],
        vec!["--json", "publish", "--agent-key", KEY],
        vec!["publish", eq.as_str(), "--json"],
    ] {
        let mut c = cli(&fake, &dir, false);
        c.args(&args);
        let (code, out, err) = run(c);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(err.contains("looks like an agent key"), "{args:?}: {err}");
        assert!(
            !format!("{out}{err}").contains(&KEY[4..14]),
            "{args:?} echoed the key: {out}{err}"
        );
    }
    assert!(fake.seen().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// minice-id repeating the key back, in `error` or `error_description`, and
/// the plugins service repeating the access token, are printed redacted.
#[test]
fn a_secret_a_service_repeats_is_redacted() {
    let fake = Fake::start(vec![(
        "/agent/v1/token",
        vec![(
            422,
            format!(r#"{{"error":"bad_{KEY}","error_description":"got {KEY}"}}"#),
        )],
    )]);
    let dir = plugin_repo("redact-ex");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("bad_mak_…(redacted): got mak_…(redacted)"),
        "{err}"
    );
    assert!(!err.contains(&KEY[4..]), "{err}");
    let _ = std::fs::remove_dir_all(&dir);

    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        (
            "/panel/submissions",
            vec![(
                403,
                format!(r#"{{"error":"not_owner","message":"bearer {ACCESS}"}}"#),
            )],
        ),
    ]);
    let dir = plugin_repo("redact-svc");
    let (code, _, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("not_owner: bearer mak_…(redacted)"), "{err}");
    assert!(!err.contains(ACCESS), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Plain http goes only to the loopback, and there a proxy from the
/// environment would be the one hop off the machine, with the key in clear.
#[test]
fn loopback_http_ignores_the_proxy() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/submissions", vec![submitted_ok()]),
    ]);
    let proxy = Fake::start(vec![]);
    let dir = plugin_repo("proxy");
    let mut c = cli(&fake, &dir, true);
    c.env_remove("NO_PROXY").env_remove("no_proxy");
    for var in [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        c.env(var, &proxy.base);
    }
    released(&dir);
    c.args(["publish", ".", "--agent-key"])
        .args(PUBLISH_RELEASED);
    let (code, out, err) = run(c);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(proxy.seen().is_empty(), "the proxy saw {:?}", proxy.seen());
    assert_eq!(fake.calls_to("/agent/v1/token").len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plain `publish` with `--json` and nobody to ask: one document or none,
/// nothing tagged, and a non-zero exit that carries the commands.
#[test]
fn publish_without_a_terminal_or_yes_tags_nothing() {
    let fake = Fake::start(vec![]);
    let dir = plugin_repo("unattended");
    released(&dir);
    std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    std::fs::write(
        dir.join(".github/workflows/release.yml"),
        "on:\n  push:\n    tags: [\"v*\"]\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        std::fs::read_to_string(dir.join("plugin.toml"))
            .unwrap()
            .replace("0.1.0", "0.2.0"),
    )
    .unwrap();
    for args in [
        &["add", "-A"][..],
        &["commit", "-q", "-m", "0.2.0"][..],
        &["push", "-q", "-u", "origin", "HEAD"][..],
    ] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(ok.success(), "git {args:?}");
    }
    let mut c = cli(&fake, &dir, false);
    c.args(["publish", ".", "--repo", "you/chess", "--json"]);
    let (code, out, err) = run(c);
    assert_eq!(code, 2, "{out}\n{err}");
    assert!(out.is_empty(), "no half document: {out}");
    assert!(err.contains("git push origin refs/tags/v0.2.0"), "{err}");
    let tags = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["tag", "--list", "v0.2.0"])
        .output()
        .unwrap();
    assert!(tags.stdout.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("origin"));
}

/// A release that is out cannot be changed by fixing a warning, so a warning
/// does not stop its submission.
#[test]
fn a_released_tag_is_submitted_despite_a_warning() {
    let fake = Fake::start(vec![
        ("/agent/v1/token", vec![token_ok()]),
        ("/panel/submissions", vec![submitted_ok()]),
    ]);
    let dir = plugin_repo("warned");
    // A second version of the plugin's own that disagrees: a warning.
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"chess\"\nversion = \"9.9.9\"\n",
    )
    .unwrap();
    let (code, out, err) = publish(&fake, &dir, &[]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("WARN:"), "the fixture warns: {out}");
    assert_eq!(fake.calls_to("/panel/submissions").len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("origin"));
}
