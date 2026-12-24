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

use std::io::Write;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::commands::publish::parse_remote;
use crate::git::{git, git_line, interactive, without_userinfo};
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
    /// The tag `plugin.toml`'s version releases under. No other is ever made.
    pub version_tag: &'a str,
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
    /// A workflow run of the released tag that failed, so assets may be missing.
    pub failed_run: Option<String>,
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
        root,
        repo,
        tag,
        version_tag,
        ..
    } = *target;
    let on_origin = on_origin(root, repo, tag)?;
    let head = git_line(root, &["rev-parse", "--verify", "HEAD^{commit}"])
        .context("this repository has no commit yet: commit the plugin and push it first")?;

    let mut pushed = false;
    match on_origin {
        Some(commit) if commit == head => {
            hprintln!("  Tag `{tag}` is already on origin at {}.", short(&head));
        }
        Some(commit) => return Err(taken("on origin", tag, &commit, &head)),
        None => {
            if tag != version_tag {
                return Err(Rejected::err(format!(
                    "origin has no tag `{tag}`, and `publish` only makes `{version_tag}`, the tag \
                     of the version in plugin.toml. Drop --tag, or set the version with \
                     `astra-plugin version <semver>`."
                )));
            }
            require_workflow(target.plugin_dir, tag)?;
            require_clean_and_pushed(root)?;
            let elsewhere = push_destination(root, repo)?;
            if let Some(url) = &elsewhere
                && opts.yes
            {
                anyhow::bail!(
                    "Nothing was tagged or pushed: `origin` pushes to {url}, which is not \
                     recognisably github.com/{repo}. Run `publish` without --yes and confirm, or \
                     push the tag yourself."
                );
            }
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
                return Err(Rejected::err(format!(
                    "tag `{tag}` already exists in this checkout at {}, and HEAD is {}. origin \
                     has no such tag, so it was never published: `git tag -d {tag}`, then publish \
                     again.",
                    short(commit),
                    short(&head)
                )));
            }

            before_asking();
            let subject = git_line(root, &["log", "-1", "--format=%s", &head])?;
            hprintln!("\n  About to release:");
            hprintln!("    repository  {repo}");
            if let Some(url) = &elsewhere {
                hprintln!("    pushes to   {url}");
            }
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
                     {repo} at {head}{}:\n  {commands}",
                    match &elsewhere {
                        None => " with `astra-plugin publish --yes`, or yourself".to_string(),
                        Some(url) => format!(" yourself (`origin` pushes to {url})"),
                    }
                ),
            }
            let created = local.is_none();
            if created {
                git(root, &["tag", "--no-sign", "--", tag, &head])?;
            }
            let name = format!("refs/tags/{tag}");
            let refspec = format!("{name}:{name}");
            // Explicitly nothing but this ref, whatever `push.followTags` or
            // `push.recurseSubmodules` say.
            let push = git(
                root,
                &[
                    "push",
                    "--no-follow-tags",
                    "--recurse-submodules=no",
                    "origin",
                    &refspec,
                ],
            );
            if let Err(e) = push {
                // The transport can fail after `origin` took the ref, so what
                // happened is asked and not assumed.
                match remote_tag(root, tag) {
                    Ok(Some(commit)) if commit == head => {
                        hprintln!("  `git push` reported an error, and origin has the tag.");
                    }
                    Ok(there) => {
                        // Left behind, the next run after a fix would find a tag
                        // at another commit and ask for a version nobody has
                        // spent. Only the tag made above, and only while it is
                        // still the one made.
                        if created {
                            let _ = git(root, &["update-ref", "-d", &name, &head]);
                        }
                        if let Some(commit) = there {
                            return Err(taken("on origin", tag, &commit, &head));
                        }
                        return Err(e.context(if created {
                            format!(
                                "the push of `{tag}` failed, and the tag this run made was \
                                 removed again"
                            )
                        } else {
                            format!("`{tag}` was not pushed; it is still in this checkout")
                        }));
                    }
                    Err(_) => {
                        return Err(e.context(format!(
                            "the push of `{tag}` failed and origin could not be asked whether it \
                             has the tag, so the result is unknown. The tag stays in this \
                             checkout; running `astra-plugin publish` again is safe"
                        )));
                    }
                }
            }
            pushed = true;
            hprintln!("  Pushed `{tag}`.");
        }
    }

    let (release_url, failed_run) = if opts.no_wait {
        (None, None)
    } else {
        let (url, failed) = wait(repo, tag, &head, opts.timeout, github, clock)?;
        (Some(url), failed)
    };
    Ok(Released {
        commit: head,
        pushed,
        release_url,
        failed_run,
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
) -> Result<(String, Option<String>)> {
    let runs_page = format!("https://github.com/{repo}/actions");
    hprintln!("\n  Waiting for the release of `{tag}`. The workflow: {runs_page}");
    let mut n = 0u32;
    let mut said: Option<(String, Duration)> = None;
    loop {
        let mut pause = interval(n, clock.elapsed());
        let mut released = false;
        let state = match github.release(tag) {
            // A matrix may upload into a public release one leg at a time, so
            // a bundle being there is not all of them being there. A failure to
            // ask about the workflow does not hold a release that is.
            Ok(Release::Ready { url }) => match github.runs(tag, commit) {
                Ok(Runs::Running) => {
                    released = true;
                    "released, and the workflow is still running".to_string()
                }
                Ok(Runs::Failed { url: run }) => {
                    hprintln!(
                        "  released, but a workflow for this tag failed: {run}; a platform may be \
                         missing\n  {url}"
                    );
                    return Ok((url, Some(run)));
                }
                _ => {
                    hprintln!("  Released: {url}");
                    return Ok((url, None));
                }
            },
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
            && !released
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
                "no finished release of `{tag}` with a bundle after {}s ({state}).\n\
                 The workflow run: {runs_page}\n\
                 `astra-plugin publish` again resumes the wait; `--timeout <minutes>` lengthens it. If \
                 the workflow is parked (on an approval, say) and the release is already out, \
                 `--no-wait` gets past it.",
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
         finish releasing the tagged commit instead: `git fetch origin tag {tag} && git checkout \
         {tag}`, then publish again.",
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
    if !crate::commands::init_ci::some_workflow_starts_on(plugin_dir, tag) {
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
    if !on_origin_branch(root)? {
        anyhow::bail!(
            "HEAD is not pushed to any branch of origin yet, and a tag would publish it: \
             `git push -u origin HEAD`, then publish again"
        );
    }
    Ok(())
}

/// Whether a branch `origin` has **now** contains `HEAD`. Not the upstream,
/// which may be another remote or a local branch, and not the tracking refs,
/// which remember a branch as it was before somebody rewrote it.
fn on_origin_branch(root: &Path) -> Result<bool> {
    let listed = git(root, &["ls-remote", "--heads", "origin"])
        .context("could not ask `origin` which branches it has")?;
    let heads: Vec<(&str, &str)> = listed.lines().filter_map(|l| l.split_once('\t')).collect();
    let contained = || {
        heads
            .iter()
            .any(|(sha, _)| git(root, &["merge-base", "--is-ancestor", "HEAD", sha]).is_ok())
    };
    if contained() {
        return Ok(true);
    }
    if heads.is_empty() {
        return Ok(false);
    }
    // A branch that moved on may contain HEAD in commits this checkout does not
    // have yet.
    let mut fetch = vec![
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-recurse-submodules",
        "origin",
    ];
    fetch.extend(heads.iter().map(|(_, name)| *name));
    git(root, &fetch)?;
    Ok(contained())
}

/// Refuse when `origin` is a GitHub repository other than the one this run
/// checks and waits for.
fn same_repository(url: &str, repo: &str) -> Result<()> {
    if let Some(there) = parse_remote(url)
        && !there.eq_ignore_ascii_case(repo)
    {
        anyhow::bail!(
            "this release is for {repo}, but `origin` is {there}, and the tag is pushed to \
             `origin`. Drop --repo, or point `origin` at {repo}."
        );
    }
    Ok(())
}

/// Where `git push origin` would really go (`pushurl` and `pushInsteadOf`
/// applied). `Some(url)`, safe to print, when that is not recognisably a GitHub
/// repository, so the author has to see it.
fn push_destination(root: &Path, repo: &str) -> Result<Option<String>> {
    let listed = git(root, &["remote", "get-url", "--push", "--all", "origin"])?;
    let urls: Vec<&str> = listed.lines().filter(|l| !l.is_empty()).collect();
    let [url] = urls[..] else {
        anyhow::bail!(
            "`origin` has {} push URLs, so one push would publish the tag in several places. \
             Leave it one (`git remote set-url --push origin <url>`).",
            urls.len()
        );
    };
    if let Some(there) = parse_remote(url)
        && !there.eq_ignore_ascii_case(repo)
    {
        anyhow::bail!(
            "this release is for {repo}, but `origin` pushes to {}, which is {there}. Point the \
             push URL at {repo} (`remote.origin.pushurl`, or a `url.*.pushInsteadOf` rule).",
            without_userinfo(url)
        );
    }
    Ok(parse_remote(url).is_none().then(|| without_userinfo(url)))
}

/// The commit `origin` has under `tag`, if it has the tag. `origin` has to be
/// `repo` wherever that can be told.
pub fn on_origin(root: &Path, repo: &str, tag: &str) -> Result<Option<String>> {
    valid_tag(root, tag)?;
    let url = git_line(root, &["remote", "get-url", "origin"])?;
    same_repository(&url, repo)?;
    remote_tag(root, tag)
}

/// The commit `origin` has under this tag, peeled when the tag is annotated.
fn remote_tag(root: &Path, tag: &str) -> Result<Option<String>> {
    let plain = format!("refs/tags/{tag}");
    let peeled = format!("{plain}^{{}}");
    let out = git(root, &["ls-remote", "origin", &plain, &peeled])
        .context("could not ask `origin` which tags it has")?;
    Ok(crate::commands::init_ci::pick_sha(&out))
}

fn short(sha: &str) -> &str {
    sha.get(..10).unwrap_or(sha)
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
