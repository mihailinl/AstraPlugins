//! `astra-plugin publish` — get a release into the Astra registry.
//!
//! * `--dry-run` runs **locally** every check the registry runs that can be run
//!   locally, and then names the ones only the registry can run. It uploads
//!   nothing and needs no network.
//! * with no flags it runs those checks, tags `HEAD` and pushes the tag if
//!   `origin` does not have it (after asking), waits for the GitHub Release the
//!   author's workflow makes of it ([`crate::commands::release`]), and then
//!   prints, and offers to open, the panel's **submission page** (contract
//!   FLOW-77) with the repository and the tag filled in. The page fills in its
//!   form from the link and submits nothing: the author submits it, signed in
//!   to the Minice account their repository is bound to.
//!
//! **This command never uploads a bundle.** The artifacts are GitHub Release
//! assets the author's CI attached; the registry reads them from the repository
//! and verifies every one from scratch. So all a submission carries is
//! `owner/repo` and a tag, which is exactly why it can be a link you open in a
//! browser you are already signed in to. The tag is pushed with the author's
//! own `git`; reading GitHub needs no credential ([`crate::github`]).
//!
//! # CLI 0.5.0: the panel for everybody (FLOW-45)
//!
//! From the registry's cutover there is no issue channel: no listing form, no
//! release ping, no issue command. A new tag is noticed by the registry's poll, a
//! first listing is submitted in the panel, and everything that follows — a
//! hold, a stop, a Recheck, an appeal — is the panel's. So `publish`
//! opens the submission page for every repository. A repository with no
//! binding line at `HEAD` is told so first, because the registry refuses its
//! first listing `B_UNBOUND`.
//!
//! # The agent key (contract ID-78)
//!
//! `--agent-key` swaps the last step: after the same checks and the same
//! warnings, instead of opening the page the CLI exchanges the key and submits
//! `repo@tag` itself — the POST the author's «Submit» would have made. It never
//! opens a browser. `--dry-run` still wins and touches no network. Only the
//! flag does this: `ASTRA_AGENT_KEY` is where the key comes from, and an author
//! who exported one for an agent still gets the page from a plain `publish`.
//! What a key may do, and how it is held, is [`crate::agent_key`].
//!
//! `--notify` is kept for this one minor release (FLOW-47): it says detection
//! is automatic and opens the same page. The next minor removes it.
//!
//! What the registry does with a release after it is submitted is its
//! `docs/POLICY.md` (contract 3.0.0, DEC-19), and the panel shows which: a
//! release that passes every automatic check publishes at once, marked as not
//! reviewed by Astra moderators, and only a change of hands on a listing that
//! already exists waits for a moderator.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};
use astra_plugin_manifest::PluginManifest;

use crate::commands::init_ci::{repo_root, tag_prefix_for};
use crate::commands::release::{self, Released};
use crate::hprintln;

pub struct PublishOptions<'a> {
    pub path: &'a str,
    /// `owner/name`. Default: parsed from the `origin` remote.
    pub repo: Option<&'a str>,
    /// The release tag. Default: the plugin's tag prefix + its version.
    pub tag: Option<&'a str>,
    /// Run the local half of the registry's checks and stop.
    pub dry_run: bool,
    /// FLOW-47's one-minor stub: says detection is automatic, then opens the
    /// same page.
    pub notify: bool,
    /// Print the URL and do not try to open a browser.
    pub print_url: bool,
    /// `--agent-key`: submit with the agent key rather than open the page.
    pub agent_key: bool,
    /// `--yes`: tag and push without asking.
    pub yes: bool,
    /// `--no-wait`: do not wait for the GitHub Release.
    pub no_wait: bool,
    /// `--timeout`, for that wait.
    pub timeout: Duration,
}

/// What `publish` did, for `--json`.
#[derive(Debug, Default)]
pub struct Published {
    /// The panel's submission page, when the page was the outcome.
    pub url: Option<String>,
    /// The plugins service's answer, when an agent key submitted.
    pub submission: Option<serde_json::Map<String, serde_json::Value>>,
    /// The tag, commit and release, when this run saw to them.
    pub release: Option<(String, Released)>,
}

