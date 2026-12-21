//! `astra-plugin init-ci` — write the author's `.github/workflows/release.yml`.
//!
//! # Two shapes, and the default is the one the author owns
//!
//! By default this writes a SHORT workflow that belongs to the author
//! (`resources/init-ci/author-owned.yml`): self-contained steps — check the tag,
//! install a pinned, released `astra-plugin`, build per `[platform].os`, create
//! the GitHub release, attest it — that the author can read and edit. Nothing
//! else depends on it: the owner decided (contract 7.0.0, OD-36 (d)) that no
//! build workflow is pinned and the registry stops checking which one built a
//! release (registry #559), so any other CI, or a build by hand, releases just
//! as well. Because the file is theirs, a second run never
//! rewrites it ([`write_author_owned`]).
//!
//! `--reusable` writes the other shape, the one this command wrote before: nine
//! lines that call the reusable workflow in [`WORKFLOW_REPO`], which owns every
//! real decision — matrix, toolchain, gates, attestation, upload — so a fix to
//! any of that reaches every plugin at its next pin bump instead of never. A
//! repository that already has such a caller keeps it on a plain re-run.
//!
//! The rest of this comment is about that second shape.
//!
//! # Why the `uses:` line is pinned by commit SHA
//!
//! Because `@v1` is a *movable tag in someone else's repository*, and the job
//! it selects runs inside the author's repository with the author's
//! `contents: write` token. Whoever can move that tag can rewrite every plugin
//! that trusts it. The pin removes that: an upgrade is a commit in the
//! author's repo, made by this command, reviewable in a diff.
//!
//! That is only worth anything if upgrading is easy, which is why this command
//! is idempotent — re-running it rewrites the pin and *keeps the author's
//! inputs*. An `init-ci` that silently dropped a `linux-packages` line would
//! be an `init-ci` nobody ever ran a second time.
//!
//! # Where the SHA comes from
//!
//! Not from a constant compiled into this binary: a CLI installed a year ago
//! would then pin a year-old workflow and call it current. It is resolved with
//! `git ls-remote` at the moment the file is written — [`WORKFLOW_TAG`] if that
//! tag exists, otherwise the default branch's head, with a warning saying so.
//! `--ref` takes either an explicit 40-hex commit (used verbatim, no network)
//! or any ref name to resolve.
//!
//! # `--binding <token>`: the other file this command writes
//!
//! A repository is bound to a Minice account by one line in the root
//! `.well-known/astra-plugin-owner`: `astra-binding: <token>`, where the token
//! is what the panel minted for that account (contract ID-22 to ID-24). With
//! `--binding`, `init-ci` writes that line and nothing else — see
//! [`run_binding`] and [`crate::binding::rewrite`] for exactly what it keeps
//! and what it removes (FLOW-49), and what it refuses (FLOW-50).
//!
//! `--agent-key` is the same file with the token minted by the CLI instead of
//! pasted from the panel: an agent key (contract ID-78) exchanges for a short
//! access token, the plugins service mints for the `origin` repository, and
//! [`run_binding`] writes the line exactly as it would a pasted token. See
//! [`crate::agent_key`] for how the key is held.
//!
//! It does not also rewrite the release workflow. That half resolves a pin
//! over the network, and a binding is required to use none: it must not fail
//! because GitHub is unreachable, and it must not quietly move a workflow pin
//! as a side effect of recording who owns the repository. Run `init-ci` without
//! the flag for the workflow.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use crate::hprintln;

/// The repository holding the reusable workflow.
pub const WORKFLOW_REPO: &str = "mihailinl/AstraPlugins";

/// Its path inside that repository. This exact string is what identifies a
/// release workflow when `astra-plugin check` reads one back.
pub const WORKFLOW_FILE: &str = ".github/workflows/plugin-release.yml";

/// The tag that tracks the current released workflow. Resolved *once*, here,
/// and never written into the generated file as a ref — only the commit it
/// pointed at goes in.
pub const WORKFLOW_TAG: &str = "plugin-release/v1";

/// Where the generated caller lives, relative to the repository root.
pub const CALLER_FILE: &str = ".github/workflows/release.yml";

/// The author-owned workflow, as a file of its own so that it is a real
/// workflow GitHub's own linter reads (CI runs actionlint over it) and not a
/// string inside Rust. Its five `@@NAME@@` placeholders sit in a comment or
/// inside quoted YAML scalars, so the file is valid as it stands and
/// [`render_author_owned`] only swaps in the values.
const AUTHOR_OWNED_TEMPLATE: &str = include_str!("../../resources/init-ci/author-owned.yml");

/// The first line of every author-owned workflow, up to the version after it.
/// It is how `init-ci` and `check` know a file is one they wrote and the author
/// now owns, and how a file found in the wild says which template it came from.
/// Not [`CALLER_TEMPLATE_VERSION`]: that numbers the reusable caller's shapes
/// for the contract's list (ID-73), and this file compiles no audience and
/// calls no service, so it has no entry there.
pub const AUTHOR_OWNED_MARKER: &str = "# astra-plugin init-ci author-owned workflow";

/// Bump with the template when what it does changes, not for a comment.
pub const AUTHOR_OWNED_VERSION: u32 = 1;

/// The `astra-plugin` the author-owned workflow builds with: the version of the
/// CLI that wrote it, which is a number on crates.io (a release is cut from the
/// tree whose version it carries, and a tree between releases still carries the
/// last release's). Installed exactly (`=`) and `--locked` from crates.io —
/// never a branch, a tag or a commit that someone could move. Delete the file
/// and run a newer CLI, or edit `ASTRA_PLUGIN_VERSION` in it, to move it.
pub const TOOLING_CLI_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Which version of the generated caller `render()` writes (registry plan
/// AP-24; contract SCOPE-7, ID-73).
///
/// A generated workflow lives in an author's repository, where nobody reruns
/// `init-ci`, so whatever it compiles is supported for 12 months after the
/// first CLI release that stops writing it: the author audience and the
/// author-notify path it calls, if any, may not be retired before then. That
/// period needs a name for each shape of the file, and this is it. The first
/// line of every generated file carries it, so a caller found in the wild says
/// which template it is.
///
/// **Bump it when what the caller compiles changes** (an audience, a notify
/// path, a call), add the new version to `spec/init-ci-templates.yaml`, record
/// the release that stopped writing the old one there, and say so in the
/// CHANGELOG. A new version also waits for the contract MINOR that lists it
/// (SCOPE-1). C33 in `tools/check-registry-mirrors.py` is red on a bump the
/// list does not carry. A comment or an input default is not a new template.
pub const CALLER_TEMPLATE_VERSION: u32 = 1;

/// The three permissions the reusable workflow's jobs need to exist at all. A
/// called workflow can only reduce what the caller granted, so a caller that
/// omits one of these produces a run that fails in `publish`, after the build,
/// with a permissions error — which is why `check` refuses it up front.
pub const REQUIRED_PERMISSIONS: &[&str] = &["contents", "id-token", "attestations"];

/// How the pinned commit was arrived at, so the command can say so out loud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinSource {
    /// `--ref <40-hex>`: taken at face value, no network.
    Explicit,
    /// Resolved from [`WORKFLOW_TAG`].
    ReleaseTag,
    /// Resolved from a ref the caller named.
    NamedRef,
    /// [`WORKFLOW_TAG`] does not exist yet, so the default branch head was used.
    DefaultBranch,
    /// Kept from the file that was already there, because nothing else could
    /// be resolved.
    Existing,
}

#[derive(Debug, Clone)]
pub struct Pin {
    pub sha: String,
    pub source: PinSource,
    /// The ref this came from, for the trailing comment on the `uses:` line.
    pub label: String,
}

pub struct InitCiOptions<'a> {
    pub path: &'a str,
    /// A 40-hex commit (used as-is) or a ref name to resolve. `None` resolves
    /// [`WORKFLOW_TAG`], then the default branch.
    pub workflow_ref: Option<&'a str>,
    /// Overrides the `linux-packages:` input. `None` keeps whatever the
    /// existing file had, and `""` on a fresh file.
    pub linux_packages: Option<&'a str>,
    /// Skip the network entirely and keep the pin already in the file. Fails
    /// if there is no file to keep a pin from.
    pub offline: bool,
    /// Write the binding line for this token into the root owner file, and do
    /// nothing else. No network.
    pub binding: Option<&'a str>,
    /// Mint the token with the agent key (ASTRA_AGENT_KEY, else stdin), then
    /// do what `binding` does with it.
    pub agent_key: bool,
    /// Write the pinned caller of the reusable workflow, as before this
    /// command's default became the author-owned workflow.
    pub reusable: bool,
}

/// Where the author docs say what a binding token is and is not (contract
/// ID-14): public, one account's consent, and no authentication of any release.
/// `init-ci --binding` prints it. `the_printed_docs_anchors_exist` holds the
/// anchor to a heading that exists in `docs/en`, so a renamed heading is a red
/// test rather than a dead link printed to every author who binds.
pub const BINDING_DOCS_URL: &str = "https://github.com/mihailinl/AstraPlugins/blob/master/docs/en/5-publish/get-listed.md#bind-your-repository";

/// `init-ci --binding <token>`: FLOW-49 and FLOW-50, and nothing else.
///
/// The line goes at the REPOSITORY root, whatever directory the plugin is in:
/// the registry reads the root file at the tagged commit (ID-22), and one line
/// covers every plugin in the repository. Outside a git repository there is no
/// root to find, so this refuses rather than guess one.
pub fn run_binding(path: &str, token: &str) -> Result<()> {
    if !crate::binding::cli_accepts(token) {
        anyhow::bail!("{}", crate::binding::refusal(token));
    }
    let dir = Path::new(path)
        .canonicalize()
        .with_context(|| format!("Invalid path: {path}"))?;
    let root = repo_root(&dir).with_context(|| {
        format!(
            "{} is not inside a git repository. The binding line belongs at the root of the              repository you release from — the registry reads it there, at the tagged commit —              and without git there is no root to find.",
            dir.display()
        )
    })?;
    let file = root.join(crate::binding::OWNER_FILE);
    let existing = match std::fs::read(&file) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("Failed to read {}", file.display())),
    };
    let before = existing.as_deref().unwrap_or_default();
    let rewritten =
        crate::binding::rewrite(before, token).map_err(|e| anyhow::anyhow!("{e}"))?;

    let lines = |b: &[u8]| if b.is_empty() { 0 } else { b.split(|&c| c == b'\n').filter(|l| !l.is_empty()).count() };
    let removed = before
        .split(|&c| c == b'\n')
        .filter(|l| crate::binding::near_miss_prefix(l.strip_suffix(b"\r").unwrap_or(l)))
        .count();
    let kept = lines(&rewritten).saturating_sub(1);

    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    std::fs::write(&file, &rewritten)
        .with_context(|| format!("Failed to write {}", file.display()))?;

    let shown = file.strip_prefix(&root).unwrap_or(&file);
    let verb = if existing.is_some() { "Rewrote" } else { "Created" };
    hprintln!("  {verb}: {}", shown.display());
    hprintln!("    line 1   astra-binding: {token}");
    if removed > 0 {
        hprintln!("    removed  {removed} earlier binding line(s), any case — a second one is B_BINDING_MALFORMED");
    }
    if kept > 0 {
        hprintln!("    kept     {kept} other line(s), byte for byte");
    }
    hprintln!();
    hprintln!("  This token is public once you push it. It records one Minice account's consent");
    hprintln!("  to publish from this repository, and it authenticates no release: never merge a");
    hprintln!("  binding line you did not mint yourself. What that means, and what a rename or a");
    hprintln!("  transfer does to it:");
    hprintln!("    {BINDING_DOCS_URL}");
    hprintln!();
    hprintln!("  Next: commit this file on your default branch, then tag. Before you push the tag,");
    hprintln!("    astra-plugin check --tag <tag>");
    hprintln!("  reads the line back from the tagged commit, as the registry will.");
    Ok(())
}

