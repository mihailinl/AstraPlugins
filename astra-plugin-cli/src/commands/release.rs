//! The part of `publish` that gets a release to exist: tag `HEAD`, push that
//! one tag, and wait for the GitHub Release the author's workflow makes of it.
//!
//! **What it writes, in full:** one lightweight tag, and one push of that tag
//! to `origin`, both after a question. It never commits, never pushes a branch,
//! and never moves, deletes or forces a tag: a tag somebody may already have
//! built from is a version, and the fix for a wrong one is the next version.
//!
//! Every step is skipped when it has already happened, so running `publish`
//! again after a timeout, a red workflow or a closed laptop resumes.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::github::{Github, ReadError, Release, Runs};
use crate::hprintln;
use crate::output::Rejected;

/// What to release, and from where.
pub struct Target<'a> {
    /// The git repository's root.
    pub root: &'a Path,
    pub plugin_dir: &'a Path,
    /// `owner/name` on GitHub.
    pub repo: &'a str,
    pub tag: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Do not ask before tagging and pushing.
    pub yes: bool,
    pub no_wait: bool,
    pub timeout: Duration,
}

/// What happened, for `--json`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Released {
    pub commit: String,
    /// This run pushed the tag.
    pub pushed: bool,
    /// The GitHub Release's page, when the run waited for it.
    pub release_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// There is nobody to ask.
    CannotAsk,
}

pub trait Clock {
    /// Time since the wait began.
    fn elapsed(&self) -> Duration;
    fn sleep(&mut self, d: Duration);
}

pub struct SystemClock(Instant);

impl SystemClock {
    pub fn new() -> Self {
        SystemClock(Instant::now())
    }
}

impl Clock for SystemClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&mut self, d: Duration) {
        std::thread::sleep(d)
    }
}

/// Ask on the terminal. The question goes to stderr, so stdout stays the
/// command's answer. `--json` is for a program, which cannot answer.
pub fn ask_on_terminal() -> Answer {
    if crate::output::json_mode() || !interactive() {
        return Answer::CannotAsk;
    }
    eprint!("Create this tag and push it? [y/N] ");
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(_) if matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") => Answer::Yes,
        _ => Answer::No,
    }
}

fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// Make `target.tag` exist on `origin` at `HEAD`, then wait for its release.
///
/// `before_asking` runs once, only when a tag is about to be made: it is where
/// the caller says what the author should know before a version is spent.
pub fn run(
    target: &Target<'_>,
    opts: Options,
    confirm: &mut dyn FnMut() -> Answer,
    before_asking: &mut dyn FnMut(),
    github: &mut dyn Github,
    clock: &mut dyn Clock,
) -> Result<Released> {
    let Target {
        root, repo, tag, ..
    } = *target;
    valid_tag(root, tag)?;
    let head = git_line(root, &["rev-parse", "--verify", "HEAD^{commit}"])
        .context("this repository has no commit yet: commit the plugin and push it first")?;
    let on_origin = remote_tag(root, tag)?;

    let mut pushed = false;
    match on_origin {
        Some(commit) if commit == head => {
            hprintln!("  Tag `{tag}` is already on origin at {}.", short(&head));
        }
        Some(commit) => return Err(taken("on origin", tag, &commit, &head)),
        None => {
            require_workflow(target.plugin_dir, tag)?;
            require_clean_and_pushed(root)?;
            let local = git_line(
                root,
                &[
                    "rev-parse",
                    "-q",
                    "--verify",
                    &format!("refs/tags/{tag}^{{commit}}"),
                ],
            )
            .ok();
            if let Some(commit) = local.as_deref()
                && commit != head
            {
                return Err(taken("in this checkout", tag, commit, &head));
            }

            before_asking();
            let subject = git_line(root, &["log", "-1", "--format=%s", &head])?;
            hprintln!("\n  About to release:");
            hprintln!("    repository  {repo}");
            hprintln!("    commit      {}  {subject}", short(&head));
            hprintln!(
                "    tag         {tag}  (created here and pushed to origin; nothing else is)\n"
            );
            let commands = format!(
                "{}git push origin refs/tags/{tag}",
                if local.is_some() {
                    String::new()
                } else {
                    format!("git tag {tag} {head}\n  ")
                }
            );
            match if opts.yes { Answer::Yes } else { confirm() } {
                Answer::Yes => {}
                Answer::No => anyhow::bail!("Nothing was tagged or pushed."),
                Answer::CannotAsk => anyhow::bail!(
                    "Nothing was tagged or pushed: there is no terminal to ask on. Release \
                     {repo} at {head} with `astra-plugin publish --yes`, or yourself:\n  {commands}"
                ),
            }
            if local.is_none() {
                git(root, &["tag", "--no-sign", "--", tag, &head])?;
            }
            let refspec = format!("refs/tags/{tag}:refs/tags/{tag}");
            // Explicitly nothing but this ref, whatever `push.followTags` or
            // `push.recurseSubmodules` say.
            git(
                root,
                &[
                    "push",
                    "--no-follow-tags",
                    "--recurse-submodules=no",
                    "origin",
                    &refspec,
                ],
            )
            .with_context(|| {
                format!("`{tag}` exists here and was not pushed; re-run `publish` to try again")
            })?;
            pushed = true;
            hprintln!("  Pushed `{tag}`.");
        }
    }

    let release_url = if opts.no_wait {
        None
    } else {
        Some(wait(repo, tag, &head, opts.timeout, github, clock)?)
    };
    Ok(Released {
        commit: head,
        pushed,
        release_url,
    })
}