/// Returns the submission URL when there is one, so `--json` can carry it,
/// and the service's answer when an agent key submitted.
///
/// `--print-url` exists for scripts, and under `--json` the human line it
/// prints is suppressed — the URL has to reach the document instead, or the two
/// flags together produce nothing at all.
pub fn run(opts: PublishOptions<'_>) -> Result<Published> {
    let dir = Path::new(opts.path)
        .canonicalize()
        .with_context(|| format!("Invalid path: {}", opts.path))?;
    let manifest_path = dir.join("plugin.toml");
    if !manifest_path.exists() {
        anyhow::bail!(
            "No plugin.toml at {} — run this from a plugin directory.",
            dir.display()
        );
    }
    // Before `from_file`, which refuses the same keys in the daemon's voice
    // ("Update Astra") and as exit 2.
    if let Ok(text) = std::fs::read_to_string(&manifest_path) {
        crate::commands::validate::refuse_reserved_keys(&text)?;
    }
    let manifest = PluginManifest::from_file(&manifest_path)?;
    let id = manifest.plugin.id.clone();
    let version = manifest.plugin.version.clone();

    let tag = match opts.tag {
        Some(t) => t.to_string(),
        None => format!("{}{version}", tag_prefix_for(&dir)),
    };

    if opts.dry_run {
        dry_run(&dir, &manifest, &tag)?;
        return Ok(Published::default());
    }

    // Read and shape-checked before anything else is resolved, so a bad key is
    // refused before any network and before the repository question.
    let key = if opts.agent_key {
        Some(crate::agent_key::load()?)
    } else {
        None
    };

    // The repository is one of the two facts the registry cannot read out of
    // the bundle (the other is the tag), so it is the one thing worth being
    // stubborn about getting right rather than guessing.
    let repo = match opts.repo {
        Some(r) => normalise_repo(r).ok_or_else(|| {
            anyhow::anyhow!("--repo must be `owner/name`, e.g. `you/{id}` — not a URL")
        })?,
        None => detect_repo(&dir, "astra-plugin publish --repo you/your-plugin")?,
    };

    let url = crate::panel::submission_url(&repo, &tag).map_err(|e| anyhow::anyhow!("{e}"))?;
    let bound = bound_at_head(&dir);

    // `--print-url` and `--notify` are for a release that already exists: they
    // tag, push and wait for nothing.
    let page_only = opts.print_url || opts.notify;
    let release = if page_only {
        None
    } else {
        hprintln!("{id} {version} — release {tag} of {repo}\n");
        // A release that is already out cannot be changed by fixing a warning,
        // so only an error stops its submission.
        let released_already = match repo_root(&dir) {
            Some(root) => release::on_origin(&root, &repo, &tag)?.is_some(),
            None => false,
        };
        local_checks(&dir, &manifest, !released_already)?;
        let version_tag = format!("{}{version}", tag_prefix_for(&dir));
        let target = (repo.as_str(), tag.as_str(), version_tag.as_str());
        let released = release_tag(&dir, target, &opts, bound.is_some())?;
        hprintln!();
        Some((tag.clone(), released))
    };

    if let Some(key) = key {
        hprintln!("{id} {version} — submission for {repo}@{tag}, with an agent key\n");
        if bound.is_none() {
            hprintln!(
                "  Not bound: the owner file at HEAD carries no binding line, and the registry refuses\n\
                 \x20 a first listing without one (B_UNBOUND). `astra-plugin init-ci --agent-key` mints\n\
                 \x20 one and writes it; commit it, and tag again:\n\
                 \x20   {docs}\n",
                docs = crate::commands::init_ci::BINDING_DOCS_URL
            );
        }
        let endpoints = crate::agent_key::Endpoints::from_env()?;
        let session = crate::agent_key::exchange(&endpoints, &key)?;
        let answer = session.submit(&repo, &tag)?;
        let submission = answer
            .get("submission")
            .and_then(serde_json::Value::as_object)
            .unwrap_or(&answer);
        let field = |k: &str| match submission.get(k) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(v) if !v.is_null() => v.to_string(),
            _ => "?".to_string(),
        };
        hprintln!(
            "  Submitted: {repo}@{tag} — submission {}, state {}.",
            field("id"),
            field("state")
        );
        hprintln!(
            "  The registry now reads that GitHub release; its state and every reason\n\
             \x20 attached to it are in the panel, and the account's notices say when it moves."
        );
        return Ok(Published {
            url: None,
            submission: Some(answer),
            release,
        });
    }

    hprintln!("{id} {version} — submission for {repo}@{tag}, in the panel\n");
    if page_only {
        warn_if_tag_is_missing(&dir, &tag);
    }
    if opts.notify {
        // FLOW-47: kept one minor so a script that runs it does not break, and
        // told the truth rather than silently doing something else.
        hprintln!(
            "  `--notify` is no longer needed and goes in the next minor release. The registry\n\
             \x20 detects a new tag of a listed plugin by itself; there is nothing to ping. If a\n\
             \x20 release has not appeared, its state and the reason are on the panel's page for\n\
             \x20 it, which is the link below.\n"
        );
    }
    match &bound {
        Some(token) => hprintln!(
            "  Bound: `astra-binding: {token}` is line 1 of the owner file at HEAD. Submit in the\n\
             \x20 panel signed in to the Minice account that minted that token. The page fills itself\n\
             \x20 in from this link and submits nothing until you do. The registry reads the tag's\n\
             \x20 commit, not HEAD — `astra-plugin check --tag {tag}` reads it the same way.\n"
        ),
        None => hprintln!(
            "  Not bound: the owner file at HEAD carries no binding line, and the registry refuses\n\
             \x20 a first listing without one (B_UNBOUND). Mint a token in the panel, run\n\
             \x20 `astra-plugin init-ci --binding <token>`, commit it, and tag again:\n\
             \x20   {docs}\n",
            docs = crate::commands::init_ci::BINDING_DOCS_URL
        ),
    }
    hprintln!("{url}\n");

    if !opts.print_url {
        match open_in_browser(&url) {
            Ok(()) => {
                hprintln!("Opened in your browser. Check the prefilled fields before you submit.")
            }
            Err(e) => hprintln!("Could not open a browser ({e}). Copy the URL above."),
        }
    }
    Ok(Published {
        url: Some(url),
        submission: None,
        release,
    })
}