/// `init-ci`'s three jobs, one per invocation. Returns the mint's answer,
/// less its token, when `--agent-key` minted, for `--json`.
pub fn run(opts: InitCiOptions<'_>) -> Result<Option<serde_json::Map<String, serde_json::Value>>> {
    if opts.agent_key {
        return run_agent_binding(opts.path).map(Some);
    }
    if let Some(token) = opts.binding {
        run_binding(opts.path, token)?;
        return Ok(None);
    }
    write_workflow(opts)?;
    Ok(None)
}

/// `init-ci --agent-key`: mint the token with the agent key, then exactly
/// `--binding <token>`.
///
/// Everything that can refuse without the network refuses first — the key's
/// shape, the overrides, the git root, the `origin` remote — because a mint
/// is not idempotent: each one is a token on the author's account, and one
/// minted for a run that then fails here is one they did not need.
fn run_agent_binding(path: &str) -> Result<serde_json::Map<String, serde_json::Value>> {
    let key = crate::agent_key::load()?;
    let endpoints = crate::agent_key::Endpoints::from_env()?;
    let dir = Path::new(path)
        .canonicalize()
        .with_context(|| format!("Invalid path: {path}"))?;
    if repo_root(&dir).is_none() {
        anyhow::bail!(
            "{} is not inside a git repository. The binding line belongs at the root of the \
             repository you release from, and the key mints it for that repository's `origin`.",
            dir.display()
        );
    }
    let repo = crate::commands::publish::detect_repo(
        &dir,
        "git remote add origin https://github.com/you/your-plugin",
    )?;
    let session = crate::agent_key::exchange(&endpoints, &key)?;
    let minted = session.mint(&repo)?;
    hprintln!("  Minted a binding token for {repo} with the agent key.");
    run_binding(path, &minted.token)?;
    Ok(minted.rest)
}

/// Where this run writes, and what is already there.
struct Target {
    plugin_dir: PathBuf,
    root: PathBuf,
    caller_path: PathBuf,
    /// The file at `caller_path`, when there is one.
    existing: Option<String>,
    previous: Option<ReleaseWorkflow>,
    plugin_dir_input: String,
    tag_prefix: String,
}

impl Target {
    fn shown(&self) -> &Path {
        self.caller_path
            .strip_prefix(&self.root)
            .unwrap_or(&self.caller_path)
    }
}

fn locate(opts: &InitCiOptions<'_>) -> Result<Target> {
    let plugin_dir = Path::new(opts.path)
        .canonicalize()
        .with_context(|| format!("Invalid path: {}", opts.path))?;

    if !plugin_dir.join("plugin.toml").exists() {
        anyhow::bail!(
            "No plugin.toml at {} — run this from a plugin directory.",
            plugin_dir.display()
        );
    }

    // The workflow file belongs at the REPOSITORY root, which is not always the
    // plugin directory: a monorepo holds several plugins and one .github/.
    // Getting this wrong writes a workflow GitHub will never run.
    let root = repo_root(&plugin_dir).unwrap_or_else(|| plugin_dir.clone());
    let computed_input = relative_input_path(&root, &plugin_dir);

    // Rewrite the workflow that already releases THIS plugin, whatever it is
    // called — not a fixed `release.yml`. In a monorepo each plugin needs its
    // own caller, and a second `init-ci` that clobbered the first plugin's
    // workflow would silently stop releasing it.
    let existing_for_me =
        find_release_workflow(&plugin_dir)?.filter(|(_, wf)| targets(&root, wf, &plugin_dir));

    let caller_path = match &existing_for_me {
        Some((p, _)) => p.clone(),
        None if computed_input == "." => root.join(CALLER_FILE),
        None => root
            .join(".github")
            .join("workflows")
            .join(format!("release-{}.yml", plugin_id(&plugin_dir)?)),
    };

    let existing = std::fs::read_to_string(&caller_path).ok();
    let previous = existing.as_deref().map(parse_release_workflow);

    let plugin_dir_input = match previous.as_ref().and_then(|p| p.plugin_dir.clone()) {
        // Never recompute an input the author may have adjusted by hand.
        Some(kept) => kept,
        None => computed_input,
    };

    // Same rule as `plugin-dir`: keep what is there, derive it only the first
    // time. Recomputing would silently move a plugin's tag namespace, and the
    // author would find out when a tag they pushed released nothing.
    let tag_prefix = match previous.as_ref().and_then(|p| p.tag_prefix.clone()) {
        Some(kept) if !kept.is_empty() => kept,
        _ => default_tag_prefix(&plugin_dir_input, &plugin_id(&plugin_dir)?),
    };

    Ok(Target {
        plugin_dir,
        root,
        caller_path,
        existing,
        previous,
        plugin_dir_input,
        tag_prefix,
    })
}

/// Write the release workflow: `init-ci` without `--binding` or `--agent-key`.
///
/// Which shape is decided here and nowhere else:
///
/// * `--reusable` writes the pinned caller of the shared workflow, as this
///   command always did. So do `--ref` and `--offline`, which only mean
///   anything there: a script that already says `init-ci --ref <sha>` keeps
///   getting the caller it asked for.
/// * Without those, a file that already calls the shared workflow stays that way —
///   a plain re-run is how an author moves the pin, and it must not turn their
///   caller into a different file — and anything else gets the author-owned
///   workflow.
fn write_workflow(opts: InitCiOptions<'_>) -> Result<()> {
    let t = locate(&opts)?;
    let kind = t.previous.as_ref().map(ReleaseWorkflow::kind);

    if opts.reusable || opts.workflow_ref.is_some() || opts.offline {
        if kind == Some(WorkflowKind::AuthorOwned) {
            anyhow::bail!(
                "{} is an author-owned workflow, and --reusable (which --ref and --offline \
                 imply) would replace it with the shared workflow's caller, discarding \
                 whatever you changed in it. Delete it first if that is what you want.",
                t.shown().display()
            );
        }
        return write_reusable(&opts, &t);
    }
    if kind == Some(WorkflowKind::Reusable) {
        write_reusable(&opts, &t)?;
        hprintln!();
        hprintln!("  This file still calls the shared workflow, so it was kept that way. A new");
        hprintln!("  repository now gets an author-owned workflow instead: delete this file and");
        hprintln!("  run `astra-plugin init-ci` again to switch.");
        return Ok(());
    }
    write_author_owned(&opts, &t)
}

/// Characters that cannot go inside the generated file's double-quoted scalars
/// without changing what the file means: the quote and the escape, a line
/// break, and an expression opener, which Actions would evaluate.
fn ensure_yaml_safe(what: &str, value: &str) -> Result<()> {
    if value.chars().any(|c| matches!(c, '"' | '\\') || c.is_control()) || value.contains("${{") {
        anyhow::bail!(
            "{what} {value:?} has a quote, a backslash, a line break or `${{{{` in it, which \
             cannot go into the generated workflow as it stands. Write the file and edit it by hand."
        );
    }
    Ok(())
}

/// The default: a workflow the author owns.
fn write_author_owned(opts: &InitCiOptions<'_>, t: &Target) -> Result<()> {
    let linux_packages = opts.linux_packages.unwrap_or_default();
    ensure_yaml_safe("the plugin directory", &t.plugin_dir_input)?;
    ensure_yaml_safe("the tag prefix", &t.tag_prefix)?;
    ensure_yaml_safe("--linux-packages", linux_packages)?;

    let rendered = render_author_owned(
        &t.plugin_dir_input,
        linux_packages,
        &t.tag_prefix,
        TOOLING_CLI_VERSION,
    );

    let shown = t.shown().display();
    let ours = t.previous.as_ref().filter(|p| {
        p.kind() == WorkflowKind::AuthorOwned && targets(&t.root, p, &t.plugin_dir)
    });
    match (&t.existing, ours) {
        // Ours already, and now the author's. Never rewritten, whatever the
        // template has become since: their edits are what they run.
        (Some(text), Some(_)) => {
            if *text == rendered {
                hprintln!("  Unchanged: {shown}");
            } else {
                hprintln!("  Kept:      {shown}");
                hprintln!("    It is yours and differs from what this version would write, so it was");
                hprintln!("    not touched. Delete it and run `astra-plugin init-ci` again to get the");
                hprintln!("    current one.");
                if opts.linux_packages.is_some() {
                    hprintln!("    --linux-packages was not applied: edit LINUX_PACKAGES in the file.");
                }
            }
            return Ok(());
        }
        // Somebody else's file at the path this plugin's workflow would take.
        (Some(_), None) => anyhow::bail!(
            "{shown} already exists and is not a workflow `init-ci` wrote for this plugin, so \
             it was not overwritten. Move it aside and run this again, or add --reusable to \
             replace it with the shared workflow's caller."
        ),
        (None, _) => {}
    }

    if let Some(parent) = t.caller_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    std::fs::write(&t.caller_path, &rendered)
        .with_context(|| format!("Failed to write {}", t.caller_path.display()))?;

    hprintln!("  Created:   {shown}");
    hprintln!("    yours: edit it freely; `init-ci` will not rewrite it");
    hprintln!("    with   plugin-dir: {}", t.plugin_dir_input);
    hprintln!("           tag-prefix: {}", t.tag_prefix);
    if !linux_packages.is_empty() {
        hprintln!("           linux-packages: {linux_packages}");
    }
    hprintln!("           astra-plugin: {TOOLING_CLI_VERSION}, from crates.io");
    if t.tag_prefix != "v" {
        hprintln!();
        hprintln!(
            "  This repository holds more than one plugin, so this one releases on\n  \
             '{}<version>' — a bare 'v<version>' would start every plugin's workflow.",
            t.tag_prefix
        );
    }
    hprintln!();
    hprintln!("  Next: commit this file, then release with");
    hprintln!("    astra-plugin version <semver>");
    hprintln!("  then commit, push and `astra-plugin publish`.");
    hprintln!("  Any other CI, or a build by hand, releases just as well.");
    Ok(())
}