/// How long to sleep after the `n`th look. Unauthenticated GitHub allows 60
/// requests an hour; this spends about 50 over the default half hour.
fn interval(n: u32, elapsed: Duration) -> Duration {
    Duration::from_secs(match () {
        _ if n < 4 => 15,
        _ if elapsed < Duration::from_secs(600) => 30,
        _ => 60,
    })
}

fn wait(
    repo: &str,
    tag: &str,
    commit: &str,
    timeout: Duration,
    github: &mut dyn Github,
    clock: &mut dyn Clock,
) -> Result<String> {
    let runs_page = format!("https://github.com/{repo}/actions");
    hprintln!("\n  Waiting for the release of `{tag}`. The workflow: {runs_page}");
    let mut n = 0u32;
    let mut said: Option<(String, Duration)> = None;
    loop {
        let mut pause = interval(n, clock.elapsed());
        let state = match github.release(tag) {
            Ok(Release::Ready { url }) => {
                hprintln!("  Released: {url}");
                return Ok(url);
            }
            Ok(Release::Missing) => "no release yet".to_string(),
            Ok(Release::Draft) => "the release is still a draft".to_string(),
            Ok(Release::NoBundle) => "the release has no .astraplugin asset yet".to_string(),
            Err(ReadError::RateLimited(d)) => {
                pause = d;
                format!(
                    "GitHub's rate limit; asking again in {}s (GITHUB_TOKEN raises it)",
                    d.as_secs()
                )
            }
            Err(ReadError::Transient(e)) => format!("could not ask GitHub ({e})"),
            Err(ReadError::Fatal(e)) => anyhow::bail!("{e}"),
        };
        // Every fourth look: a red workflow never makes a release, and half an
        // hour is a long time to find that out. A failure to ask is ignored,
        // the release itself is what is waited for.
        if n % 4 == 3
            && let Ok(Runs::Failed { url }) = github.runs(tag, commit)
        {
            return Err(Rejected::err(format!(
                "the workflow for `{tag}` failed: {url}\n\
                 If a re-run fixes it (a flaky runner), re-run it there and run `publish` again. If \
                 the code or the workflow has to change, commit, bump the version \
                 (`astra-plugin version <next>`) and publish that: `{tag}` stays where it is."
            )));
        }
        let elapsed = clock.elapsed();
        if said
            .as_ref()
            .is_none_or(|(s, at)| *s != state || elapsed - *at >= Duration::from_secs(60))
        {
            hprintln!(
                "  … {state} ({}s of {}s)",
                elapsed.as_secs(),
                timeout.as_secs()
            );
            said = Some((state.clone(), elapsed));
        }
        if elapsed >= timeout {
            anyhow::bail!(
                "no release of `{tag}` with a bundle after {}s ({state}).\n\
                 The workflow run: {runs_page}\n\
                 `astra-plugin publish` again resumes the wait; `--timeout <minutes>` lengthens it.",
                elapsed.as_secs()
            );
        }
        clock.sleep(pause.min(timeout - elapsed));
        n += 1;
    }
}