/// Hand `HEAD` to [`crate::commands::release`].
fn release_tag(
    dir: &Path,
    (repo, tag, version_tag): (&str, &str, &str),
    opts: &PublishOptions<'_>,
    bound: bool,
) -> Result<Released> {
    let Some(root) = repo_root(dir) else {
        anyhow::bail!(
            "{} is not in a git repository. The registry lists a GitHub release: put the plugin \
             in a public GitHub repository first (`--print-url` prints the page without one).",
            dir.display()
        );
    };
    release::run(
        &release::Target {
            root: &root,
            plugin_dir: dir,
            repo,
            tag,
            version_tag,
        },
        release::Options {
            yes: opts.yes,
            no_wait: opts.no_wait,
            timeout: opts.timeout,
        },
        &mut release::ask_on_terminal,
        &mut || {
            if !bound {
                hprintln!(
                    "\n  Not bound: the owner file at HEAD carries no binding line, and the registry\n\
                     \x20 refuses a first listing without one (B_UNBOUND). The line has to be in the\n\
                     \x20 tagged commit:\n\
                     \x20   {docs}",
                    docs = crate::commands::init_ci::BINDING_DOCS_URL
                );
            }
        },
        &mut crate::github::Api::new(repo),
        &mut release::SystemClock::new(),
    )
}