/// `--reusable`, and a plain re-run over a caller that is already one: the
/// pinned caller of the shared workflow, exactly as this command has always
/// written it.
fn write_reusable(opts: &InitCiOptions<'_>, t: &Target) -> Result<()> {
    let linux_packages = opts
        .linux_packages
        .map(str::to_string)
        .or_else(|| t.previous.as_ref().and_then(|p| p.linux_packages.clone()))
        .unwrap_or_default();

    // Kept, never invented: `init-ci` writes `wake-registry:` only when the
    // file it is rewriting already turned the wake off (or set it to an
    // expression). Rewriting a caller must not switch an author's opt-out back
    // on, and writing the input unasked would break every caller pinned to a
    // commit older than the `notify` job, whose workflow does not declare it
    // and refuses the run before it starts. `true` is the default and needs no
    // line.
    let wake_registry = t
        .previous
        .as_ref()
        .and_then(|p| p.wake_registry.clone())
        .filter(|v| !v.eq_ignore_ascii_case("true"));
    let pin = resolve_pin(
        opts.workflow_ref,
        opts.offline,
        t.previous.as_ref().and_then(|p| p.uses_ref.clone()),
    )?;

    let rendered = render(
        &pin,
        &t.plugin_dir_input,
        &linux_packages,
        &t.tag_prefix,
        wake_registry.as_deref(),
    );

    let before = t.previous.as_ref().and_then(|p| p.uses_ref.clone());
    let unchanged = t.existing.as_deref() == Some(rendered.as_str());

    if let Some(parent) = t.caller_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    std::fs::write(&t.caller_path, &rendered)
        .with_context(|| format!("Failed to write {}", t.caller_path.display()))?;

    let shown = t.shown().display();
    let (plugin_dir_input, tag_prefix) = (&t.plugin_dir_input, &t.tag_prefix);
    if unchanged {
        hprintln!("  Unchanged: {shown}");
    } else if let Some(before) = before.filter(|b| *b != pin.sha) {
        hprintln!("  Upgraded:  {shown}");
        hprintln!("    pin {} -> {}", short(&before), short(&pin.sha));
    } else if t.existing.is_some() {
        hprintln!("  Rewrote:   {shown}");
    } else {
        hprintln!("  Created:   {shown}");
    }
    hprintln!("    calls  {WORKFLOW_REPO}/{WORKFLOW_FILE}");
    hprintln!("    pinned {} ({})", pin.sha, pin.label);
    hprintln!("    with   plugin-dir: {plugin_dir_input}");
    hprintln!("           tag-prefix: {tag_prefix}");
    if !linux_packages.is_empty() {
        hprintln!("           linux-packages: {linux_packages}");
    }
    if let Some(wake) = &wake_registry {
        hprintln!("           wake-registry: {wake}");
    }
    if tag_prefix != "v" {
        hprintln!();
        hprintln!(
            "  This repository holds more than one plugin, so this one releases on\n  \
             '{tag_prefix}<version>' — a bare 'v<version>' would start every plugin's workflow."
        );
    }

    match pin.source {
        PinSource::DefaultBranch => {
            hprintln!();
            hprintln!(
                "  Note: '{WORKFLOW_TAG}' does not exist in {WORKFLOW_REPO} yet, so this pins the"
            );
            hprintln!(
                "  current head of its default branch. Re-run `astra-plugin init-ci` once the"
            );
            hprintln!("  tag exists to move onto a released workflow.");
            hprintln!();
            // `ls_remote` answers with commits and knows nothing about the
            // files in them, so this cannot be turned into a check here without
            // adding an HTTP client. It is stated instead, because the failure
            // it warns about happens in GitHub Actions — after the author has
            // committed, tagged and pushed — and reads as a broken repository
            // rather than a missing upstream file.
            hprintln!(
                "  Not verified: whether {WORKFLOW_FILE} exists at that commit. If"
            );
            hprintln!(
                "  the tag push fails with 'invalid value workflow reference', it does not;"
            );
            hprintln!(
                "  pin one that does with `astra-plugin init-ci --ref <commit>`."
            );
        }
        PinSource::Existing => {
            hprintln!();
            hprintln!("  Note: could not reach {WORKFLOW_REPO}, so the existing pin was kept.");
        }
        _ => {}
    }

    hprintln!();
    hprintln!("  Next: commit this file, then release with");
    hprintln!("    astra-plugin version <semver>");
    hprintln!("  then commit, push and `astra-plugin publish`.");

    Ok(())
}