fn taken(place: &str, tag: &str, at: &str, head: &str) -> anyhow::Error {
    Rejected::err(format!(
        "tag `{tag}` already exists {place} at {}, and HEAD is {}. A published tag is never moved: \
         bump the version (`astra-plugin version <next>`), commit, push and publish again. To \
         finish releasing the tagged commit instead, check it out and re-run.",
        short(at),
        short(head)
    ))
}

/// A tag name that is safe to put in a refspec, a URL and a shell line an
/// author copies.
fn valid_tag(root: &Path, tag: &str) -> Result<()> {
    let plain = !tag.starts_with('-')
        && tag.len() <= 200
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+/".contains(c));
    if !plain || git(root, &["check-ref-format", &format!("refs/tags/{tag}")]).is_err() {
        return Err(Rejected::err(format!(
            "`{tag}` is not a usable release tag name"
        )));
    }
    Ok(())
}

/// Some workflow has to start on this tag, or pushing it releases nothing and
/// spends the version. Any workflow counts, not only `init-ci`'s.
fn require_workflow(plugin_dir: &Path, tag: &str) -> Result<()> {
    let mut files: Vec<PathBuf> = crate::commands::init_ci::workflows_dir(plugin_dir)
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "yml" || e == "yaml"))
        .collect();
    files.sort();
    let starts = files.iter().any(|path| {
        let Ok(text) = std::fs::read_to_string(path) else {
            return false;
        };
        let wf = crate::commands::init_ci::parse_release_workflow(&text);
        // An empty list is a `tags:` written as a block, which this reader does
        // not take apart: give it the benefit of the doubt.
        wf.tag_trigger
            && (wf.tag_globs.is_empty()
                || wf
                    .tag_globs
                    .iter()
                    .any(|g| crate::commands::validate::glob_can_match(g, tag)))
    });
    if !starts {
        anyhow::bail!(
            "no workflow in .github/workflows starts on the tag `{tag}` (`on: push: tags:`), so \
             pushing it would release nothing — run `astra-plugin init-ci`, commit and push."
        );
    }
    Ok(())
}

fn require_clean_and_pushed(root: &Path) -> Result<()> {
    let dirty = git(root, &["status", "--porcelain"])?;
    if !dirty.trim().is_empty() {
        anyhow::bail!(
            "the working tree has uncommitted changes, so the tag would not be what you see here. \
             Commit or remove them first:\n{}",
            dirty.lines().take(10).collect::<Vec<_>>().join("\n")
        );
    }
    let upstream = git_line(
        root,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )
    .map_err(|_| {
        anyhow::anyhow!(
            "HEAD has no upstream branch. Push the branch first: `git push -u origin HEAD`"
        )
    })?;
    if git(root, &["merge-base", "--is-ancestor", "HEAD", "@{u}"]).is_err() {
        anyhow::bail!("HEAD is not pushed to {upstream} yet: `git push`, then publish again");
    }
    Ok(())
}

/// The commit `origin` has under this tag, peeled when the tag is annotated.
fn remote_tag(root: &Path, tag: &str) -> Result<Option<String>> {
    let plain = format!("refs/tags/{tag}");
    let peeled = format!("{plain}^{{}}");
    let out = git(root, &["ls-remote", "origin", &plain, &peeled])
        .context("could not ask `origin` which tags it has")?;
    Ok(crate::commands::init_ci::pick_sha(&out))
}

/// `git -C root <args>`, as an argument vector. The error carries git's own
/// stderr.
fn git(root: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(args);
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ] {
        cmd.env_remove(var);
    }
    if !interactive() {
        // A credential prompt nobody can see is a hang.
        cmd.env("GIT_TERMINAL_PROMPT", "0");
    }
    let out = cmd
        .output()
        .context("Failed to run `git` — is it installed?")?;
    if !out.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git_line(root: &Path, args: &[&str]) -> Result<String> {
    Ok(git(root, args)?.trim().to_string())
}

fn short(sha: &str) -> &str {
    sha.get(..10).unwrap_or(sha)
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