/// Everything the registry checks that can be checked here, and a plain list of
/// what cannot.
///
/// The second half is the point. A dry run that printed only green ticks would
/// be telling an author that their submission will pass, and the checks that
/// actually reject submissions — the build attestation, repository ownership,
/// a name that collides with a listed one — are all checks about the world, not
/// about the files on this disk. Naming them is the difference between a
/// preflight and a promise nobody can keep.
fn dry_run(dir: &Path, manifest: &PluginManifest, tag: &str) -> Result<()> {
    let id = &manifest.plugin.id;
    let version = &manifest.plugin.version;
    hprintln!("Dry run: {id} {version}, expected release tag {tag}\n");

    local_checks(dir, manifest, true)?;

    hprintln!("\n{}", registry_only_section());
    Ok(())
}

/// The registry's checks that can run here: what `--dry-run` shows, and what a
/// plain `publish` passes before it tags anything.
fn local_checks(dir: &Path, manifest: &PluginManifest, strict: bool) -> Result<()> {
    let id = &manifest.plugin.id;
    let version = &manifest.plugin.version;
    hprintln!("── checked here ─────────────────────────────────────────────");
    // `Gate::Check`: this IS the preflight for a listing request, so a reserved
    // or unlistable id stops it here rather than at ingest.
    crate::commands::validate::run_with(
        &dir.to_string_lossy(),
        strict,
        false,
        crate::commands::validate::Gate::Check,
    )?;

    let bundles = find_bundles(dir, id, version);
    if bundles.is_empty() {
        hprintln!(
            "\n  no {id}-{version}-*.astraplugin next to the plugin — `astra-plugin build` first,\n\
             \x20 or let CI build it. The registry reads the bundle CI attested, never a local one,\n\
             \x20 so this is a preflight on the same bytes rather than a check of what gets listed."
        );
    } else {
        for bundle in &bundles {
            hprintln!("\n  {}", bundle.display());
            crate::commands::verify::run(&bundle.to_string_lossy(), false)?;
        }
    }
    Ok(())
}

/// What a dry run says about what it could not check, and about what happens
/// next — exactly as printed, from the rule line down.
///
/// One function so that the test below can hold the documentation to it.
/// `docs/*/publishing.md` quotes this text as a transcript, and that block is
/// `unrun`: it needs a real GitHub release, so the docs job never executes it
/// and nothing compared the two. The last sentence then described an outcome
/// the registry had stopped producing, in the CLI and in seven languages, with
/// every check green.
fn registry_only_section() -> String {
    let mut out = String::from("── only the registry can check these ────────────────────────\n");
    for line in REGISTRY_ONLY_CHECKS {
        out.push_str(&format!("  · {line}\n"));
    }
    out.push('\n');
    out.push_str(DRY_RUN_WHAT_NEXT);
    out
}

/// The dry run's last paragraph: where the checks are described, and what the
/// registry does with a release that passes them.
const DRY_RUN_WHAT_NEXT: &str = "  All of them are described in the registry's docs/BOT-CHECKS.md, with the exact code\n\
     \x20 each failure produces. Through the panel, a release that passes them publishes at\n\
     \x20 once, marked as not reviewed by Astra moderators; only a change of hands on a listing\n\
     \x20 that already exists waits for a moderator. The rules are docs/POLICY.md.";

/// The checks that need the network, the catalogue, or a signature — named
/// rather than implied.
///
/// FLOW-48: the four the binding brings, each with the code a failure
/// produces, so an author can search for the same word twice. The owner-file
/// login line left with the issue form it belonged to (CLI 0.5.0).
pub const REGISTRY_ONLY_CHECKS: &[&str] = &[
    "the build attestation, and that it was produced by the pinned Astra release workflow \
     (a hand-built bundle is refused however good it is)",
    "that the attestation's workflow commit is one the registry's trust.json allows \
     (E_WORKFLOW_NOT_ALLOWED)",
    "that the release assets are served from your repository's own release namespace",
    "the binding verdict: that the token on the binding line at the tagged commit is bound to \
     a Minice account (B_BINDING_UNUSABLE)",
    "eligibility: that the account behind the token may publish (B_ACCOUNT_INELIGIBLE)",
    "the ids against the identity record: that the repository and its owner are the ones this \
     listing is recorded under (B_OWNER_CHANGED, B_REPOSITORY_RECYCLED)",
    "that the id and display name do not collide with a listed plugin",
    "that the licence is on the registry's SPDX allowlist",
    "that the version is strictly newer than the listed one",
    "the declared-vs-called host RPC scan",
];