/// Nearest ancestor holding a `.git`, i.e. the directory GitHub treats as the
/// repository root.
///
/// Canonicalised first, and that is not incidental: `astra-plugin check .` in a
/// monorepo passes the relative path `.`, whose only ancestors are `.` and `""`.
/// Walking those finds nothing, the repository root silently becomes the plugin
/// directory, and every check that reads `.github/workflows` reports "no CI" at
/// a repository that has it.
pub fn repo_root(from: &Path) -> Option<PathBuf> {
    let from = from.canonicalize().ok()?;
    from.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

/// `plugin-dir:` as the reusable workflow wants it — forward slashes, relative
/// to the repository root, `.` when they are the same directory.
fn relative_input_path(root: &Path, plugin_dir: &Path) -> String {
    let rel = plugin_dir.strip_prefix(root).unwrap_or(Path::new("."));
    let s = rel.to_string_lossy().replace('\\', "/");
    if s.is_empty() { ".".to_string() } else { s }
}

/// Does this workflow's `plugin-dir` resolve to this plugin?
fn targets(root: &Path, wf: &ReleaseWorkflow, plugin_dir: &Path) -> bool {
    // No input at all means the default, `.` — the repository root.
    let input = wf.plugin_dir.as_deref().unwrap_or(".");
    // One component at a time: a canonical Windows path (`\\?\C:\…`) does not
    // read `/` as a separator, so `join("plugins/dice")` names nothing there.
    let named = input
        .split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .fold(root.to_path_buf(), |path, c| path.join(c));
    match (named.canonicalize(), plugin_dir.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// The tag namespace a plugin at `plugin_dir` should release under, when
/// nothing has been written down yet.
///
/// A repository holds one tag namespace and a monorepo holds several plugins,
/// so `v0.1.1` cannot mean all of them. Push it and every caller fires: the
/// ones whose `plugin.toml` says another version die on the workflow's tag
/// assertion, and the ones that agree race each other to create the same
/// Release. The id in the tag is what makes eleven plugins in one repository
/// releasable at all — and it is derived from `plugin-dir`, the same input
/// that already tells us which shape we are in, so an author never chooses it.
pub fn default_tag_prefix(plugin_dir_input: &str, id: &str) -> String {
    if plugin_dir_input == "." {
        "v".to_string()
    } else {
        format!("{id}-v")
    }
}

/// The tag prefix that will *actually* release this plugin: whatever its own
/// caller workflow declares, falling back to what `init-ci` would write.
///
/// Read from the workflow rather than recomputed, because an author is free to
/// hand-edit `tag-prefix:` and `astra-plugin version` must print the tag that
/// works, not the tag we would have chosen.
pub fn tag_prefix_for(plugin_dir: &Path) -> String {
    // The root below is canonical, and `.` or a symlinked path is not under it
    // by name: a monorepo plugin would be given the root's `v`.
    let canonical = plugin_dir.canonicalize();
    let plugin_dir = canonical.as_deref().unwrap_or(plugin_dir);
    let root = repo_root(plugin_dir).unwrap_or_else(|| plugin_dir.to_path_buf());
    if let Ok(Some((_, wf))) = find_release_workflow(plugin_dir)
        && targets(&root, &wf, plugin_dir)
    {
        // A caller with no `tag-prefix:` is one the reusable workflow defaults
        // to "v" for. Say the same thing it will.
        return wf
            .tag_prefix
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| "v".to_string());
    }
    let input = relative_input_path(&root, plugin_dir);
    let id = plugin_id(plugin_dir).unwrap_or_default();
    default_tag_prefix(&input, &id)
}

fn plugin_id(dir: &Path) -> Result<String> {
    let src = std::fs::read_to_string(dir.join("plugin.toml"))?;
    let doc: toml::Value = toml::from_str(&src).context("plugin.toml is not valid TOML")?;
    doc.get("plugin")
        .and_then(|p| p.get("id"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .context("plugin.toml has no [plugin] id")
}

fn short(sha: &str) -> String {
    sha.chars().take(10).collect()
}

/// Resolve the commit to pin.
fn resolve_pin(workflow_ref: Option<&str>, offline: bool, existing: Option<String>) -> Result<Pin> {
    if let Some(r) = workflow_ref {
        if is_commit_sha(r) {
            return Ok(Pin {
                sha: r.to_ascii_lowercase(),
                source: PinSource::Explicit,
                label: "--ref".to_string(),
            });
        }
        if offline {
            anyhow::bail!("--offline cannot resolve the ref '{r}'; pass --ref <40-hex commit>");
        }
        let sha = ls_remote(r)?.with_context(|| format!("{WORKFLOW_REPO} has no ref '{r}'"))?;
        return Ok(Pin {
            sha,
            source: PinSource::NamedRef,
            label: r.to_string(),
        });
    }

    if offline {
        let sha = existing.context(
            "--offline needs a pin to keep, and there is no .github/workflows/release.yml yet",
        )?;
        return Ok(Pin {
            sha,
            source: PinSource::Existing,
            label: "kept, offline".to_string(),
        });
    }

    match ls_remote_tag(WORKFLOW_TAG) {
        Ok(Some(sha)) => Ok(Pin {
            sha,
            source: PinSource::ReleaseTag,
            label: WORKFLOW_TAG.to_string(),
        }),
        // The tag does not exist yet. Pinning the default branch head is still
        // an immutable commit — the property that matters — it just is not a
        // reviewed release, so the caller is told.
        Ok(None) => {
            let sha = ls_remote("HEAD")?
                .with_context(|| format!("{WORKFLOW_REPO} answered but reported no HEAD"))?;
            Ok(Pin {
                sha,
                source: PinSource::DefaultBranch,
                label: "default branch".to_string(),
            })
        }
        Err(e) => match existing {
            Some(sha) => Ok(Pin {
                sha,
                source: PinSource::Existing,
                label: "kept, offline".to_string(),
            }),
            None => Err(e).context(
                "Could not resolve the workflow commit, and there is no existing pin to keep. \
                 Pass --ref <40-hex commit> to pin one by hand.",
            ),
        },
    }
}

/// The commit `init-ci` would pin right now, for `check --resolve-pin`.
///
/// `Ok(None)` means the remote answered and has neither the release tag nor a
/// HEAD, which should not happen; every network failure is an `Err`, so the
/// caller can report "not checked" rather than "stale".
pub fn current_upstream_pin() -> Result<Option<String>> {
    if let Some(sha) = ls_remote_tag(WORKFLOW_TAG)? {
        return Ok(Some(sha));
    }
    ls_remote("HEAD")
}

/// The COMMIT a release tag names, whether or not the tag is annotated.
///
/// SECURITY-adjacent, and it bit: `git ls-remote <url> refs/tags/<t>` with an
/// exact refspec returns exactly that ref and nothing else. For an **annotated**
/// tag that ref is the tag OBJECT, whose SHA is not a commit — and
/// `uses: repo/.github/workflows/x.yml@<sha>` takes a commit. Every author's
/// first release then died on `invalid value workflow reference`, which is the
/// failure the generated file's own note warns about, produced by the tool that
/// wrote the note.
///
/// It hid because a LIGHTWEIGHT tag points straight at the commit, so the exact
/// refspec returns the right answer and nothing looks wrong — and a release tag
/// carrying a message is the one you would actually cut.
///
/// Asking for both patterns makes the remote send the peeled `^{}` line beside
/// the tag object; [`ls_remote`] already prefers it. Two patterns rather than a
/// `refs/tags/<t>*` glob, because that glob would also match `<t>-rc1`.
fn ls_remote_tag(tag: &str) -> Result<Option<String>> {
    ls_remote_any(&tag_refspecs(tag))
}

/// The two patterns [`ls_remote_tag`] asks for. Split out so the thing that
/// actually went wrong — asking for one of them — is testable without a network.
fn tag_refspecs(tag: &str) -> [String; 2] {
    [format!("refs/tags/{tag}"), format!("refs/tags/{tag}^{{}}")]
}

pub fn is_commit_sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// One `git ls-remote`. `Ok(None)` means the remote answered and has no such
/// ref, which is a different fact from "the network is down" and is why this
/// is not a bare `Result<String>`.
fn ls_remote(reference: &str) -> Result<Option<String>> {
    ls_remote_any(&[reference.to_string()])
}

/// [`ls_remote`] over several patterns in one round trip.
fn ls_remote_any(references: &[String]) -> Result<Option<String>> {
    let url = format!("https://github.com/{WORKFLOW_REPO}.git");
    let mut cmd = Command::new("git");
    cmd
        // Without this, a private or renamed repo turns into a credential
        // prompt on a terminal that may not be attached to anything.
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["ls-remote", &url]);
    cmd.args(references);
    let out = cmd
        .output()
        .context("Failed to run `git ls-remote` — is git installed?")?;

    if !out.status.success() {
        anyhow::bail!(
            "git ls-remote {url} {} failed: {}",
            references.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }

    Ok(pick_sha(&String::from_utf8_lossy(&out.stdout)))
}

/// The SHA to pin, out of `git ls-remote` output.
///
/// An annotated tag's own object is not a commit. `^{}` is the peeled line, and
/// it is the one a workflow reference must use, so it wins whenever the remote
/// sent both — regardless of the order they arrive in. A lightweight tag sends
/// only the plain line, and that one already is the commit.
pub(crate) fn pick_sha(text: &str) -> Option<String> {
    let mut plain = None;
    for line in text.lines() {
        let mut parts = line.split('\t');
        let (Some(sha), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name.ends_with("^{}") {
            return Some(sha.to_string());
        }
        plain.get_or_insert_with(|| sha.to_string());
    }
    plain
}

/// The generated file. Verbatim output — no templating engine, no partial
/// rewrite of an existing file: `init-ci` owns this file completely, which is
/// what makes re-running it a safe way to upgrade.
///
/// `wake_registry` is the author's own `wake-registry:` value, kept from the
/// file being rewritten; `None` writes no line, which leaves the reusable
/// workflow's default (`true`) and keeps the file valid against a pin that
/// predates the input.
pub fn render(
    pin: &Pin,
    plugin_dir: &str,
    linux_packages: &str,
    tag_prefix: &str,
    wake_registry: Option<&str>,
) -> String {
    let wake_registry = match wake_registry {
        Some(v) => format!(
            "\n      # The registry wake is off: the registry finds each tag on its own, later.\n      \
             wake-registry: {v}"
        ),
        None => String::new(),
    };
    format!(
        r#"# astra-plugin init-ci template {template}
# Generated by `astra-plugin init-ci`. Re-run that command to upgrade the pin
# below; it keeps the inputs you set here.
#
# A tag is the whole release process:
#
#   astra-plugin version 0.2.0
#   git commit -am "release 0.2.0"
#   git tag {tag_prefix}0.2.0 && git push --tags
name: Release

on:
  push:
    # Narrowed to this plugin's own tag namespace, and it must stay in step with
    # `tag-prefix:` below. A glob wider than the prefix starts this workflow on
    # another plugin's tag, where it fails the version assertion; a glob
    # narrower than it never starts at all, and a release that silently does
    # nothing is the worst of the two.
    tags: ["{tag_prefix}*"]

# Required, and required HERE: a reusable workflow can only reduce the
# permissions its caller granted, never grant itself more. Leave all three.
permissions:
  contents: write       # create the Release and upload assets
  id-token: write       # mint the OIDC token that makes signing keyless
  attestations: write   # store the build attestation on GitHub

jobs:
  release:
    # Pinned by commit SHA, not by a moving tag: whoever can move `{tag}`
    # in {repo} would otherwise own the build step of every plugin
    # that trusts it — and that build step runs in YOUR repository with the
    # token above. `astra-plugin init-ci` keeps this line current.
    uses: {repo}/{file}@{sha}  # {label}
    with:
      plugin-dir: {plugin_dir}
      # The tag that releases THIS plugin, and nothing else in this repository.
      tag-prefix: "{tag_prefix}"
      # Extra apt packages the Linux build needs, e.g. "libasound2-dev pkg-config".
      linux-packages: "{linux_packages}"{wake_registry}
    # No `secrets: inherit`, deliberately. This workflow declares no secrets,
    # so the job that runs your build.rs and your npm lifecycle scripts has
    # nothing to leak.
"#,
        template = CALLER_TEMPLATE_VERSION,
        tag = WORKFLOW_TAG,
        repo = WORKFLOW_REPO,
        file = WORKFLOW_FILE,
        sha = pin.sha,
        label = pin.label,
        plugin_dir = plugin_dir,
        tag_prefix = tag_prefix,
        linux_packages = linux_packages,
        wake_registry = wake_registry,
    )
}

/// The author-owned workflow: the template file with its values swapped in. `cli_version` is a parameter so that a golden of the output does not
/// move with every release of the CLI; the one caller passes
/// [`TOOLING_CLI_VERSION`].
///
/// Callers have already refused the characters that would change what a quoted
/// scalar means ([`ensure_yaml_safe`]).
pub fn render_author_owned(
    plugin_dir: &str,
    linux_packages: &str,
    tag_prefix: &str,
    cli_version: &str,
) -> String {
    AUTHOR_OWNED_TEMPLATE
        .replace("@@TEMPLATE_VERSION@@", &AUTHOR_OWNED_VERSION.to_string())
        .replace("@@PLUGIN_DIR@@", plugin_dir)
        .replace("@@TAG_PREFIX@@", tag_prefix)
        .replace("@@CLI_VERSION@@", cli_version)
        .replace("@@LINUX_PACKAGES@@", linux_packages)
}

// ── reading one back ────────────────────────────────────────────────────────
//
// This is a targeted scan, not a YAML parse, and the distinction is worth
// stating plainly: the CLI has no YAML dependency, and adding a deprecated or
// unmaintained one to read a file this same command generates would be a poor
// trade. It reads indentation and `key: value`, which is enough for the
// generated file and for any hand edit that stays in block style. A workflow
// written in flow style (`permissions: {contents: write}`) reads as "not
// found", so `check` reports what it did not find rather than claiming a pass.

/// What `check` needs to know about a caller workflow.
#[derive(Debug, Default, Clone)]
pub struct ReleaseWorkflow {
    /// `owner/repo` from the `uses:` line.
    pub uses_repo: Option<String>,
    /// Whatever followed the `@`.
    pub uses_ref: Option<String>,
    pub plugin_dir: Option<String>,
    /// `tag-prefix:`, absent when the caller relies on the workflow's `"v"`.
    pub tag_prefix: Option<String>,
    pub linux_packages: Option<String>,
    /// `wake-registry:`, absent when the caller relies on the workflow's
    /// default (`true`). Read so that a rewrite keeps an author's opt-out.
    pub wake_registry: Option<String>,
    /// Top-level `permissions:` mapping.
    pub permissions: BTreeMap<String, String>,
    pub secrets_inherit: bool,
    /// The file is an author-owned workflow `init-ci` wrote: its first line is
    /// [`AUTHOR_OWNED_MARKER`]. Its `plugin_dir`, `tag_prefix` and
    /// `linux_packages` are then read from the top-level `env:` block
    /// (`PLUGIN_DIR`, `TAG_PREFIX`, `LINUX_PACKAGES`), not from a `with:`.
    pub author_owned: bool,
    /// A `tags:` key under `on: push:`.
    pub tag_trigger: bool,
    /// The raw `tags:` value, so `check` can tell whether the trigger can fire
    /// on the tag `tag-prefix` asks for. A trigger and a prefix that disagree
    /// are a plugin that never releases, and nothing else reports it.
    pub tag_globs: Vec<String>,
}

/// Which of `init-ci`'s two shapes a workflow file is, if either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowKind {
    /// Calls the reusable workflow.
    Reusable,
    /// The short workflow the author owns.
    AuthorOwned,
    /// Neither: some other workflow.
    Foreign,
}

impl ReleaseWorkflow {
    /// True when this file calls the Astra reusable workflow at all.
    pub fn is_astra_release(&self) -> bool {
        self.uses_ref.is_some()
    }

    pub fn kind(&self) -> WorkflowKind {
        if self.author_owned {
            WorkflowKind::AuthorOwned
        } else if self.is_astra_release() {
            WorkflowKind::Reusable
        } else {
            WorkflowKind::Foreign
        }
    }

    /// One of the two shapes `init-ci` writes.
    pub fn is_init_ci_file(&self) -> bool {
        self.kind() != WorkflowKind::Foreign
    }
}

/// The workflow `init-ci` wrote that releases *this* plugin, if there is one —
/// a caller of the reusable workflow or an author-owned one.
///
/// Every `*.yml`/`*.yaml` under `.github/workflows/` is read, not just
/// `release.yml`: an author is free to name it anything, and a check that only
/// looked at one filename would report "no release workflow" at a repository
/// that has a perfectly good one.
///
/// When several call the reusable workflow — the normal shape of a monorepo,
/// one caller per plugin — the one whose `plugin-dir` resolves to this
/// directory wins. Without that, `check` in `plugins/b` would read `plugins/a`'s
/// workflow and report that its `plugin-dir` is wrong, which is both false and
/// unfixable.
pub fn find_release_workflow(plugin_dir: &Path) -> Result<Option<(PathBuf, ReleaseWorkflow)>> {
    let all = all_release_workflows(plugin_dir)?;
    if all.is_empty() {
        return Ok(None);
    }
    let root = repo_root(plugin_dir).unwrap_or_else(|| plugin_dir.to_path_buf());
    if let Some(mine) = all.iter().find(|(_, wf)| targets(&root, wf, plugin_dir)) {
        return Ok(Some(mine.clone()));
    }
    // No match: return the first anyway, so the caller reports the mismatch
    // rather than "no release workflow", which would send the author to
    // `init-ci` when the real problem is a wrong `plugin-dir`.
    Ok(all.into_iter().next())
}

fn all_release_workflows(plugin_dir: &Path) -> Result<Vec<(PathBuf, ReleaseWorkflow)>> {
    let mut out = Vec::new();
    for path in workflow_files(plugin_dir)? {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let wf = parse_release_workflow(&text);
        if wf.is_init_ci_file() {
            out.push((path, wf));
        }
    }
    Ok(out)
}

/// `<repo root>/.github/workflows`, if it exists.
pub fn workflows_dir(plugin_dir: &Path) -> Option<PathBuf> {
    let root = repo_root(plugin_dir).unwrap_or_else(|| plugin_dir.to_path_buf());
    let dir = root.join(".github").join("workflows");
    dir.is_dir().then_some(dir)
}

/// Every `*.yml`/`*.yaml` under the repository's `.github/workflows`.
pub fn workflow_files(plugin_dir: &Path) -> Result<Vec<PathBuf>> {
    let Some(dir) = workflows_dir(plugin_dir) else {
        return Ok(Vec::new());
    };
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir)
        .with_context(|| format!("Failed to read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "yml" || e == "yaml")
        })
        .collect();
    // Deterministic: two workflows both calling it would otherwise be reported
    // differently depending on readdir order.
    entries.sort();
    Ok(entries)
}

/// Whether pushing a tag beginning with `tag` can start a workflow of this
/// repository (`on: push: tags:`) — any workflow, not only `init-ci`'s. An
/// empty list is a `tags:` written as a block, which the reader here does not
/// take apart: it gets the benefit of the doubt.
pub fn some_workflow_starts_on(plugin_dir: &Path, tag: &str) -> bool {
    workflow_files(plugin_dir)
        .unwrap_or_default()
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse_release_workflow(&text))
        .any(|wf| {
            wf.tag_trigger
                && (wf.tag_globs.is_empty()
                    || wf
                        .tag_globs
                        .iter()
                        .any(|g| crate::commands::validate::glob_can_match(g, tag)))
        })
}

/// Whether `wf`, found by [`find_release_workflow`], builds this directory.
pub fn builds(plugin_dir: &Path, wf: &ReleaseWorkflow) -> bool {
    let Ok(dir) = plugin_dir.canonicalize() else {
        return false;
    };
    let root = repo_root(&dir).unwrap_or_else(|| dir.clone());
    targets(&root, wf, &dir)
}

pub fn parse_release_workflow(text: &str) -> ReleaseWorkflow {
    let mut wf = ReleaseWorkflow::default();

    // Indent of the `permissions:`/`on:`/`uses:` blocks currently being read,
    // so a nested `permissions:` under a job is not mistaken for the top-level
    // one (a called workflow cannot be granted permissions per-job by its
    // caller, so only the top-level block counts).
    let mut permissions_indent: Option<usize> = None;
    let mut on_indent: Option<usize> = None;
    let mut push_indent: Option<usize> = None;
    let mut with_indent: Option<usize> = None;
    // The top-level `env:` block, read only for an author-owned file.
    let mut env_indent: Option<usize> = None;

    wf.author_owned = text
        .lines()
        .next()
        .is_some_and(|l| l.starts_with(AUTHOR_OWNED_MARKER));

    for raw in text.lines() {
        let line = strip_comment(raw);
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();

        // Leaving a block we were reading.
        if permissions_indent.is_some_and(|i| indent <= i) {
            permissions_indent = None;
        }
        if with_indent.is_some_and(|i| indent <= i) {
            with_indent = None;
        }
        if env_indent.is_some_and(|i| indent <= i) {
            env_indent = None;
        }
        if push_indent.is_some_and(|i| indent <= i) {
            push_indent = None;
        }
        if on_indent.is_some_and(|i| indent <= i) {
            on_indent = None;
        }

        if let Some(pi) = permissions_indent
            && indent > pi
            && let Some((k, v)) = split_kv(trimmed)
        {
            wf.permissions.insert(k.to_string(), v.to_string());
            continue;
        }

        if let Some(ei) = env_indent
            && indent > ei
            && let Some((k, v)) = split_kv(trimmed)
        {
            match k {
                "PLUGIN_DIR" => wf.plugin_dir = Some(unquote(v)),
                "TAG_PREFIX" => wf.tag_prefix = Some(unquote(v)),
                "LINUX_PACKAGES" => wf.linux_packages = Some(unquote(v)),
                _ => {}
            }
            continue;
        }

        if let Some(wi) = with_indent
            && indent > wi
            && let Some((k, v)) = split_kv(trimmed)
        {
            match k {
                "plugin-dir" => wf.plugin_dir = Some(unquote(v)),
                "tag-prefix" => wf.tag_prefix = Some(unquote(v)),
                "linux-packages" => wf.linux_packages = Some(unquote(v)),
                "wake-registry" => wf.wake_registry = Some(unquote(v)),
                _ => {}
            }
            continue;
        }

        if let Some((k, v)) = split_kv(trimmed) {
            match k {
                "permissions" if indent == 0 && v.is_empty() => permissions_indent = Some(indent),
                "env" if indent == 0 && v.is_empty() && wf.author_owned => env_indent = Some(indent),
                "on" if indent == 0 => on_indent = Some(indent),
                "push" if on_indent.is_some_and(|i| indent > i) => push_indent = Some(indent),
                "tags" if push_indent.is_some_and(|i| indent > i) => {
                    wf.tag_trigger = true;
                    wf.tag_globs = parse_flow_list(v);
                }
                "with" if v.is_empty() => with_indent = Some(indent),
                "secrets" if v.trim() == "inherit" => wf.secrets_inherit = true,
                "uses" if v.contains(WORKFLOW_FILE) => {
                    let value = unquote(v);
                    let (target, at) = match value.rsplit_once('@') {
                        Some((t, a)) => (t, Some(a.to_string())),
                        None => (value.as_str(), None),
                    };
                    wf.uses_repo = target
                        .strip_suffix(&format!("/{WORKFLOW_FILE}"))
                        .map(str::to_string);
                    wf.uses_ref = at;
                }
                _ => {}
            }
        }
    }

    wf
}

/// Drop a trailing `# …`, without eating a `#` that is inside a quoted scalar.
fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            // A `#` only starts a comment at the start of a line or after
            // whitespace — `a#b` is the scalar `a#b`.
            None if b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                return &line[..i];
            }
            None => {}
        }
    }
    line
}

