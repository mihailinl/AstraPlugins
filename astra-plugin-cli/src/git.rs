//! `git` as `publish` runs it: in the author's repository, as an argument
//! vector, and without what the CLI itself was handed.

use std::io::IsTerminal;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};

/// Variables `git`, and every hook, helper and ssh command it starts, must not
/// inherit: the first four would point it at another repository, and the last
/// is the author's agent key, which is for the plugins service alone.
const SCRUBBED: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    crate::agent_key::ENV_KEY,
];

/// Whether there is a terminal to put a question on.
pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// `git -C dir <args>`.
pub fn command(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    for var in SCRUBBED {
        cmd.env_remove(var);
    }
    if !interactive() {
        // A credential prompt nobody can see is a hang.
        cmd.env("GIT_TERMINAL_PROMPT", "0");
    }
    cmd
}

/// Run it. The error carries git's own stderr, with no credential in it.
pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = command(dir, args)
        .output()
        .context("Failed to run `git` — is it installed?")?;
    if !out.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.first().copied().unwrap_or_default(),
            redact(String::from_utf8_lossy(&out.stderr).trim())
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn git_line(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(git(dir, args)?.trim().to_string())
}

/// A remote URL without its `user[:password]@`. A token is often kept there,
/// so every remote URL that is printed goes through this.
pub fn without_userinfo(url: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (Some(s), r),
        None => (None, url),
    };
    // The authority of a URL ends at the first `/`; of `user@host:path`, at the
    // first `:` after the `@`, so there the whole first segment is searched.
    let end = rest.find('/').unwrap_or(rest.len());
    let rest = match rest[..end].rfind('@') {
        Some(at) => &rest[at + 1..],
        None => rest,
    };
    match scheme {
        Some(s) => format!("{s}://{rest}"),
        None => rest.to_string(),
    }
}

/// [`without_userinfo`] for every `scheme://…` word of a message.
pub fn redact(text: &str) -> String {
    text.split_inclusive(|c: char| c.is_whitespace() || c == '\'' || c == '"')
        .map(|word| {
            if word.contains("://") {
                without_userinfo(word)
            } else {
                word.to_string()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_is_not_handed_the_agent_key_or_another_repository() {
        let cmd = command(Path::new("."), &["status"]);
        for var in ["ASTRA_AGENT_KEY", "GIT_DIR", "GIT_WORK_TREE"] {
            assert!(
                cmd.get_envs().any(|(k, v)| k == var && v.is_none()),
                "{var} reaches git"
            );
        }
    }

    #[test]
    fn no_credential_survives_into_what_is_printed() {
        for (url, shown) in [
            (
                "https://you:ghp_secret@github.com/you/x",
                "https://github.com/you/x",
            ),
            ("https://ghp_secret@example.com", "https://example.com"),
            ("ssh://git:pw@host:22/a@b/c.git", "ssh://host:22/a@b/c.git"),
            ("git@github.com:you/x.git", "github.com:you/x.git"),
            ("/srv/git/x.git", "/srv/git/x.git"),
        ] {
            assert_eq!(without_userinfo(url), shown);
        }
        assert_eq!(
            redact("fatal: unable to access 'https://u:s3cret@github.com/a/b/': 403"),
            "fatal: unable to access 'https://github.com/a/b/': 403"
        );
    }
}