/// The token on the binding line of the owner file at `HEAD`, when there is
/// exactly one valid line — `None` for no line, a malformed file, no commit,
/// or no git repository at all.
///
/// `HEAD`, not the working tree: a line typed and never committed binds
/// nothing, and linking such an author to the panel would send them to a
/// submission the registry refuses. `check --tag` is the exact prediction for
/// a tag; this only decides which door to print.
pub fn bound_at_head(dir: &Path) -> Option<String> {
    let root = repo_root(dir)?;
    let object = format!("HEAD:{}", crate::binding::OWNER_FILE);
    let out = crate::git::command(&root, &["cat-file", "blob", &object])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    match crate::binding::parse(&out.stdout) {
        crate::binding::Outcome::One { token, .. } => Some(token),
        _ => None,
    }
}

// ── the repository ──────────────────────────────────────────────────────────

/// `owner/name` out of a git remote, or an explanation of what to pass instead.
/// `pass_it` is the command line that names the repository explicitly.
pub fn detect_repo(dir: &Path, pass_it: &str) -> Result<String> {
    let root = repo_root(dir).unwrap_or_else(|| dir.to_path_buf());
    let url = crate::git::git_line(&root, &["remote", "get-url", "origin"]).unwrap_or_default();
    if let Some(repo) = parse_remote(&url) {
        return Ok(repo);
    }
    anyhow::bail!(
        "Could not work out which GitHub repository this is{}.\n\
         Pass it: {pass_it}\n\
         \n\
         It has to be a GitHub repository with the release on it: the registry lists a plugin \
         by its repository identity, and every installed copy is pinned to it.",
        if url.is_empty() {
            String::new()
        } else {
            format!(" (`origin` is {})", crate::git::without_userinfo(&url))
        }
    )
}

/// The shapes a GitHub remote comes in, and nothing else. A `user:token@` in
/// it names the same repository.
pub fn parse_remote(url: &str) -> Option<String> {
    let url = crate::git::without_userinfo(url.trim());
    let rest = [
        "github.com:",
        "ssh://github.com/",
        "https://github.com/",
        "http://github.com/",
    ]
    .iter()
    .find_map(|p| url.strip_prefix(p))?;
    normalise_repo(rest)
}

/// `owner/name`, with the decorations people paste taken off.
pub fn normalise_repo(raw: &str) -> Option<String> {
    let s = raw
        .trim()
        .trim_start_matches('@')
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/');
    let mut parts = s.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    if parts.next().is_some() || owner.is_empty() || name.is_empty() {
        return None;
    }
    let ok = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if !ok(owner) || !ok(name) {
        return None;
    }
    Some(format!("{owner}/{name}"))
}

/// A tag that does not exist yet is the most common reason a submission bounces
/// straight back with `E_RELEASE_NOT_FOUND`, and it costs one local git call to
/// say so first. A warning, never an error: the tag may live only on the remote.
fn warn_if_tag_is_missing(dir: &Path, tag: &str) {
    let root = repo_root(dir).unwrap_or_else(|| dir.to_path_buf());
    if let Ok(listed) = crate::git::git(&root, &["tag", "--list", tag])
        && listed.trim().is_empty()
    {
        hprintln!(
            "  Note: this checkout has no tag `{tag}`. The registry reads the release, so the tag \
             has to exist and be pushed, with the .astraplugin assets attached by CI.\n"
        );
    }
}