fn split_kv(trimmed: &str) -> Option<(&str, &str)> {
    let t = trimmed.strip_prefix("- ").unwrap_or(trimmed);
    let (k, v) = t.split_once(':')?;
    let k = k.trim();
    if k.is_empty() || k.contains(' ') {
        return None;
    }
    Some((k, v.trim()))
}

/// A YAML flow sequence on one line: `["v*", "x"]` -> `["v*", "x"]`.
///
/// Returns empty for anything else, including the block form
/// (`tags:` then `- "v*"` on the next lines). Empty therefore means "could not
/// tell", never "there are none" — the one caller treats it that way and stays
/// quiet rather than reporting a glob mismatch it did not actually read.
fn parse_flow_list(v: &str) -> Vec<String> {
    let v = v.trim();
    let Some(inner) = v.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    inner
        .split(',')
        .map(unquote)
        .filter(|s| !s.is_empty())
        .collect()
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return v[1..v.len() - 1].to_string();
        }
    }
    v.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GitHub's heading slug, as `docs/tools/linkcheck.py` computes it: strip
    /// markup, lowercase, drop punctuation except `-` and `_`, spaces to `-`.
    fn slug(heading: &str) -> String {
        heading
            .chars()
            .filter(|c| !matches!(c, '`' | '*'))
            .flat_map(char::to_lowercase)
            .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-' || *c == '_')
            .map(|c| if c == ' ' { '-' } else { c })
            .collect()
    }

    fn docs_en(rel: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/en").join(rel))
            .unwrap_or_else(|e| panic!("docs/en/{rel}: {e}"))
    }

    /// ID-14: the CLI links the section that says what a binding token is.
    /// A heading renamed in docs/en would otherwise leave every author who
    /// binds with a link to the top of a long page and no sentence about it.
    #[test]
    fn the_printed_docs_anchors_exist() {
        // `init-ci --binding` prints the first; the agent key's refusals print
        // the second.
        for url in [BINDING_DOCS_URL, crate::agent_key::KEYS_DOCS_URL] {
            let (page, anchor) = url
                .strip_prefix("https://github.com/mihailinl/AstraPlugins/blob/master/docs/en/")
                .and_then(|r| r.split_once('#'))
                .expect("the URL points into docs/en on master, with an anchor");
            let text = docs_en(page);
            let anchors: Vec<String> = text
                .lines()
                .filter_map(|l| l.strip_prefix("## ").or_else(|| l.strip_prefix("### ")))
                .map(slug)
                .collect();
            assert!(
                anchors.iter().any(|a| a == anchor),
                "docs/en/{page} has no heading whose anchor is #{anchor}, and the CLI prints that \
                 link. Headings there: {anchors:?}"
            );
        }
    }

    /// ID-16 as 0.14.0 words it, and as MIG-14's notices and the panel's mint
    /// page word it: the line keeps a token alive when it is on the default
    /// branch WHEN THE RULE IS APPLIED. "At expiry" or "by then" reads as one
    /// test at day 30, under which a line committed once and deleted keeps a
    /// token alive for ever — the wording ID-16 was changed to rule out.
    #[test]
    fn the_expiry_sentence_says_when_the_rule_is_applied() {
        let page = docs_en("5-publish/get-listed.md");
        let start = page.find("## Bind your repository").expect("the binding section");
        let end = page[start + 3..].find("\n## ").map_or(page.len(), |i| start + 3 + i);
        let section = &page[start..end];
        let flat = section.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains("expires 30 days after its mint unless a live submission names it or its \
                           line is on the repository's default branch when the rule is applied"),
            "the expiry sentence no longer says \"when the rule is applied\""
        );
        assert!(
            flat.contains("without the line on the default branch mints again"),
            "the consequent must say WITHOUT the line (0.15.0, n25)"
        );
        for wrong in ["at expiry", "by then"] {
            assert!(!flat.contains(wrong), "the binding section says {wrong:?}; ID-16 re-tests the line before each expiry decision");
        }
    }

    fn pin(sha: &str) -> Pin {
        Pin {
            sha: sha.to_string(),
            source: PinSource::Explicit,
            label: "--ref".to_string(),
        }
    }

    /// The release tag must be resolved to a COMMIT, not to the tag object.
    ///
    /// `git ls-remote <url> refs/tags/<t>` with an exact refspec returns exactly
    /// that ref. For an annotated tag — which a release tag with a message is —
    /// that is the tag object, and its SHA is not a commit.
    /// `uses: repo/.github/workflows/x.yml@<sha>` takes a commit, so every
    /// author's first release died on `invalid value workflow reference`: the
    /// exact failure the generated file warns about, caused by the tool that
    /// wrote the warning.
    ///
    /// It stayed hidden because a LIGHTWEIGHT tag points straight at the commit,
    /// so the one-pattern lookup is right and nothing looks wrong.
    #[test]
    fn a_tag_lookup_asks_for_the_peeled_ref_too() {
        let specs = tag_refspecs("plugin-release/v1");
        assert_eq!(specs[0], "refs/tags/plugin-release/v1");
        assert_eq!(
            specs[1], "refs/tags/plugin-release/v1^{}",
            "without the peeled pattern the remote never sends the commit an \
             annotated tag points at, and the pin is a tag object no workflow can use",
        );
    }

    /// …and when the remote sends both, the peeled line wins.
    ///
    /// The two halves are separate failures: asking for one pattern (fixed
    /// above) and preferring the wrong line. This pins the second, which was
    /// always right and is worth keeping that way.
    #[test]
    fn the_peeled_line_wins_however_the_remote_orders_them() {
        let tag_object = "4d92cef493a33a6238f809d401cd206151038620";
        let commit = "6d681bcb9e815bebd7f2f6e065037b1ba71a03c9";
        for text in [
            format!("{tag_object}\trefs/tags/t\n{commit}\trefs/tags/t^{{}}\n"),
            format!("{commit}\trefs/tags/t^{{}}\n{tag_object}\trefs/tags/t\n"),
        ] {
            assert_eq!(pick_sha(&text).as_deref(), Some(commit), "{text:?}");
        }
        // A lightweight tag sends one line, and it is already the commit.
        assert_eq!(
            pick_sha(&format!("{commit}\trefs/tags/t\n")).as_deref(),
            Some(commit),
        );
    }

    #[test]
    fn render_round_trips_through_the_reader() {
        let sha = "4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902";
        let text = render(
            &pin(sha),
            "plugins/dice-roller",
            "libasound2-dev pkg-config",
            "dice-roller-v",
            None,
        );
        let wf = parse_release_workflow(&text);

        assert_eq!(wf.uses_repo.as_deref(), Some(WORKFLOW_REPO));
        assert_eq!(wf.uses_ref.as_deref(), Some(sha));
        assert_eq!(wf.plugin_dir.as_deref(), Some("plugins/dice-roller"));
        assert_eq!(
            wf.linux_packages.as_deref(),
            Some("libasound2-dev pkg-config")
        );
        assert_eq!(wf.tag_prefix.as_deref(), Some("dice-roller-v"));
        assert!(wf.tag_trigger);
        // The trigger and the prefix are the two halves that must agree, and
        // the generated file is the one place they are guaranteed to.
        assert_eq!(wf.tag_globs, vec!["dice-roller-v*".to_string()]);
        assert!(!wf.secrets_inherit);
        for p in REQUIRED_PERMISSIONS {
            assert_eq!(wf.permissions.get(*p).map(String::as_str), Some("write"));
        }
    }

    /// An author's `wake-registry: false` survives a rewrite, and nobody else
    /// gets the line. The opt-out is the author's; a fresh file and a file that
    /// never set it write nothing, because a caller pinned to a commit older
    /// than the `notify` job cannot pass an input that commit does not declare.
    #[test]
    fn the_wake_opt_out_round_trips_and_is_never_invented() {
        let sha = "4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902";

        let off = render(&pin(sha), ".", "", "v", Some("false"));
        assert!(off.contains("\n      wake-registry: false\n"), "{off}");
        let wf = parse_release_workflow(&off);
        assert_eq!(wf.wake_registry.as_deref(), Some("false"));
        // The line sits inside `with:`, so the inputs either side still read.
        assert_eq!(wf.plugin_dir.as_deref(), Some("."));
        assert_eq!(wf.linux_packages.as_deref(), Some(""));
        assert_eq!(wf.uses_ref.as_deref(), Some(sha));
        // And it is the same file the next render writes from what it read.
        assert_eq!(
            render(&pin(sha), ".", "", "v", wf.wake_registry.as_deref()),
            off
        );

        let on = render(&pin(sha), ".", "", "v", None);
        assert!(!on.contains("wake-registry"), "{on}");
        assert_eq!(parse_release_workflow(&on).wake_registry, None);
    }

    /// The same, end to end: `init-ci --offline` over a caller that turned the
    /// wake off rewrites it with the wake still off, and over one that did not
    /// writes no `wake-registry:` at all.
    #[test]
    fn init_ci_keeps_the_authors_wake_opt_out() {
        let sha = "4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902";
        for (before, want) in [
            (Some("false"), Some("false")),
            (Some("true"), None),
            (None, None),
        ] {
            let dir = std::env::temp_dir().join(format!(
                "astra-init-ci-wake-{}-{}",
                before.unwrap_or("absent"),
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
            std::fs::create_dir_all(dir.join(".git")).unwrap();
            std::fs::write(
                dir.join("plugin.toml"),
                "[plugin]\nid = \"wake-test\"\nversion = \"0.1.0\"\n",
            )
            .unwrap();
            let mut caller = render(&pin(sha), ".", "", "v", None);
            if let Some(v) = before {
                caller = caller.replace(
                    "      linux-packages: \"\"\n",
                    &format!("      linux-packages: \"\"\n      wake-registry: {v}\n"),
                );
            }
            std::fs::write(dir.join(CALLER_FILE), &caller).unwrap();

            run(InitCiOptions {
                path: dir.to_str().unwrap(),
                workflow_ref: None,
                linux_packages: None,
                offline: true,
                binding: None,
                agent_key: false,
                reusable: false,
            })
            .unwrap();

            let after = std::fs::read_to_string(dir.join(CALLER_FILE)).unwrap();
            assert_eq!(
                parse_release_workflow(&after).wake_registry.as_deref(),
                want,
                "before {before:?}:\n{after}"
            );
            assert_eq!(parse_release_workflow(&after).uses_ref.as_deref(), Some(sha));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The generated caller reaches exactly one thing: the reusable workflow.
    ///
    /// This file stops being ours the moment it is written. `init-ci` renders
    /// it into the author's repository, where it stays and keeps running —
    /// supported for twelve months after the first CLI release that stops
    /// emitting this template (ID-73). So a call added here is a call we have
    /// promised to keep answering for a year, from a job holding
    /// `contents: write`, `id-token: write` and `attestations: write` in
    /// somebody else's repository. The one call there is, ID-32's
    /// `author.wake`, lives in the reusable workflow's `notify` job (ID-72,
    /// since contract 5.8.0), which reaches an author only through a commit
    /// the root ceremony lists in trust.json — so this file never needs to
    /// make it, and FLOW-56 holds here by construction rather than by care.
    ///
    /// C25 in `tools/check-registry-mirrors.py` asserts the same over the
    /// template as TEXT, so that it runs in `couplings`, where there is no
    /// Rust toolchain. This half reads what `render()` actually produces for
    /// a real pin, which is the thing the author ends up with.
    #[test]
    fn the_generated_caller_calls_nothing_but_the_reusable_workflow() {
        let text = render(
            &pin("4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902"),
            ".",
            "",
            "v",
            None,
        );

        for literal in [
            "api.minice.ai",
            "/plugins/v1",
            "author/wake",
            "astra.plugins.author-wake",
            "ACTIONS_ID_TOKEN_REQUEST_",
        ] {
            assert!(
                !text.contains(literal),
                "the generated caller names {literal:?}. The wake belongs to \
                 the reusable workflow's `notify` job (ID-72); read `rule_C25` \
                 in tools/check-registry-mirrors.py before deleting this \
                 assertion: a second call is a contract change first, and \
                 then the matching C25 clause comes out in the same commit as \
                 a test that runs it against a refusing endpoint and an \
                 unreachable one, both green (FLOW-56).",
            );
        }

        // Nothing fetches, and nothing runs. The file is a `uses:` and its
        // inputs; a `run:` step in it would be new in kind, not in degree.
        for fetcher in ["curl", "wget", "Invoke-WebRequest", "run:"] {
            assert!(
                !text.contains(fetcher),
                "the generated caller contains {fetcher:?}, so it does \
                 something other than call the reusable workflow",
            );
        }

        // The one thing it does reach, spelled out — so that a template which
        // stopped calling the workflow altogether fails here instead of
        // passing every assertion above by being empty.
        assert!(text.contains(&format!("uses: {WORKFLOW_REPO}/{WORKFLOW_FILE}@")));
        assert_eq!(text.matches("uses:").count(), 1);
    }

    /// AP-24: the first line of a generated caller names its template
    /// version, the number `spec/init-ci-templates.yaml` and the registry's
    /// token file list. Read back as the file's own first line, from every
    /// shape `render()` is called with, so a header moved below a comment or
    /// spelled from a literal instead of the constant is red here.
    #[test]
    fn the_first_line_names_the_template_version() {
        let sha = "0".repeat(40);
        let want = format!("# astra-plugin init-ci template {CALLER_TEMPLATE_VERSION}");
        for (dir, packages, prefix) in [(".", "", "v"), ("plugins/dice", "libasound2-dev", "dice-v")] {
            let text = render(&pin(&sha), dir, packages, prefix, None);
            assert_eq!(
                text.lines().next(),
                Some(want.as_str()),
                "the generated caller's first line must be {want:?}; it starts:\n{}",
                text.lines().take(3).collect::<Vec<_>>().join("\n")
            );
            assert_eq!(
                text.matches("# astra-plugin init-ci template ").count(),
                1,
                "the template marker appears more than once"
            );
        }
    }

    /// The whole point of the generated file: two runs at the same pin must
    /// produce identical bytes, or "re-run it to upgrade" is a lie that shows
    /// up as noise in every diff.
    #[test]
    fn render_is_deterministic() {
        let sha = "0".repeat(40);
        assert_eq!(
            render(&pin(&sha), ".", "", "v", None),
            render(&pin(&sha), ".", "", "v", None)
        );
    }

    /// The monorepo rule, which is the whole reason `tag-prefix` exists: a
    /// repository root keeps the bare `v`, and anything below it takes the
    /// plugin's id. Eleven plugins sharing `v0.1.1` is eleven workflows firing
    /// on one tag.
    #[test]
    fn a_monorepo_plugin_gets_its_own_tag_namespace() {
        assert_eq!(default_tag_prefix(".", "dice-roller"), "v");
        assert_eq!(
            default_tag_prefix("examples/dice-roller", "dice-roller"),
            "dice-roller-v"
        );
        // The id, not the directory: examples/companion carries the id
        // `companion-cat`, and the tag has to be the one the registry lists.
        assert_eq!(
            default_tag_prefix("examples/companion", "companion-cat"),
            "companion-cat-v"
        );
    }

    /// A generated file's trigger must be able to fire on its own prefix, and a
    /// caller left on `v*` in a monorepo must not.
    #[test]
    fn the_trigger_and_the_prefix_are_checked_against_each_other() {
        assert!(crate::commands::validate::glob_can_match("v*", "v"));
        assert!(crate::commands::validate::glob_can_match(
            "dice-roller-v*",
            "dice-roller-v"
        ));
        // The bug this catches: prefix moved to the monorepo form, glob left
        // behind. The tag lands and nothing runs.
        assert!(!crate::commands::validate::glob_can_match(
            "v*",
            "dice-roller-v"
        ));
        // Block-style `tags:` reads as "could not tell", never as "none".
        assert!(parse_flow_list("").is_empty());
        assert_eq!(parse_flow_list(r#"["a*", 'b*']"#), vec!["a*", "b*"]);
    }

    /// A job-level `permissions:` is not the caller's grant, and reading it as
    /// one would pass a workflow whose top-level block is missing entirely.
    #[test]
    fn nested_permissions_are_not_the_top_level_block() {
        let text = "\
name: Release
on:
  push:
    tags: [\"v*\"]
jobs:
  release:
    permissions:
      contents: write
      id-token: write
      attestations: write
    uses: mihailinl/AstraPlugins/.github/workflows/plugin-release.yml@abc
";
        let wf = parse_release_workflow(text);
        assert!(wf.is_astra_release());
        assert!(wf.permissions.is_empty(), "{:?}", wf.permissions);
    }

    #[test]
    fn secrets_inherit_is_seen() {
        let text = "\
jobs:
  release:
    uses: mihailinl/AstraPlugins/.github/workflows/plugin-release.yml@abc
    secrets: inherit
";
        assert!(parse_release_workflow(text).secrets_inherit);
    }

    #[test]
    fn a_hash_inside_a_quoted_scalar_is_not_a_comment() {
        assert_eq!(
            strip_comment("  key: \"a # b\"  # tail"),
            "  key: \"a # b\"  "
        );
        assert_eq!(strip_comment("  key: a#b"), "  key: a#b");
    }

    #[test]
    fn commit_shas_are_recognised_and_tags_are_not() {
        assert!(is_commit_sha("4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902"));
        assert!(!is_commit_sha("v1"));
        assert!(!is_commit_sha("plugin-release/v1"));
        assert!(!is_commit_sha("4f1a9c2e"));
    }

    // ── the author-owned workflow (the default) ─────────────────────────────

    use yaml_rust2::{Yaml, YamlLoader};

    const SHA: &str = "4f1a9c2e6b8d3057af21e94c7b0d6a58e3c1f902";

    fn golden_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)
    }

    /// Compare against a golden file; `UPDATE_GOLDEN=1` rewrites it, and the
    /// diff is what a reviewer reads.
    fn assert_golden(name: &str, got: &str) {
        let path = golden_path(name);
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, got).unwrap();
        }
        assert_frozen(name, got);
    }

    /// Compare against a golden that is never rewritten from this code: what
    /// the binary built from master wrote before the default changed.
    fn assert_frozen(name: &str, got: &str) {
        let path = golden_path(name);
        let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            got == want,
            "{name} is not what init-ci writes any more. A golden that is meant to change is \
             rerun with UPDATE_GOLDEN=1, and its diff read.\n--- got ---\n{got}"
        );
    }

    /// A scratch repository with one plugin per `(directory, id)`.
    fn scratch_repo(tag: &str, plugins: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("astra-init-ci-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        for (rel, id) in plugins {
            let d = dir.join(rel);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("plugin.toml"),
                format!("[plugin]\nid = \"{id}\"\nversion = \"0.1.0\"\n"),
            )
            .unwrap();
        }
        dir
    }

    fn opts(path: &Path) -> InitCiOptions<'_> {
        InitCiOptions {
            path: path.to_str().unwrap(),
            workflow_ref: None,
            linux_packages: None,
            offline: false,
            binding: None,
            agent_key: false,
            reusable: false,
        }
    }

    fn yaml(text: &str) -> Yaml {
        let mut docs = YamlLoader::load_from_str(text).expect("the generated file is YAML");
        assert_eq!(docs.len(), 1, "one document");
        docs.remove(0)
    }

    fn default_render() -> String {
        render_author_owned(".", "", "v", "0.5.2")
    }

    /// The default output, as a snapshot, and as something GitHub could read:
    /// it parses, it calls no reusable workflow of ours, and every action it
    /// does use is pinned to a commit.
    #[test]
    fn the_default_is_a_short_workflow_that_calls_no_reusable_workflow() {
        let text = default_render();
        assert_golden("init-ci-author-owned-single.yml", &text);
        assert!(!text.contains("@@"), "a placeholder was left in:\n{text}");
        assert_eq!(text.lines().next(), Some(format!("{AUTHOR_OWNED_MARKER} {AUTHOR_OWNED_VERSION}").as_str()));

        let doc = yaml(&text);
        let jobs = doc["jobs"].as_hash().expect("jobs");
        let names: Vec<_> = jobs.keys().filter_map(Yaml::as_str).collect();
        assert_eq!(names, ["plan", "build", "release"]);

        // Nothing calls a workflow of ours, or any reusable workflow at all:
        // a job-level `uses:` is the one shape that would.
        for (name, job) in jobs {
            assert!(job["uses"].is_badvalue(), "job {name:?} calls a reusable workflow");
        }
        assert!(!text.contains("plugin-release.yml"), "{text}");
        assert!(!text.contains(WORKFLOW_REPO), "{text}");
        assert!(!text.contains(WORKFLOW_FILE), "{text}");

        // Every action is pinned to a 40-hex commit, like the reusable
        // workflow's, so `astra-plugin doctor` has nothing to flag in it.
        let mut uses = 0;
        for line in text.lines().map(str::trim).filter(|l| l.contains("uses:")) {
            let spec = line.split("uses:").nth(1).unwrap().split_whitespace().next().unwrap();
            let (_, sha) = spec.rsplit_once('@').unwrap_or_else(|| panic!("unpinned: {line}"));
            assert!(is_commit_sha(sha), "not pinned to a commit: {line}");
            uses += 1;
        }
        assert!(uses >= 8, "the actions were counted: {uses}");

        // The one job that holds a write token runs no code of the author's,
        // and the file asks for exactly the three grants it needs.
        assert_eq!(doc["permissions"]["contents"].as_str(), Some("read"));
        for job in ["plan", "build"] {
            assert!(jobs[&Yaml::from_str(job)]["permissions"].is_badvalue(), "{job} asks for more than the top level");
        }
        let release = &doc["jobs"]["release"]["permissions"];
        for p in REQUIRED_PERMISSIONS {
            assert_eq!(release[*p].as_str(), Some("write"), "release lacks {p}: write");
        }
        assert_eq!(release.as_hash().unwrap().len(), REQUIRED_PERMISSIONS.len());
        assert!(!text.contains("secrets: inherit"));
    }

    /// It builds with a released CLI, exactly pinned — and says which.
    #[test]
    fn it_installs_one_exact_released_cli_from_crates_io() {
        let text = render_author_owned(".", "", "v", "0.5.2");
        assert_eq!(yaml(&text)["env"]["ASTRA_PLUGIN_VERSION"].as_str(), Some("0.5.2"));
        assert!(
            text.contains(r#"cargo install astra-plugin-cli --version "=$ASTRA_PLUGIN_VERSION" --locked"#),
            "the install must be exact (`=`) and locked: {text}"
        );
        // Never a moving ref: no git source, no branch, no `latest`.
        for moving in ["--git", "--branch", "latest", "@master", "@main"] {
            assert!(!text.contains(moving), "{moving:?} in the generated workflow");
        }
        // And the version the CLI writes is one that exists: its own.
        let v = &TOOLING_CLI_VERSION;
        assert!(v.split('.').count() == 3 && v.split('.').all(|p| p.chars().next().is_some_and(|c| c.is_ascii_digit())), "{v}");
    }

    /// Every promise in the brief about what the generated file does, found in
    /// the file: the build command, the release assets and their names, and
    /// attestation on by default but never a condition.
    #[test]
    fn it_builds_reproducibly_and_publishes_what_the_registry_reads() {
        let text = default_render();
        for needle in [
            "astra-plugin build . --target \"${{ matrix.target }}\" --reproducible --no-sign",
            // `<id>-<version>-<target>.astraplugin`: the name the registry's
            // ingest parses the plugin id and platform key out of.
            "f\"{pid}-{ver}-{t}.astraplugin\"",
            "sha256sum -- *.astraplugin > SHA256SUMS.txt",
            "$PLUGIN_ID-$VERSION.sigstore.jsonl",
            "gh release upload \"$TAG\" dist/* --clobber",
            "gh release edit \"$TAG\" --draft=false",
            "actions/attest-build-provenance@",
        ] {
            assert!(text.contains(needle), "missing {needle:?}:\n{text}");
        }
        let doc = yaml(&text);
        let attest = doc["jobs"]["release"]["steps"]
            .as_vec()
            .unwrap()
            .iter()
            .find(|s| s["uses"].as_str().is_some_and(|u| u.starts_with("actions/attest-build-provenance@")))
            .expect("an attestation step");
        assert_eq!(attest["continue-on-error"].as_bool(), Some(true), "attestation is a badge, not a condition");
        // `check` is advice here: its failure is turned into a warning.
        assert!(text.contains("astra-plugin check . || echo \"::warning::"), "{text}");
        assert!(!text.contains("check --strict"), "{text}");
    }

    /// The generated file is no more able to reach a Minice service than the
    /// reusable caller is (C25, FLOW-56): its one network use is GitHub's and
    /// crates.io's, and the registry finds the tag on its own.
    #[test]
    fn the_default_calls_no_minice_service() {
        let text = default_render();
        for literal in ["api.minice.ai", "/plugins/v1", "author/wake", "astra.plugins.author-wake", "ACTIONS_ID_TOKEN_REQUEST_"] {
            assert!(!text.contains(literal), "{literal:?} in the generated workflow");
        }
        for fetcher in ["curl", "wget", "Invoke-WebRequest"] {
            assert!(!text.contains(fetcher), "{fetcher:?} in the generated workflow");
        }
    }

    /// A monorepo plugin differs from a single one in exactly the values the
    /// author is meant to see, and in nothing else.
    #[test]
    fn the_four_values_land_where_they_belong() {
        let single = default_render();
        let mono = render_author_owned("plugins/dice-roller", "libasound2-dev pkg-config", "dice-roller-v", "0.5.2");
        let doc = yaml(&mono);
        assert_eq!(doc["env"]["PLUGIN_DIR"].as_str(), Some("plugins/dice-roller"));
        assert_eq!(doc["env"]["TAG_PREFIX"].as_str(), Some("dice-roller-v"));
        assert_eq!(doc["env"]["LINUX_PACKAGES"].as_str(), Some("libasound2-dev pkg-config"));
        assert_eq!(doc["on"]["push"]["tags"][0].as_str(), Some("dice-roller-v*"));
        let changed: Vec<_> = single.lines().zip(mono.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(single.lines().count(), mono.lines().count());
        // the example tag in the header, the glob, and the three inputs
        assert_eq!(changed.len(), 5, "{changed:#?}");
    }

    /// The tag glob and the prefix are one value written twice. Whatever the
    /// prefix, what `init-ci` writes starts on exactly the tag the file then
    /// accepts, and what `astra-plugin version` prints is that tag.
    #[test]
    fn the_tag_glob_and_the_prefix_stay_in_step() {
        for prefix in ["v", "dice-roller-v", "a.b_c-v", "x/v"] {
            let wf = parse_release_workflow(&render_author_owned(".", "", prefix, "0.5.2"));
            assert!(wf.author_owned);
            assert_eq!(wf.tag_prefix.as_deref(), Some(prefix));
            assert_eq!(wf.tag_globs, vec![format!("{prefix}*")]);
            assert!(wf.tag_trigger);
            assert!(crate::commands::validate::glob_can_match(&wf.tag_globs[0], prefix));
        }
        // End to end, in a monorepo: the file for plugins/dice-roller releases
        // on `dice-roller-v…`, and `version` agrees without being told.
        let dir = scratch_repo("tagstep", &[("plugins/dice-roller", "dice-roller"), ("plugins/other", "other")]);
        let plugin = dir.join("plugins/dice-roller");
        run(opts(&plugin)).unwrap();
        let file = dir.join(".github/workflows/release-dice-roller.yml");
        let wf = parse_release_workflow(&std::fs::read_to_string(&file).unwrap());
        assert_eq!(wf.tag_globs, vec!["dice-roller-v*".to_string()]);
        assert_eq!(wf.plugin_dir.as_deref(), Some("plugins/dice-roller"));
        assert_eq!(tag_prefix_for(&plugin), "dice-roller-v");
        // …and the second plugin gets its own file and its own namespace.
        run(opts(&dir.join("plugins/other"))).unwrap();
        assert_eq!(tag_prefix_for(&dir.join("plugins/other")), "other-v");
        assert_eq!(tag_prefix_for(&plugin), "dice-roller-v", "the first was not disturbed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A hand-edited prefix is read back from the file, not recomputed.
    #[test]
    fn a_hand_edited_prefix_is_what_version_prints() {
        let dir = scratch_repo("handprefix", &[(".", "solo")]);
        run(opts(&dir)).unwrap();
        let file = dir.join(CALLER_FILE);
        let edited = std::fs::read_to_string(&file)
            .unwrap()
            .replace("TAG_PREFIX: \"v\"", "TAG_PREFIX: \"rel-\"")
            .replace("tags: [\"v*\"]", "tags: [\"rel-*\"]");
        std::fs::write(&file, edited).unwrap();
        assert_eq!(tag_prefix_for(&dir), "rel-");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fresh_run_writes_the_default_and_a_rerun_never_rewrites_it() {
        let dir = scratch_repo("fresh", &[(".", "solo")]);
        run(InitCiOptions { linux_packages: Some("libasound2-dev"), ..opts(&dir) }).unwrap();
        let file = dir.join(CALLER_FILE);
        let first = std::fs::read_to_string(&file).unwrap();
        assert_eq!(first, render_author_owned(".", "libasound2-dev", "v", TOOLING_CLI_VERSION));
        assert!(!first.contains("plugin-release.yml"));

        // Identical: nothing to do. Edited by the author: still theirs.
        run(InitCiOptions { linux_packages: Some("libasound2-dev"), ..opts(&dir) }).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
        let mine = format!("{first}# my own note\n");
        std::fs::write(&file, &mine).unwrap();
        run(opts(&dir)).unwrap();
        run(InitCiOptions { linux_packages: Some("libfoo-dev"), ..opts(&dir) }).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), mine, "an author's edit was overwritten");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--reusable` is today's caller, byte for byte: these two goldens were
    /// written by the binary built from master before the default changed, and
    /// are never regenerated from this code.
    #[test]
    fn reusable_writes_todays_caller_exactly() {
        let dir = scratch_repo("reusable", &[(".", "solo"), ("plugins/dice-roller", "dice-roller")]);
        run(InitCiOptions {
            workflow_ref: Some(SHA),
            linux_packages: Some("libasound2-dev pkg-config"),
            reusable: true,
            ..opts(&dir.join("plugins/dice-roller"))
        })
        .unwrap();
        run(InitCiOptions { workflow_ref: Some(SHA), reusable: true, ..opts(&dir) }).unwrap();
        for (file, golden) in [
            ("release-dice-roller.yml", "init-ci-reusable-monorepo.yml"),
            ("release.yml", "init-ci-reusable-single.yml"),
        ] {
            let got = std::fs::read_to_string(dir.join(".github/workflows").join(file)).unwrap();
            assert_frozen(golden, &got);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A caller that already calls the shared workflow is not turned into
    /// another file by a plain re-run: that re-run is how its pin moves.
    #[test]
    fn a_plain_rerun_keeps_a_reusable_caller_reusable() {
        let dir = scratch_repo("keep", &[(".", "solo")]);
        run(InitCiOptions { workflow_ref: Some(SHA), reusable: true, ..opts(&dir) }).unwrap();
        let file = dir.join(CALLER_FILE);
        let before = std::fs::read_to_string(&file).unwrap();

        // Offline keeps the pin; only the label after it says so (`kept, offline`).
        run(InitCiOptions { offline: true, ..opts(&dir) }).unwrap();
        let kept = std::fs::read_to_string(&file).unwrap();
        assert_eq!(kept, before.replace("# --ref", "# kept, offline"));
        assert_eq!(parse_release_workflow(&kept).kind(), WorkflowKind::Reusable);

        let newer = "0123456789abcdef0123456789abcdef01234567";
        run(InitCiOptions { workflow_ref: Some(newer), ..opts(&dir) }).unwrap();
        let after = std::fs::read_to_string(&file).unwrap();
        assert!(after.contains(&format!("@{newer}")), "{after}");
        assert_eq!(parse_release_workflow(&after).kind(), WorkflowKind::Reusable);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The default never replaces a file it did not write. `--reusable` is
    /// today's behaviour, which did.
    #[test]
    fn a_file_init_ci_did_not_write_is_not_overwritten_by_the_default() {
        let dir = scratch_repo("foreign", &[(".", "solo")]);
        let file = dir.join(CALLER_FILE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "name: mine\non: push\n").unwrap();
        let err = run(opts(&dir)).unwrap_err().to_string();
        assert!(err.contains("was not overwritten"), "{err}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "name: mine\non: push\n");

        run(InitCiOptions { workflow_ref: Some(SHA), reusable: true, ..opts(&dir) }).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("plugin-release.yml"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another plugin's author-owned file at the path this plugin's would take
    /// is not this plugin's to keep, and not ours to clobber.
    #[test]
    fn another_plugins_author_owned_file_is_not_treated_as_this_ones() {
        let dir = scratch_repo("other", &[(".", "solo"), ("plugins/dice-roller", "dice-roller")]);
        run(opts(&dir.join("plugins/dice-roller"))).unwrap();
        // The root plugin wants release.yml. Rename the first plugin's file onto it.
        let wf = dir.join(".github/workflows");
        std::fs::rename(wf.join("release-dice-roller.yml"), wf.join("release.yml")).unwrap();
        let err = run(opts(&dir)).unwrap_err().to_string();
        assert!(err.contains("not a workflow `init-ci` wrote for this plugin"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--ref` and `--offline` only mean anything for the pinned caller, so they
    /// ask for it: a script that says `init-ci --ref <sha>` is not broken by the
    /// new default, and neither flag is ever silently ignored.
    #[test]
    fn ref_and_offline_mean_the_reusable_shape() {
        let dir = scratch_repo("refoff", &[(".", "solo")]);
        let err = run(InitCiOptions { offline: true, ..opts(&dir) }).unwrap_err().to_string();
        assert!(err.contains("--offline needs a pin to keep"), "{err}");
        assert!(!dir.join(CALLER_FILE).exists(), "a refused run left a file");

        run(InitCiOptions { workflow_ref: Some(SHA), ..opts(&dir) }).unwrap();
        let text = std::fs::read_to_string(dir.join(CALLER_FILE)).unwrap();
        assert_eq!(parse_release_workflow(&text).kind(), WorkflowKind::Reusable);
        assert!(text.contains(&format!("@{SHA}")));

        // …and over an author-owned file they are refused, not obeyed.
        let other = scratch_repo("refoff-ao", &[(".", "solo")]);
        run(opts(&other)).unwrap();
        for bad in [
            InitCiOptions { workflow_ref: Some(SHA), ..opts(&other) },
            InitCiOptions { offline: true, ..opts(&other) },
        ] {
            let err = run(bad).unwrap_err().to_string();
            assert!(err.contains("author-owned"), "{err}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn reusable_will_not_replace_an_author_owned_file() {
        let dir = scratch_repo("noswap", &[(".", "solo")]);
        run(opts(&dir)).unwrap();
        let file = dir.join(CALLER_FILE);
        let before = std::fs::read_to_string(&file).unwrap();
        let err = run(InitCiOptions { workflow_ref: Some(SHA), reusable: true, ..opts(&dir) })
            .unwrap_err()
            .to_string();
        assert!(err.contains("author-owned"), "{err}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The four values go inside double-quoted scalars. One that would change
    /// what the scalar means is refused before a byte is written.
    #[test]
    fn values_that_would_break_the_yaml_are_refused() {
        let dir = scratch_repo("unsafe", &[(".", "solo")]);
        for bad in ["a\"b", "a\\b", "a\nb", "${{ secrets.X }}"] {
            let err = run(InitCiOptions { linux_packages: Some(bad), ..opts(&dir) })
                .unwrap_err()
                .to_string();
            assert!(err.contains("cannot go into the generated workflow"), "{bad:?}: {err}");
            assert!(!dir.join(CALLER_FILE).exists(), "{bad:?} left a file");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_two_shapes_and_other_files_are_told_apart() {
        let sha = "0".repeat(40);
        let reusable = render(&pin(&sha), ".", "", "v", None);
        assert_eq!(parse_release_workflow(&reusable).kind(), WorkflowKind::Reusable);
        assert_eq!(parse_release_workflow(&default_render()).kind(), WorkflowKind::AuthorOwned);
        assert_eq!(parse_release_workflow("name: CI\non: push\n").kind(), WorkflowKind::Foreign);
        // The marker is the FIRST line: one pasted lower down is a comment.
        let moved = format!("name: x\n{}", default_render());
        assert_eq!(parse_release_workflow(&moved).kind(), WorkflowKind::Foreign);
        // An `env:` block in a file that is not ours is not read as ours.
        let other = "name: x\nenv:\n  PLUGIN_DIR: nope\n";
        assert_eq!(parse_release_workflow(other).plugin_dir, None);
    }

    #[cfg(unix)]
    #[test]
    fn a_monorepo_prefix_does_not_depend_on_how_the_path_was_spelled() {
        let root = std::env::temp_dir().join(format!("astra-prefix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plugin = root.join("repo/plugins/dice");
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::create_dir_all(root.join("repo/.git")).unwrap();
        std::fs::write(plugin.join("plugin.toml"), "[plugin]\nid = \"dice\"\n").unwrap();
        std::os::unix::fs::symlink(&plugin, root.join("link")).unwrap();
        assert_eq!(tag_prefix_for(&plugin), "dice-v");
        assert_eq!(tag_prefix_for(&root.join("link")), "dice-v");
        let _ = std::fs::remove_dir_all(&root);
    }
}