// ── plumbing ────────────────────────────────────────────────────────────────

/// Bundles for this exact id and version, next to the plugin or under `dist/`.
fn find_bundles(dir: &Path, id: &str, version: &str) -> Vec<PathBuf> {
    let prefix = format!("{id}-{version}-");
    let mut out = Vec::new();
    for base in [dir.to_path_buf(), dir.join("dist"), dir.join("target")] {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) && name.ends_with(".astraplugin") {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

fn open_in_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(url);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };

    let status = cmd
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .context("no browser opener on PATH")?;
    if !status.success() {
        anyhow::bail!("the browser opener exited {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remote_that_is_not_github_is_named_without_its_token() {
        let dir = std::env::temp_dir().join(format!("astra-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for args in [
            vec!["init", "-q"],
            vec![
                "remote",
                "add",
                "origin",
                "https://you:s3cret@example.invalid/you/x.git",
            ],
        ] {
            crate::git::git(&dir, &args).unwrap();
        }
        let msg = format!("{:#}", detect_repo(&dir, "--repo").unwrap_err());
        assert!(msg.contains("https://example.invalid/you/x.git"), "{msg}");
        assert!(!msg.contains("s3cret"), "{msg}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The transcript in `docs/en/publishing.md` is what `publish --dry-run`
    /// prints. The six translations are held to English by
    /// `docs/tools/mirror.py`, which refuses a translated `output` block, so
    /// English is the one copy this has to read.
    #[test]
    fn the_documented_dry_run_is_what_this_prints() {
        let page =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/en/publishing.md");
        let text = std::fs::read_to_string(&page)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", page.display()));
        let section = registry_only_section();
        assert!(
            section.lines().count() >= REGISTRY_ONLY_CHECKS.len() + 3,
            "the section is the rule line, one line per check, a blank and the closing paragraph"
        );
        assert!(
            text.contains(&section),
            "{} quotes `astra-plugin publish --dry-run`, and its transcript is not what this CLI \
             prints. The block is `unrun`, so nothing else compares them: re-take it from the \
             built binary, and carry it into the six translations unchanged (mirror.py).\n\
             This CLI prints:\n{section}",
            page.display()
        );
    }

    #[test]
    fn every_github_remote_shape_is_one_repository() {
        for url in [
            "git@github.com:you/dice-roller.git",
            "ssh://git@github.com/you/dice-roller.git",
            "https://github.com/you/dice-roller.git",
            "https://github.com/you/dice-roller",
            "https://github.com/you/dice-roller/",
            "https://you:ghp_token@github.com/you/dice-roller.git",
        ] {
            assert_eq!(
                parse_remote(url).as_deref(),
                Some("you/dice-roller"),
                "{url}"
            );
        }
    }

    #[test]
    fn a_remote_that_is_not_github_is_not_guessed_at() {
        // The registry lists GitHub repositories. Inventing an `owner/name` out
        // of a GitLab URL would produce a submission that fails at the far end
        // with a message about a repository that does not exist.
        assert_eq!(parse_remote("https://gitlab.com/you/thing.git"), None);
        assert_eq!(parse_remote(""), None);
        assert_eq!(parse_remote("https://github.com/you"), None);
        assert_eq!(parse_remote("https://github.com/you/thing/extra"), None);
    }

    #[test]
    fn a_pasted_address_bar_is_a_repository() {
        assert_eq!(normalise_repo("@you/thing/").as_deref(), Some("you/thing"));
        assert_eq!(
            normalise_repo("you/thing.git").as_deref(),
            Some("you/thing")
        );
        assert_eq!(normalise_repo("you/thing evil").as_deref(), None);
    }

    /// FLOW-45 and AP-15's URL test: what `publish` opens is the page
    /// `spec/panel.yaml` declares — its address, and every query parameter
    /// it names, in order, each filled. Read from the spec file at test time,
    /// not from the vendored copy the binary embeds, so the two cannot agree
    /// with each other and disagree with the spec.
    #[test]
    fn publish_opens_the_page_spec_panel_yaml_declares() {
        let spec = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/panel.yaml"),
        )
        .expect("spec/panel.yaml");
        let url_line = spec
            .lines()
            .find_map(|l| l.strip_prefix("url: "))
            .expect("spec/panel.yaml has a url");
        let names: Vec<&str> = spec
            .lines()
            .skip_while(|l| !l.starts_with("query:"))
            .skip(1)
            .take_while(|l| l.starts_with("  - "))
            .map(|l| l.trim_start_matches("  - ").trim())
            .collect();
        assert_eq!(names, ["repo", "tag"]);

        let got = crate::panel::submission_url("you/dice-roller", "v0.1.0").unwrap();
        let (address, query) = got.split_once('?').expect("the link carries a query");
        assert_eq!(address, url_line);
        let params: Vec<(&str, &str)> = query
            .split('&')
            .map(|kv| kv.split_once('=').expect("name=value"))
            .collect();
        assert_eq!(
            params.iter().map(|(k, _)| *k).collect::<Vec<_>>(),
            names,
            "every parameter the page declares, in its order"
        );
        assert_eq!(params, [("repo", "you/dice-roller"), ("tag", "v0.1.0")]);
        assert!(
            !got.contains("github.com") && !got.contains("template="),
            "the submission link still reaches a GitHub issue form: {got}"
        );
    }

    /// FLOW-48, and the login line gone with the issue form (AP-15).
    #[test]
    fn the_dry_run_names_what_only_the_registry_can_check() {
        let all = REGISTRY_ONLY_CHECKS.join("\n");
        for code in [
            "B_BINDING_UNUSABLE",
            "B_ACCOUNT_INELIGIBLE",
            "B_OWNER_CHANGED",
            "B_REPOSITORY_RECYCLED",
            "E_WORKFLOW_NOT_ALLOWED",
        ] {
            assert!(all.contains(code), "{code} is not named");
        }
        assert!(
            !all.contains("names the account opening"),
            "the owner-file login check belonged to the issue form, which is gone"
        );
    }

    // ── the reserved top-level keys, `kind` and `requires` ─────────────────

    use crate::commands::validate::reserved_key_fixtures::{
        FUTURE_ITEM, KIND_REFUSAL, REQUIRES_REFUSAL, dir_with, plugin_with,
    };

    fn publish_refusal(tag: &str, manifest: &str) -> String {
        let dir = dir_with(tag, manifest);
        let got = run(PublishOptions {
            path: dir.to_str().unwrap(),
            repo: Some("you/chess"),
            tag: Some("v0.1.0"),
            dry_run: true,
            notify: false,
            print_url: true,
            agent_key: false,
            yes: false,
            no_wait: false,
            timeout: Duration::ZERO,
        });
        let _ = std::fs::remove_dir_all(&dir);
        let err = got.expect_err("the reserved keys refuse this manifest; publish must stop");
        let msg = format!("{err:#}");
        assert_eq!(
            crate::output::code_for(&err),
            1,
            "a refusal is exit 1, not 2: {msg}"
        );
        msg
    }

    /// **`publish` refuses with the sentence, in this tool's voice.** It read
    /// the manifest with the crate's `from_file`, whose sentence says "this
    /// version of Astra" — wrong about which program is refusing — and exited 2,
    /// which says the tool could not answer.
    #[test]
    fn publish_refuses_another_kind_and_a_non_empty_requires() {
        assert_eq!(
            publish_refusal("publish-kind", &plugin_with("kind = \"game-integration\"")),
            KIND_REFUSAL
        );
        assert_eq!(publish_refusal("publish-item", FUTURE_ITEM), KIND_REFUSAL);
        assert_eq!(
            publish_refusal(
                "publish-requires",
                &plugin_with("requires = [{ id = \"x\", range = \"^1\" }]")
            ),
            REQUIRES_REFUSAL
        );
    }
}
