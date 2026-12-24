//! `astra-plugin build` — package a plugin into a distributable
//! `.astraplugin` bundle.
//!
//! The format itself lives in [`crate::bundle`]; this module is the part that
//! decides *what goes in*: it runs the language's build step, resolves the
//! artifacts, rewrites the manifest so `entry.command` points where the files
//! actually landed, and stamps `[platform]`/`[bundle]` from `--target`.
//!
//! Every build ends by re-opening the finished file and running the full
//! verification pass over it. That is not belt-and-braces: the manifest's
//! digests are computed in a first pass over the source files and the bytes are
//! written in a second, so a file mutated between the two would otherwise ship
//! a bundle whose manifest disagrees with its contents — and the first person
//! to notice would be a user whose install failed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use walkdir::WalkDir;

use crate::bundle::{
    Bundle, BundleBuilder, ManifestEntry, ManifestMeta, ManifestPermission,
    PLUGIN_PROTOCOL_VERSION, PLUGIN_TOML_ENTRY, SCHEMA, Target,
};
use crate::hprintln;

/// Where `build` sends an author who wants to know what *does* establish trust.
///
/// A URL rather than a paragraph because the answer is longer than one line and
/// changes as the registry does, and this string is printed on every single
/// build — the one place an author reliably reads.
const TRUST_DOC_URL: &str = "https://github.com/mihailinl/AstraPlugins/blob/master/docs/en/publishing.md#what-establishes-trust";

/// Where a packed binary lands inside the archive, and what `entry.command` is
/// rewritten to point at.
const ARCHIVE_BIN_DIR: &str = "bin";

/// The icon filenames packed into the bundle, in `spec/icon-formats.yaml`'s
/// order.
///
/// Kept in step with the registry's own list by
/// `the_packed_icon_formats_are_the_ones_the_spec_declares` below. Drift here
/// is silent at both ends — see that file's header for what it costs.
const ICON_FILENAMES: &[&str] = &[
    "icon.png",
    "icon.webp",
    "icon.svg",
    "icon.jpg",
    "icon.jpeg",
    "icon.ico",
];

/// Directory names that are never part of a plugin, wherever they appear.
const EXCLUDED_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    "__pycache__",
    ".venv",
    "venv",
    ".mypy_cache",
    ".pytest_cache",
];

pub struct BuildOptions<'a> {
    pub path: &'a str,
    pub output: Option<&'a str>,
    /// `None` → derive from the language: native code follows the host,
    /// interpreted code is `noarch`.
    pub target: Option<Target>,
    /// Assert determinism: refuse anything that would make the output depend
    /// on this machine rather than on the inputs.
    pub reproducible: bool,
    /// **Accepted and ignored since 3.10.** `build` never signs, so `--no-sign`
    /// asks for what already happens.
    ///
    /// The flag stays because `plugin-release.yml` passes it and every author
    /// workflow pins that file by commit SHA — removing the flag would make
    /// `astra-plugin build … --no-sign` fail with "unexpected argument" on
    /// every already-published release workflow, which is a release outage for
    /// people who changed nothing. It is hidden from `--help` and documented as
    /// a no-op; it goes at [`crate::bundle::LEGACY_PAIR_SUNSET`], with the rest.
    pub no_sign: bool,
}

/// `--all-targets`: every bundle this plugin needs to be installable everywhere
/// Astra runs.
///
/// For TypeScript and Python that is exactly one file — `noarch`, which the
/// index writes under every platform key — and saying so is more useful than
/// producing three identical archives with different names.
///
/// For Rust it is one per platform, and each needs a binary cross-compiled for
/// it. This does not run the cross-build: the toolchain, the linker and the
/// system libraries for another OS are not something a packaging tool can
/// conjure, and pretending otherwise is how a host binary ends up inside a
/// foreign bundle. It builds what is there and names what is missing.
pub fn run_all_targets(opts: BuildOptions<'_>) -> Result<()> {
    let dir = Path::new(opts.path)
        .canonicalize()
        .context("Invalid path")?;
    // Once, before the loop: per target it would land in `skipped` and come
    // out as "2 of 2 targets could not be built", exit 2.
    refuse_reserved_keys(&dir)?;
    let language = detect_language(&dir);

    let script = is_script(&language);
    let targets = if script { script_targets(&dir) } else { Target::NATIVE.to_vec() };
    if targets == [Target::Noarch] {
        hprintln!(
            "  --all-targets: {language} plugins are noarch — one bundle serves every platform."
        );
        return run(BuildOptions {
            target: Some(Target::Noarch),
            ..opts
        });
    }

    if opts.output.is_some() {
        anyhow::bail!(
            "--all-targets and --output are mutually exclusive: each target gets its own file, \
             named <id>-<version>-<target>.astraplugin, which is the name the registry requires."
        );
    }

    let mut built = Vec::new();
    let mut skipped = Vec::new();
    for target in targets {
        hprintln!();
        match run(BuildOptions {
            path: opts.path,
            output: None,
            target: Some(target),
            reproducible: opts.reproducible,
            no_sign: false,
        }) {
            Ok(()) => built.push(target.key()),
            Err(e) => skipped.push((target.key(), format!("{e:#}"))),
        }
    }

    hprintln!();
    hprintln!(
        "  Built: {}",
        if built.is_empty() {
            "nothing".into()
        } else {
            built.join(", ")
        }
    );
    if !skipped.is_empty() {
        for (key, why) in &skipped {
            hprintln!("  Skipped {key}: {why}");
        }
        anyhow::bail!(
            "{} of {} targets could not be built. A release that ships only some platforms is a \
             release most users cannot install.",
            skipped.len(),
            skipped.len() + built.len()
        );
    }
    Ok(())
}

/// The reserved top-level keys (`validate::reserved_key_refusal`), as `build`
/// refuses: before anything is built or written, exit 1. A manifest that cannot
/// be read is left to the caller, which says so in its own words.
fn refuse_reserved_keys(dir: &Path) -> Result<()> {
    let Ok(text) = fs::read_to_string(dir.join("plugin.toml")) else {
        return Ok(());
    };
    match crate::commands::validate::reserved_key_refusal(&text) {
        Some(why) => Err(crate::output::Rejected::err(format!(
            "refusing to pack: {why} Nothing was written."
        ))),
        None => Ok(()),
    }
}

pub fn run(opts: BuildOptions<'_>) -> Result<()> {
    let dir = Path::new(opts.path)
        .canonicalize()
        .context("Invalid path")?;
    let manifest_path = dir.join("plugin.toml");

    if !manifest_path.exists() {
        anyhow::bail!("No plugin.toml found at {}", manifest_path.display());
    }

    // Before `plugin.id` is looked for: an item that is not a plugin has none,
    // and "plugin.id not found" would tell its author nothing.
    refuse_reserved_keys(&dir)?;

    let manifest_str = fs::read_to_string(&manifest_path)?;
    let manifest: toml::Value = toml::from_str(&manifest_str)?;

    let plugin_id = manifest
        .get("plugin")
        .and_then(|p| p.get("id"))
        .and_then(|v| v.as_str())
        .context("plugin.id not found")?;

    let version = manifest
        .get("plugin")
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("0.0.0");

    if opts.no_sign {
        // Consumed rather than ignored in silence: the flag is passed by every
        // release workflow generated before 3.10, and the people who maintain
        // those workflows only ever see this build's output.
        hprintln!(
            "  Note: --no-sign is accepted and ignored — `build` never signs. Drop it; it is \
             removed in {}.",
            crate::bundle::LEGACY_PAIR_SUNSET
        );
    }

    // Everything `astra-plugin check` calls an error, before a single byte is
    // written. Errors only — `build` is never stricter than a non-strict
    // `check` — and it runs here, before the language build step, so an author
    // who typed a Russian description does not wait through a `cargo build
    // --release` to hear about it.
    let refusals = crate::commands::validate::errors_only(&dir)?;
    if !refusals.is_empty() {
        // `Rejected`, not a bare `bail!`: exit 1 is "the plugin is wrong" and
        // exit 2 is "this tool could not answer". Every release workflow
        // branches on that, and a refusal reported as 2 reads as the CLI having
        // fallen over.
        return Err(crate::output::Rejected::err(format!(
            "refusing to pack: {} error(s). Nothing was written.\n\n  {}\n\n\
             `astra-plugin check .` reports these with the warnings and notes too; \
             `astra-plugin check --fix .` and `astra-plugin locale sync` fix the mechanical ones.",
            refusals.len(),
            refusals.join("\n\n  ")
        )));
    }

    let language = detect_language(&dir);
    let target = resolve_target(opts.target, &language, &dir)?;
    if target == Target::Noarch && is_script(&language) && script_targets(&dir) != [Target::Noarch] {
        hprintln!(
            "  Warning: [platform] os names only some systems, but a noarch bundle is offered on \
             every one. `astra-plugin build --all-targets` packs one bundle for each system named."
        );
    }

    hprintln!(
        "Building plugin '{plugin_id}' v{version} ({language}) for {}...",
        target.key()
    );
    if !target.matches_host_os() && language == "rust" {
        hprintln!(
            "  Warning: packing a {} bundle on {}. The binary this picks up must already be \
             cross-compiled for that platform.",
            target.key(),
            std::env::consts::OS
        );
    }

    // The filename is `<id>-<version>-<target>.astraplugin` and the target
    // segment is the registry's platform key, so the artifact a release
    // uploads and the key an index writes are the same string by construction.
    let output_name = opts
        .output
        .map(String::from)
        .unwrap_or_else(|| format!("{plugin_id}-{version}-{}.astraplugin", target.key()));
    let output_path = PathBuf::from(&output_name);

    build_for_language(&dir, &language)?;
    build_frontend(&dir)?;
    validate_ui_bundle(&dir)?;

    let entry_command = manifest
        .get("entry")
        .and_then(|e| e.get("command"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    // Everything that can fail is resolved BEFORE the output file is created:
    // a missing binary or an unparseable manifest must not leave a truncated
    // .astraplugin on disk for the author to mistake for a build.
    let rust_binary = if language == "rust" {
        Some(resolve_rust_binary_for(&dir, entry_command, target)?)
    } else {
        None
    };

    // For Rust the binary moves into `bin/` inside the archive, so the manifest
    // the daemon reads must point there instead of at the author's target dir.
    let packed_entry_command = match &rust_binary {
        Some(bin) => {
            let bin_name = bin
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .context("Resolved Rust binary has no file name")?;
            format!("./{ARCHIVE_BIN_DIR}/{bin_name}")
        }
        None => entry_command.to_string(),
    };

    let executables = declared_executables(&manifest)?;
    let packed_manifest = stamp_manifest(&manifest_str, &packed_entry_command, target)?;

    let mut builder = BundleBuilder::new(opts.reproducible, executables);
    builder.add_inline(PLUGIN_TOML_ENTRY, packed_manifest.into_bytes())?;

    if let Some(bin) = &rust_binary {
        let name = bin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .context("Resolved Rust binary has no file name")?;
        // Marked executable at the source, not by a `bin/` prefix rule: the
        // packer is the thing that knows this file is the program.
        builder.add_executable_path(&format!("{ARCHIVE_BIN_DIR}/{name}"), bin)?;
    }

    // ui/ and locales/ ship for every language.
    //
    // RECURSIVELY, and the daemon reads only the top level of `locales/` — so a
    // `locales/en/common.json` is packed, digested, signed, shipped, installed
    // and opened by nothing. That asymmetry is not fixed here: making the reader
    // recurse would change what "a locale exists" means for every plugin already
    // installed. It is refused instead, at pack time, by E5 in
    // `commands::locale`, which the gate above has already run.
    for sub in ["ui", "locales"] {
        let path = dir.join(sub);
        if path.exists() {
            let hidden = hidden_files(&dir, sub, &[]);
            for (left_out, why) in &hidden {
                say_left_out(left_out, why);
            }
            add_directory(&path, &mut builder, &dir, &hidden)?;
        }
    }

    // What starts the plugin is packed whatever it is called: `./bin/token-counter` is no secret.
    let mut starts = start_files_in(&manifest, &dir);
    starts.push(entry_command.replace('\\', "/").trim_start_matches("./").to_string());
    let roots = packed_roots(&dir);
    if roots.iter().any(|r| is_python(r)) {
        for module in ignored_by_git(&dir).unwrap_or_default() {
            if is_python(&module) && !module.contains('/') && !roots.contains(&module) {
                say_left_out(&module, "ignored by git");
            }
        }
    }
    for root in roots {
        let path = if root == "." {
            dir.clone()
        } else {
            dir.join(&root)
        };
        if path.is_file() {
            hprintln!("  Packing {root}");
            builder.add_path(&root, &path)?;
        } else if path.exists() {
            let private = match root.as_str() {
                // A bundler wrote it, and it is ignored by git as a rule.
                "dist" => hidden_files(&dir, &root, &starts),
                "src" | "." => private_files(&dir, &root, false, &starts),
                _ => {
                    hprintln!("  Packing {root}/");
                    private_files(&dir, &root, true, &starts)
                }
            };
            for (left_out, why) in &private {
                say_left_out(left_out, why);
            }
            add_directory(&path, &mut builder, &dir, &private)?;
        }
    }
    if matches!(language.as_str(), "python" | "py") {
        add_python_lockfiles(&dir, &mut builder)?;
    }
    refuse_absent_entry(&manifest, &dir, &builder)?;

    // The plugin's face: whatever picture the author put next to plugin.toml,
    // plus the prose, the licence, and the staleness lock. The registry reads
    // all of them straight out of the bundle when it derives a listing, so they
    // travel covered by the build attestation rather than being retyped into a
    // form.
    //
    // **This list is an ALLOWLIST, and that is the whole bug `locales.lock.json`
    // was added to fix.** Root files are not swept in by a directory walk for
    // any of the three real languages — `rust` packs a binary, `typescript`
    // packs `dist/`, `python` packs `src/` — so a root file that is not named
    // here is packed only by the `_ =>` unknown-language arm below, which no
    // scaffolded plugin ever reaches. `locales.lock.json` sat at the root
    // precisely BECAUSE it must not be inside `locales/` (every top-level
    // `*.json` in there is loaded as a locale keyed on its stem, so it would
    // become a phantom locale named `locales.lock`), and that placement walked
    // it straight into this list's blind spot: the lock the registry reads to
    // demote a stale translation would simply not have been in the bundle, for
    // every plugin, silently. `scaffold-roundtrip` asserts it in the archive on
    // both operating systems and all three languages.
    //
    // The icon list mirrors `astra-registry/bot/lib/assets.mjs` ICON_FORMATS.
    // Nothing in THIS repository compares the two — the check is on the registry
    // side, in `tools/validate.mjs`, and it runs only when an AstraPlugins
    // checkout is reachable from there. (An older comment here credited "the
    // parity job", which reads nothing of the sort.) A format packed here that
    // the registry does not accept is an icon that silently never appears, and
    // one accepted there but not packed here is an icon an author added and this
    // tool threw away.
    for name in
        ICON_FILENAMES
            .iter()
            .chain(&["README.md", "LICENSE", crate::commands::locale::LOCK_FILE])
    {
        let p = dir.join(name);
        if p.exists() && !builder.contains(name) {
            builder.add_path(name, &p)?;
        }
    }
    // After the prose and the picture: code may name those, and they are packed.
    if matches!(language.as_str(), "python" | "py") {
        for file in named_and_not_packed(&dir, &builder) {
            hprintln!(
                "  Warning: the code names {file}, and it is not packed: from beside plugin.toml only \
                 code is. Put it into a folder, for example data/{file}."
            );
        }
        }
    // The registry's cap on the icon it inlines (`max_icon_bytes`). A word, not
    // a refusal: over it the registry drops the icon and lists the release
    // anyway, and a plugin that is not going to that registry owes it nothing.
    if let Some(warning) = icon_size_warning(&dir) {
        hprintln!("{warning}");
    }

    let meta = ManifestMeta {
        plugin_id: plugin_id.to_string(),
        version: version.to_string(),
        target,
        protocol: declared_protocol(&manifest),
        min_astra_version: manifest
            .get("plugin")
            .and_then(|p| p.get("min_astra_version"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        capabilities: declared_capabilities(&manifest),
        permissions: declared_permissions(&manifest)?,
        entry: ManifestEntry {
            command: packed_entry_command.clone(),
            args: manifest
                .get("entry")
                .and_then(|e| e.get("args"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
        },
    };

    let file_count = builder.len();
    let packed = builder.write(&output_path, &meta)?;
    for entry in &packed.files {
        hprintln!("  Added: {} ({})", entry.path, entry.mode);
    }

    // Round-trip. Everything this build asserted is now checked against the
    // bytes on disk, by the same code `astra-plugin verify` runs.
    let verified = Bundle::open(&output_path)
        .context("The bundle this build just produced does not verify")?;

    let size = verified.artifact_size;
    hprintln!(
        "  Built: {} ({:.1} KB, {} files)",
        output_path.display(),
        size as f64 / 1024.0,
        file_count
    );
    hprintln!("  target:          {}", target.key());
    hprintln!("  artifact sha256: {}", verified.artifact_sha256);
    hprintln!("  manifest digest: {}", verified.manifest_digest);
    if opts.reproducible {
        hprintln!(
            "  reproducible:    entries sorted, mtime 1980-01-01, deflate level {}",
            crate::bundle::REPRODUCIBLE_COMPRESSION_LEVEL
        );
    }
    check_artifact_size(&output_path, &verified)?;
    print_trust_note();

    Ok(())
}

// ── the registry's cap on the finished file ──────────────────────────────────

/// The fraction of `max_artifact_bytes` at which `build` starts saying
/// something, expressed as its reciprocal: `size * 2 >= cap`.
///
/// **Half, and the reason is not a feeling about headroom.** A bundle at half
/// the cap cannot take one more payload the size of the one it is already
/// carrying. Below half it can; above the cap it is refused. That is the only
/// threshold in the range with a sentence attached, and a threshold without one
/// is a number somebody will move because it fired on them once.
///
/// It is also, honestly, a line nothing in this repository comes near: the
/// largest example bundle is `examples/doom` at 15,638,822 bytes, 5.8% of the
/// cap. That is an argument for the warning being quiet, not for it being
/// absent — the plugins that reach 128 MiB are the ones vendoring a model or a
/// runtime, and they get there in the single commit that adds the file, not by
/// drifting.
const ARTIFACT_WARN_RECIPROCAL: u64 = 2;

/// What `build` has to say about a finished artifact's size.
#[derive(Debug, PartialEq, Eq)]
enum ArtifactVerdict {
    /// Under the warning line. `build` says nothing. This is the normal case:
    /// every bundle this repository produces is a low single-digit percent of
    /// the cap, and the largest, `examples/doom`, is 5.8%.
    Quiet,
    /// At or over half the cap, at or under the cap. Legal, and worth a word.
    Near,
    /// Over the cap. The registry will not list it.
    Over,
}

/// The threshold arithmetic, split out so it can be tested without a 300 MiB
/// fixture.
///
/// The end-to-end proof of this rule needs an archive bigger than the cap, and
/// building one costs 600 MB of scratch and a full deflate pass over
/// incompressible bytes — so
/// it was done by hand, once, and written down in `spec/listing-limits.yaml`
/// rather than run on every CI job. What CI can hold is the boundary, which is
/// the half of this that a later edit is likely to get wrong: `>` and `>=` are
/// one keystroke apart and both look right.
fn artifact_verdict(size: u64, cap: u64) -> ArtifactVerdict {
    if size > cap {
        ArtifactVerdict::Over
    } else if size.saturating_mul(ARTIFACT_WARN_RECIPROCAL) >= cap {
        ArtifactVerdict::Near
    } else {
        ArtifactVerdict::Quiet
    }
}

/// **`max_artifact_bytes`, refused here instead of after the tag.**
///
/// The registry will not list a `.astraplugin` over 256 MiB. Until 2026-08-23
/// nothing in this repository named that number, so an oversized bundle built
/// cleanly, released cleanly, and died at `bot/ingest.mjs`'s download step — in
/// a repository the author had never opened, against a tag that had already
/// been pushed and cannot be moved. Gap 13 in the ops register.
///
/// **Why this is not simply covered by `max_extract_bytes`.** `bundle.rs`
/// already refuses an archive that unpacks past 500 MiB, and it is tempting to
/// read that as the real ceiling. It is not the same ceiling and it is not even
/// in the same unit: that one is UNCOMPRESSED and the daemon's, this one is
/// COMPRESSED and the registry's. The window where this fires and that one does
/// not is an unpacked total between 256 MiB and 500 MiB at a compression ratio
/// under about 1.95:1 — which is what a bundle carrying already-compressed
/// bytes has. Measured on this builder rather than assumed: a scaffold plus one
/// 314,572,800-byte incompressible file in `ui/` packed to 314,628,268 bytes —
/// bigger than its own contents, deflate on random bytes expanding slightly and
/// the zip framing costing the rest. The unpacked total, 314,579,059, cleared
/// `max_extract_bytes` by 200 MiB. The archive was 44.1 MiB over this cap.
///
/// **Why the file is left on disk.** `build`'s other refusal says "Nothing was
/// written" and means it — it runs before the language build step. This one
/// cannot: the compressed size is not knowable until the bytes exist. So the
/// bundle is on disk, the message says where, and the author can open it to
/// find out what is big. Deleting it would take away the only evidence.
///
/// **Why the warning is not a `check` finding.** `astra-plugin check` never
/// sees an artifact — at check time there is no file to measure — and
/// `plugin-release.yml` runs `check --strict`, where a warning is fatal. A
/// 200 MiB bundle is legal, so a strict-fatal warning at half the cap would
/// refuse a plugin the registry accepts, which is the direction a gate must
/// never be wrong in.
fn check_artifact_size(output_path: &Path, verified: &Bundle) -> Result<()> {
    // Through `cap()` rather than a constant here: that reader is the one the
    // vendored-copy test pins to `spec/listing-limits.yaml`, and a second
    // private copy of the number is the whole failure this row exists to end.
    let cap = crate::commands::locale::cap("max_artifact_bytes") as u64;
    let size = verified.artifact_size;
    let verdict = artifact_verdict(size, cap);
    if verdict == ArtifactVerdict::Quiet {
        return Ok(());
    }

    let unpacked: u64 = verified
        .manifest
        .files
        .iter()
        .fold(0u64, |acc, f| acc.saturating_add(f.size));

    if verdict == ArtifactVerdict::Over {
        return Err(crate::output::Rejected::err(format!(
            "refusing this bundle: {size} bytes, over max_artifact_bytes ({cap}).\n\n\
             \x20 {} is on disk — the bytes exist, which is the only way their compressed\n\
             \x20 size could be known — and it is what a release workflow would upload.\n\
             \x20 It is {} over the {} the registry will list\n\
             \x20 (spec/listing-limits.yaml max_artifact_bytes, mirrored from\n\
             \x20 astra-registry/policy/limits.json).\n\n\
             {}\n\n\
             \x20 Unpacked, the listed files total {unpacked} bytes, UNDER the daemon's\n\
             \x20 {} extraction cap (spec/limits.yaml max_extract_bytes). The two caps are\n\
             \x20 different numbers in different units and this is the one you are over: that\n\
             \x20 one measures what is unpacked, this one measures what is downloaded.\n\n\
             \x20 What to do: ship the large payload outside the bundle and fetch it on first\n\
             \x20 run, or split the plugin. What NOT to do: raise the number in\n\
             \x20 spec/listing-limits.yaml. It is a copy of the registry's, the registry goes\n\
             \x20 on refusing the download either way, and all a higher copy buys is the\n\
             \x20 refusal moving back to after your tag — which is where it was before this\n\
             \x20 rule existed.",
            output_path.display(),
            human_bytes(size - cap),
            human_bytes(cap),
            largest_entries(verified),
            human_bytes(crate::bundle::MAX_EXTRACT_BYTES),
        )));
    }

    hprintln!(
        "  Warning: {} of the registry's {} cap on a published bundle\n\
         \x20          (spec/listing-limits.yaml max_artifact_bytes). Over that cap the\n\
         \x20          registry refuses the artifact at its download step, which happens\n\
         \x20          AFTER your tag exists; a tag cannot be moved. At half the cap this\n\
         \x20          bundle can no longer take another payload the size of the one it has.\n\
         {}",
        human_bytes(size),
        human_bytes(cap),
        largest_entries(verified),
    );
    Ok(())
}

// ── the registry's cap on the icon ───────────────────────────────────────────

/// What `build` has to say about the icon's size, or `None`.
///
/// **The icon measured is the one the registry picks**: the first of
/// `ICON_FILENAMES` present next to `plugin.toml`, which is
/// `astra-registry/bot/lib/assets.mjs`'s `pickIcon` over the same list in the
/// same order. Every icon file present is packed, but only that one reaches the
/// store card, so a small `icon.png` beside a large `icon.svg` is fine.
///
/// **Why a warning and never a refusal.** Over `max_icon_bytes` the registry
/// does not refuse the release: it drops the icon (`W_ICON_DROPPED`) and lists
/// the plugin with a letter where the picture would be. A `build` that refused
/// would be stricter than the registry it mirrors, and would stop a plugin that
/// is not going to that registry at all over a number that is only its.
///
/// **Why the cap is so much smaller than the file a designer exports.** The
/// registry inlines the icon into one signed catalogue that every install
/// downloads whole, so each byte of it is paid by every user of every plugin.
/// On 2026-09-27 inlined icons were 470,508 of that catalogue's 649,005 bytes,
/// against a 1 MiB ceiling. `spec/listing-limits.yaml`'s row has the rest.
fn icon_size_warning(dir: &Path) -> Option<String> {
    let cap = crate::commands::locale::cap("max_icon_bytes") as u64;
    let (name, size) = ICON_FILENAMES
        .iter()
        .find_map(|name| fs::metadata(dir.join(name)).ok().map(|m| (*name, m.len())))?;
    if size <= cap {
        return None;
    }
    Some(format!(
        "  Warning: {name} is {size} bytes ({}). The registry inlines at most {cap} bytes of icon\n\
         \x20          (spec/listing-limits.yaml max_icon_bytes, mirrored from\n\
         \x20          astra-registry/policy/limits.json) and drops a larger one: the release is\n\
         \x20          listed, with a letter on its card instead of this picture. The store draws\n\
         \x20          the icon at about 64 pixels, so export it at 128x128 — as WebP at quality\n\
         \x20          80, every raster icon in the catalogue came to 1-7 KB — or ship a flat\n\
         \x20          design as an SVG.",
        human_bytes(size),
    ))
}

/// The five biggest listed files, uncompressed, largest first.
///
/// Uncompressed because that is the number the manifest carries and the only
/// per-entry size a bundle records; the compressed total is the cap, but "which
/// file is enormous" is answered the same way by either.
fn largest_entries(verified: &Bundle) -> String {
    let mut files: Vec<&crate::bundle::FileEntry> = verified.manifest.files.iter().collect();
    files.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    let mut out = String::from("  Largest entries, uncompressed:");
    for f in files.iter().take(5) {
        out.push_str(&format!("\n    {:>10}  {}", human_bytes(f.size), f.path));
    }
    out
}

/// Bytes as the unit an author reads them in, with the exact figure kept
/// alongside wherever this is used — a rounded number alone cannot be compared
/// with a cap.
fn human_bytes(n: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    if n as f64 >= MIB {
        format!("{:.1} MiB", n as f64 / MIB)
    } else if n as f64 >= KIB {
        format!("{:.1} KiB", n as f64 / KIB)
    } else {
        format!("{n} B")
    }
}

/// What `build` says about trust, on every build, signed or not.
///
/// It used to say "Signed with Ed25519 key" whenever a key happened to sit in
/// `~/.astra/plugin-keys/`, and that sentence claimed an outcome the key cannot
/// deliver: the daemon pins *Astra's* publisher key, never the author's, so an
/// author's signature was checked against nothing and proved nothing to anyone.
/// An author who believes a local signature protects their users is worse off
/// than one who knows it does not — the first ships with a false sense of a
/// control they do not have.
///
/// So the copy states the true state of the artifact and where trust actually
/// comes from. It is printed unconditionally: a build with a key on the machine
/// produces the same bundle and the same message as a build without one, which
/// is also what makes `--reproducible` mean the same thing on both.
fn print_trust_note() {
    hprintln!("{}", trust_note());
}

/// The note as one string, so a test can read the sentence the author reads.
fn trust_note() -> String {
    format!(
        "  Unsigned. Local keys are not a trust signal in Astra — trust comes from the registry.\n\
         \x20 See {TRUST_DOC_URL}"
    )
}

/// `--target`, or the language's natural target.
///
/// Native code follows the host because that is the only platform whose binary
/// this build can have produced. Interpreted plugins are `noarch`: the index
/// writes one URL under every platform key, so a TypeScript plugin is built
/// once and installs everywhere.
fn resolve_target(explicit: Option<Target>, language: &str, dir: &Path) -> Result<Target> {
    if let Some(target) = explicit {
        return Ok(target);
    }
    if !is_script(language) {
        return Target::host();
    }
    Ok(match script_targets(dir)[..] {
        [only] => only,
        _ => Target::Noarch,
    })
}

fn is_script(language: &str) -> bool {
    matches!(language, "typescript" | "ts" | "python" | "py")
}

/// The bundles a script plugin needs: one `noarch`, or one for each system when `[platform] os`
/// leaves a system out. `noarch` is offered everywhere and its stamp empties `[platform]`, so until
/// 0.6.1 a plugin that calls PowerShell and says `os = ["windows"]` was offered on Linux and macOS.
fn script_targets(dir: &Path) -> Vec<Target> {
    let os: Vec<String> = fs::read_to_string(dir.join("plugin.toml"))
        .ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        .and_then(|m| m.get("platform")?.get("os")?.clone().try_into().ok())
        .unwrap_or_default();
    let named: Vec<Target> = Target::NATIVE
        .iter()
        .copied()
        .filter(|t| t.toml_platform().0.iter().any(|o| os.iter().any(|n| n.as_str() == &**o)))
        .collect();
    if named.is_empty() || named.len() == Target::NATIVE.len() {
        return vec![Target::Noarch];
    }
    named
}

/// `[bundle] executables = [...]` — archive paths that must carry the exec bit.
///
/// This is how a `linux-x64` bundle gets a runnable binary when it is packed on
/// Windows, where nothing on disk has an exec bit to derive from. It is a list
/// of paths rather than a `bin/` rule because a plugin shipping
/// `runtime/python` needs exactly the same thing and lives in a different
/// directory.
fn declared_executables(manifest: &toml::Value) -> Result<BTreeSet<String>> {
    let Some(value) = manifest.get("bundle").and_then(|b| b.get("executables")) else {
        return Ok(BTreeSet::new());
    };
    let array = value
        .as_array()
        .context("[bundle] executables must be an array of archive paths")?;
    let mut out = BTreeSet::new();
    for item in array {
        let path = item
            .as_str()
            .context("[bundle] executables entries must be strings")?;
        crate::bundle::check_archive_path(path)
            .with_context(|| format!("[bundle] executables: '{path}'"))?;
        out.insert(path.to_string());
    }
    Ok(out)
}

/// The protocol the bundle declares the host must speak.
fn declared_protocol(manifest: &toml::Value) -> u32 {
    manifest
        .get("bundle")
        .and_then(|b| b.get("protocol"))
        .and_then(|v| v.as_integer())
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(PLUGIN_PROTOCOL_VERSION)
}

fn declared_capabilities(manifest: &toml::Value) -> Vec<String> {
    let Some(table) = manifest.get("capabilities").and_then(|c| c.as_table()) else {
        return Vec::new();
    };
    let mut caps: Vec<String> = table
        .iter()
        .filter(|(_, v)| v.as_bool() == Some(true))
        .map(|(k, _)| k.clone())
        .collect();
    caps.sort();
    caps
}

/// The whole `[permissions]` section, read with the daemon's own deserialiser.
///
/// **Deliberately not hand-parsed.** This used to pick `reason` out of each
/// entry by hand and build a one-field struct, which silently discarded
/// `subscribe_events.types` and `set_variable.scopes` — see
/// [`ManifestPermission`] for what that cost. Deserialising into
/// [`astra_plugin_manifest::Permissions`] means the packer cannot know a smaller
/// set of fields than the daemon does: a field added to `PermissionRequest`
/// starts being packed here with no edit, which is the only version of this that
/// stays true.
///
/// An absent section is the empty map, and §5.6's default-deny reads it as
/// "nothing". `permissions_hash` over `{}` is a number the registry can
/// countersign, so a plugin asking for nothing is not a special case anywhere.
///
/// Unknown permission ids are **kept, not dropped**: `permissions_hash` has to
/// cover the bytes three repositories hash, and an id this build of the CLI does
/// not recognise may well be one the user's daemon does. The daemon treats them
/// as inert, and §4.3's consent sheet renders them as "not recognised by this
/// version" rather than hiding them.
fn declared_permissions(manifest: &toml::Value) -> Result<BTreeMap<String, ManifestPermission>> {
    let Some(section) = manifest.get("permissions") else {
        return Ok(BTreeMap::new());
    };
    let permissions: astra_plugin_manifest::Permissions = section.clone().try_into().context(
        "Failed to read [permissions] in plugin.toml. Each entry is a table: \
         `fire_trigger = { reason = \"…\" }`, with optional `types` and `scopes` \
         string lists",
    )?;
    Ok(permissions.0)
}

/// Rewrite the manifest that goes *into the bundle*: `entry.command` points at
/// the packed path, and `[platform]`/`[bundle]` record what this artifact
/// actually is.
///
/// A textual `replace` used to do the command half; it silently no-oped on any
/// manifest whose spacing or quoting differed from the template's, shipping an
/// archive whose command pointed at the author's `target/` directory. This is a
/// real TOML edit, so the author's comments, ordering and formatting survive.
fn stamp_manifest(manifest_str: &str, command: &str, target: Target) -> Result<String> {
    let mut doc: toml_edit::DocumentMut = manifest_str
        .parse()
        .context("Failed to parse plugin.toml for rewriting")?;

    if !command.is_empty() {
        doc["entry"]["command"] = toml_edit::value(command);
    }

    // `[platform]` is stamped, not merged: this artifact runs on exactly one
    // platform and the author's guess about that is not the authority — the
    // target the bundle was built for is. `noarch` stamps two empty lists,
    // which is how the daemon spells "no requirement".
    let (os, arch) = target.toml_platform();
    let mut platform = toml_edit::Table::new();
    platform.set_implicit(false);
    platform["os"] = toml_edit::value(os.into_iter().collect::<toml_edit::Array>());
    platform["arch"] = toml_edit::value(arch.into_iter().collect::<toml_edit::Array>());
    doc.insert("platform", toml_edit::Item::Table(platform));

    // `[bundle]` keeps whatever the author put there (`executables`), so it is
    // edited in place when it exists.
    let bundle = ensure_table(&mut doc, "bundle");
    bundle["schema"] = toml_edit::value(SCHEMA);
    bundle["target"] = toml_edit::value(target.key());

    Ok(doc.to_string())
}

/// Get `[key]` as a real, printed table — creating it if absent, and promoting
/// an inline `key = { … }` if the author wrote one.
///
/// Assigning through `doc["key"]["sub"]` on a missing key produces a root-level
/// inline table instead, which is valid TOML that lands above `[plugin]` and
/// reads like a mistake to anyone who opens the packed manifest.
fn ensure_table<'a>(doc: &'a mut toml_edit::DocumentMut, key: &str) -> &'a mut toml_edit::Table {
    let existing = doc.get(key).cloned();
    let mut table = match existing {
        Some(toml_edit::Item::Table(t)) => t,
        Some(toml_edit::Item::Value(toml_edit::Value::InlineTable(inline))) => inline.into_table(),
        _ => toml_edit::Table::new(),
    };
    table.set_implicit(false);
    doc.insert(key, toml_edit::Item::Table(table));
    doc[key].as_table_mut().expect("just inserted as a table")
}

/// Run the language's build step for a plugin directory.
///
/// Shared with `astra-plugin dev`, which rebuilds on every file change and must
/// use exactly the same command `build` would.
pub fn build_project(dir: &Path) -> Result<()> {
    let language = detect_language(dir);
    build_for_language(dir, &language)?;
    build_frontend(dir)?;
    validate_ui_bundle(dir)
}

fn validate_ui_bundle(dir: &Path) -> Result<()> {
    if !dir
        .join("frontend/vendor/astra-plugin-ui/contract.json")
        .exists()
    {
        return Ok(());
    }
    let script = concat!(
        include_str!("../../resources/ui/verify-bundle.mjs"),
        "\nverifyUiBundle(process.argv.at(-2),JSON.parse(process.argv.at(-1)));\n"
    );
    let status = std::process::Command::new("bun")
        .args(["-e", script])
        .arg(dir.join("ui"))
        .arg(include_str!("../../vendor/astra-plugin-ui/contract.json"))
        .status()
        .context("Failed to validate compiled UI bundle")?;
    if !status.success() {
        anyhow::bail!("Compiled UI bundle violates host import contract");
    }
    Ok(())
}

fn build_frontend(dir: &Path) -> Result<()> {
    let frontend = dir.join("frontend");
    if !frontend.join("package.json").exists() {
        return Ok(());
    }
    if !crate::toolchain::exists("bun") {
        anyhow::bail!(
            "React frontend requires Bun. Run bun install --frozen-lockfile in frontend/ first."
        );
    }
    let status = std::process::Command::new("bun")
        .args(["run", "build"])
        .current_dir(frontend)
        .status()
        .context("Failed to build frontend")?;
    if !status.success() {
        anyhow::bail!("Frontend build failed");
    }
    Ok(())
}

fn build_for_language(dir: &Path, language: &str) -> Result<()> {
    match language {
        "rust" => build_rust(dir),
        "typescript" | "ts" => build_typescript(dir),
        "python" | "py" => build_python(dir),
        _ => {
            hprintln!("  No build step for language '{language}'");
            Ok(())
        }
    }
}

pub fn detect_language(dir: &Path) -> String {
    if dir.join("Cargo.toml").exists() {
        "rust".into()
    } else if dir.join("package.json").exists() {
        "typescript".into()
    } else if dir.join("pyproject.toml").exists() || dir.join("requirements.txt").exists() {
        "python".into()
    } else {
        "unknown".into()
    }
}

fn build_rust(dir: &Path) -> Result<()> {
    hprintln!("  Running cargo build --release...");
    let status = std::process::Command::new("cargo")
        .args(["build", "--release"])
        .current_dir(dir)
        .status()
        .context("Failed to run cargo build")?;
    if !status.success() {
        anyhow::bail!("cargo build failed");
    }
    Ok(())
}

/// Does this project define a `scripts.build` in `package.json`?
///
/// Parsed, not searched. The substring test this replaces (`s.contains(
/// "\"build\"")`) matched the string `"build"` anywhere in the file — a
/// dependency named `build`, a `"prebuild"` script, the word inside a
/// description, `"files": ["build"]`. Each of those made the CLI run
/// `<bundler> run build` against a script that does not exist, and npm's
/// failure for a missing script is indistinguishable from a failed build.
fn has_build_script(dir: &Path) -> bool {
    let Ok(text) = fs::read_to_string(dir.join("package.json")) else {
        return false;
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
        return false;
    };
    json.get("scripts")
        .and_then(|s| s.get("build"))
        .and_then(|b| b.as_str())
        .is_some_and(|s| !s.trim().is_empty())
}

fn build_typescript(dir: &Path) -> Result<()> {
    // bun if it is there, else the Node toolchain. Which Node program depends
    // on what is being run: a package script is `npm run build`; a one-off
    // binary from the registry is `npx esbuild`. `npx run build` — what this
    // used to emit — is neither. npx has no `run` subcommand, so it treated
    // `run` as a package name and went looking for a package called `run` on
    // the registry, which is a network fetch that either fails or, worse,
    // succeeds and executes somebody else's code.
    let bundler = if crate::toolchain::exists("bun") {
        "bun"
    } else {
        "npx"
    };

    let dist_dir = dir.join("dist");
    fs::create_dir_all(&dist_dir)?;

    let has_build_script = has_build_script(dir);

    let mut cmd;
    if has_build_script {
        let runner = if bundler == "bun" { "bun" } else { "npm" };
        hprintln!("  Bundling with {runner} run build...");
        cmd = std::process::Command::new(runner);
        cmd.args(["run", "build"]);
    } else if bundler == "bun" {
        hprintln!("  Bundling with bun build...");
        cmd = std::process::Command::new(bundler);
        cmd.args([
            "build",
            "src/index.ts",
            "--outdir",
            "dist",
            "--target",
            "node",
        ]);
    } else {
        hprintln!("  Bundling with npx esbuild...");
        cmd = std::process::Command::new(bundler);
        cmd.args([
            "esbuild",
            "src/index.ts",
            "--bundle",
            "--platform=node",
            "--format=cjs",
            "--outfile=dist/index.js",
        ]);
    }
    cmd.current_dir(dir);

    let program = cmd.get_program().to_string_lossy().to_string();
    let status = cmd
        .status()
        .with_context(|| format!("Failed to run `{program}`"))?;
    if !status.success() {
        anyhow::bail!("TypeScript bundling failed (`{program}` exited {status})");
    }
    Ok(())
}

fn build_python(dir: &Path) -> Result<()> {
    // Generate requirements.lock if uv is available
    if crate::toolchain::exists("uv") && dir.join("requirements.txt").exists() {
        hprintln!("  Generating requirements.lock with uv...");
        let status = std::process::Command::new("uv")
            .args([
                "pip",
                "compile",
                "requirements.txt",
                "-o",
                "requirements.lock",
            ])
            .current_dir(dir)
            .status()
            .context("Failed to run uv pip compile")?;
        if !status.success() {
            hprintln!("  Warning: uv pip compile failed, skipping lock file");
        }
    }
    Ok(())
}

/// Locate the release binary cargo actually produced for this plugin.
///
/// `cargo metadata` is the authority: it knows the real `target-dir` (which
/// `CARGO_TARGET_DIR`, `build.target-dir` or a parent workspace can move) and
/// the real bin-target names (which cargo mangles hyphen→underscore). A plugin
/// whose binary is not where cargo puts it declares `entry.command`; that is
/// treated as an override and wins whenever it resolves to a real file.
/// [`resolve_rust_binary`], except when the bundle is for a platform this
/// machine is not.
///
/// Cross-packing is where a build tool can do real damage quietly. The default
/// target directory holds the **host's** binary; packing it into a
/// `…-windows-x64.astraplugin` produces a bundle that installs on Windows and
/// cannot start, and nothing between here and the user's machine would notice —
/// the digests are all correct, the signature verifies, the manifest is
/// well-formed. Astra already shipped one bug of exactly this shape
/// (`get_download_url` mapping a macOS host to `linux-x64`).
///
/// So a foreign target is resolved **only** from `target/<triple>/release/`,
/// which is where `cargo build --target <triple>` puts it and where nothing
/// else can. If it is not there, the build fails and says how to produce it.
fn resolve_rust_binary_for(dir: &Path, entry_command: &str, target: Target) -> Result<PathBuf> {
    if target.matches_host_os() || target == Target::Noarch {
        return resolve_rust_binary(dir, entry_command);
    }

    let triples: &[&str] = match target {
        Target::LinuxX64 => &["x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl"],
        Target::WindowsX64 => &["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"],
        Target::MacosArm64 => &["aarch64-apple-darwin"],
        Target::Noarch => &[],
    };
    let suffix = if target == Target::WindowsX64 {
        ".exe"
    } else {
        ""
    };

    // The bin name is a property of the package, not of the host, so the host
    // resolution is reused for it and only the directory changes.
    let host_path = cargo_release_binary(dir)?;
    let stem = host_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .context("Resolved Rust binary has no file name")?;
    let target_root = host_path
        .parent()
        .and_then(Path::parent)
        .context("Could not find the cargo target directory")?;

    for triple in triples {
        let candidate = target_root
            .join(triple)
            .join("release")
            .join(format!("{stem}{suffix}"));
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    anyhow::bail!(
        "Cross-packing a {} bundle on {}, and no binary for it exists.\n  Looked in: {}\n\
         Build it first:  cargo build --release --target {}\n\
         Refusing to pack this machine's binary under that platform key — it would install and \
         then fail to start, with every digest and signature correct.",
        target.key(),
        std::env::consts::OS,
        triples
            .iter()
            .map(|t| target_root
                .join(t)
                .join("release")
                .join(format!("{stem}{suffix}"))
                .display()
                .to_string())
            .collect::<Vec<_>>()
            .join(", "),
        triples.first().copied().unwrap_or("<triple>")
    )
}

pub(super) fn resolve_rust_binary(dir: &Path, entry_command: &str) -> Result<PathBuf> {
    let from_cargo = cargo_release_binary(dir);

    // The override: `entry.command` relative to the plugin directory. On
    // Windows a manifest written on Linux says `target/release/foo`, so try the
    // executable suffix too rather than failing on a portable manifest.
    if !entry_command.is_empty() {
        let declared = dir.join(entry_command);
        if declared.is_file() {
            return Ok(declared);
        }
        let suffix = std::env::consts::EXE_SUFFIX;
        if !suffix.is_empty() {
            let with_suffix = dir.join(format!("{entry_command}{suffix}"));
            if with_suffix.is_file() {
                return Ok(with_suffix);
            }
        }
    }

    match from_cargo {
        Ok(path) if path.is_file() => Ok(path),
        Ok(path) => anyhow::bail!(
            "No plugin binary found.\n  cargo would produce: {}\n  entry.command says:  {}\n\
             Run `cargo build --release` first.",
            path.display(),
            if entry_command.is_empty() {
                "(not set)".to_string()
            } else {
                dir.join(entry_command).display().to_string()
            }
        ),
        Err(e) => Err(e.context(
            "Could not work out which binary this plugin builds. Set `entry.command` in \
             plugin.toml to the path of the built binary, relative to the plugin directory.",
        )),
    }
}

/// Ask cargo where the release binary for this package lands.
fn cargo_release_binary(dir: &Path) -> Result<PathBuf> {
    let output = std::process::Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(dir)
        .output()
        .context("Failed to run `cargo metadata`")?;
    if !output.status.success() {
        anyhow::bail!(
            "`cargo metadata` failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("`cargo metadata` returned invalid JSON")?;

    let target_dir = metadata
        .get("target_directory")
        .and_then(|v| v.as_str())
        .context("`cargo metadata` has no target_directory")?;

    let packages = metadata
        .get("packages")
        .and_then(|v| v.as_array())
        .context("`cargo metadata` has no packages")?;

    // `--no-deps` limits this to the workspace, but a plugin living inside a
    // workspace still sees its siblings — prefer the package rooted at `dir`.
    let mut bins: Vec<String> = Vec::new();
    let mut own_bins: Vec<String> = Vec::new();
    for package in packages {
        let is_own = package
            .get("manifest_path")
            .and_then(|v| v.as_str())
            .map(|p| Path::new(p).parent() == Some(dir))
            .unwrap_or(false);
        let targets = package.get("targets").and_then(|v| v.as_array());
        for target in targets.into_iter().flatten() {
            let is_bin = target
                .get("kind")
                .and_then(|v| v.as_array())
                .map(|kinds| kinds.iter().any(|k| k.as_str() == Some("bin")))
                .unwrap_or(false);
            if !is_bin {
                continue;
            }
            if let Some(name) = target.get("name").and_then(|v| v.as_str()) {
                if is_own {
                    own_bins.push(name.to_string());
                }
                bins.push(name.to_string());
            }
        }
    }

    let candidates = if own_bins.is_empty() { bins } else { own_bins };
    let name = match candidates.len() {
        0 => anyhow::bail!("This cargo package defines no [[bin]] target"),
        1 => candidates.into_iter().next().unwrap(),
        _ => anyhow::bail!(
            "This cargo package defines several binaries ({}). Set `entry.command` in \
             plugin.toml to pick one.",
            candidates.join(", ")
        ),
    };

    Ok(Path::new(target_dir)
        .join("release")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
}

/// Which directory roots `build` walks for this language, beside `ui/` and
/// `locales/` and the root allowlist.
///
/// `"."` is the whole project directory. `rust` is EMPTY on purpose: what ships
/// is the compiled binary added above, and nothing under `src/` or `tests/`
/// reaches the bundle at all.
///
/// It is a list rather than four arms of a `match` because a second reader
/// needs it. `commands::locale`'s N1 tells an author whether a locale-shaped
/// file outside `locales/` ships — the answer is "yes" for Python's `src/` and
/// "no" for the same path in a Rust project — and a message that restates the
/// packer's rules is a message that goes wrong the first time they change.
pub fn packed_source_roots(language: &str) -> &'static [&'static str] {
    match language {
        "rust" => &[],
        // `package.json` is deliberately not packed. `dist/index.js` is CJS, and
        // Node decides a `.js` file's module type from the nearest package.json —
        // shipping one that says `"type": "module"` would break the very bundle it
        // came with. Its dependencies are already inlined by the bundler.
        "typescript" | "ts" => &["dist"],
        "python" | "py" => &["src"],
        // No build convention to read: pack the directory as it stands.
        _ => &["."],
    }
}

/// What `build` walks in THIS project: [`packed_source_roots`], and for a Python plugin that is
/// not started from `src/` the code beside its script.
///
/// `plugin.toml` may say `args = ["main.py"]`. Until 0.6.1 only `src/` was packed, `check` and the
/// registry accepted the bundle, and three published plugins contained no code at all.
///
/// Taken are the script, the modules beside it, packages (a folder with `__init__.py`), and the
/// folders this code imports or names in quotes, `"data"` or `"data/x.json"`: two of the three
/// plugins read their lists and a helper program from such folders, and without them start and do
/// nothing. The code of a folder that is taken counts too.
/// Everything else stays out: the folder as it stands would also ship a `.env`. So do hidden files
/// and what git ignores, in these folders ([`private_files`]) and among the modules: a build on the
/// author's own machine sees files that no release from CI ever has.
pub fn packed_roots(dir: &Path) -> Vec<String> {
    let language = detect_language(dir);
    let mut roots: Vec<String> =
        packed_source_roots(&language).iter().map(|r| r.to_string()).collect();
    if !matches!(language.as_str(), "python" | "py") {
        return roots;
    }
    let manifest = fs::read_to_string(dir.join("plugin.toml"))
        .ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok());
    let Some(script) = manifest
        .as_ref()
        .and_then(|m| start_files_in(m, dir).into_iter().find(|f| dir.join(f).is_file()))
    else {
        return roots;
    };
    let top = script.split('/').next().unwrap_or_default();
    if top == "src" {
        return roots;
    }
    if top != script {
        roots.push(top.to_string());
    }
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (Ok(name), Ok(kind)) = (e.file_name().into_string(), e.file_type()) else {
            continue;
        };
        if kind.is_file() && is_python(&name) {
            files.push(name);
        } else if kind.is_dir()
            && !name.starts_with('.')
            && !EXCLUDED_DIRS.contains(&name.as_str())
            && !matches!(name.as_str(), "tests" | "test" | "src" | "ui" | "locales")
        {
            folders.push(name);
        }
    }
    let ignored = ignored_by_git(dir).unwrap_or_default();
    files.retain(|f| *f == script || !ignored.contains(f));
    let mut code: String =
        files.iter().chain([&script]).map(|f| code_under(dir, f, &ignored)).collect();
    let mut taken: Vec<String> = Vec::new();
    while let Some(at) = folders.iter().position(|f| {
        dir.join(f).join("__init__.py").is_file()
            || names_in_quotes(&code, f)
            || (imports(&code, f) && holds_code(&dir.join(f)))
    }) {
        let folder = folders.swap_remove(at);
        code.push_str(&code_under(dir, &folder, &ignored));
        taken.push(folder);
    }
    let mut beside: Vec<String> =
        files.into_iter().chain(taken).filter(|name| !roots.contains(name)).collect();
    beside.sort();
    roots.extend(beside);
    roots
}

/// The Python code of a file, or of a folder with everything below it, without what git ignores:
/// a virtual environment in the project names a great deal that is none of the plugin's.
fn code_under(dir: &Path, root: &str, ignored: &BTreeSet<String>) -> String {
    let mut code = String::new();
    let walk = WalkDir::new(dir.join(root)).sort_by_file_name().into_iter();
    for file in walk.filter_entry(|e| !excluded(e)).flatten() {
        let rel = file.path().strip_prefix(dir).unwrap_or(file.path());
        let rel = rel.to_string_lossy().replace('\\', "/");
        if file.file_type().is_file() && is_python(&rel) && (rel == root || !is_ignored(ignored, &rel)) {
            code.push_str(&fs::read_to_string(file.path()).unwrap_or_default());
            code.push('\n');
        }
    }
    code
}

/// `"data"` or `"data/x.json"`.
fn names_in_quotes(code: &str, name: &str) -> bool {
    ['"', '\''].iter().any(|q| {
        code.contains(&format!("{q}{name}{q}")) || code.contains(&format!("{q}{name}/"))
    })
}

/// `import logic`, `import logic.core`, `from logic import x`: Python needs no `__init__.py`.
fn imports(code: &str, name: &str) -> bool {
    code.lines().any(|line| {
        let mut words = line.trim_start().split([' ', ',', '\t']).filter(|w| !w.is_empty());
        let is_it = |w: &str| w.split('.').next() == Some(name);
        match words.next() {
            Some("from") => words.next().is_some_and(is_it),
            Some("import") => words.any(is_it),
            _ => false,
        }
    })
}

/// Files beside plugin.toml that the plugin's code names in quotes and the bundle does not hold.
/// One that looks private is not mentioned: `load_dotenv(".env")` is no request to publish it.
fn named_and_not_packed(dir: &Path, builder: &BundleBuilder) -> Vec<String> {
    let ignored = ignored_by_git(dir).unwrap_or_default();
    let code: String = packed_roots(dir).iter().map(|r| code_under(dir, r, &ignored)).collect();
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|f| !f.starts_with('.') && !private_name(f) && !ignored.contains(f))
        .filter(|f| f != PLUGIN_TOML_ENTRY && !is_python(f) && !builder.contains(f))
        .filter(|f| ['"', '\''].iter().any(|q| code.contains(&format!("{q}{f}{q}"))))
        .collect();
    names.sort();
    names
}

fn excluded(entry: &walkdir::DirEntry) -> bool {
    entry.file_type().is_dir()
        && EXCLUDED_DIRS.contains(&entry.file_name().to_string_lossy().as_ref())
}

fn is_python(name: &str) -> bool {
    name.ends_with(".py") || name.ends_with(".pyw")
}

/// What stays out of a packed folder, as bundle paths, and why: hidden files, what git ignores, and
/// where git cannot be asked the names that usually hold a password or key.
///
/// Not `strict` is for `src/` and for a project packed as it stands, where a build step may write
/// what the plugin needs and git ignores: there an ignored file stays out by its name alone.
///
/// `starts` are the program and the script the plugin starts with: never left out.
fn private_files(
    dir: &Path,
    root: &str,
    strict: bool,
    starts: &[String],
) -> BTreeMap<String, &'static str> {
    let ignored = ignored_by_git(dir);
    let mut private = BTreeMap::new();
    let walk = WalkDir::new(dir.join(root)).min_depth(1).into_iter();
    for entry in walk.filter_entry(|e| !excluded(e)).flatten() {
        let Ok(rel) = entry.path().strip_prefix(dir) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if !entry.file_type().is_file() || starts.contains(&rel) {
            continue;
        }
        let why = if is_hidden(&rel) {
            HIDDEN
        } else if (strict || private_name(&rel))
            && ignored.as_ref().is_some_and(|files| is_ignored(files, &rel))
        {
            "ignored by git"
        } else if ignored.is_none() && private_name(&rel) {
            "its name looks private, and git could not be asked"
        } else {
            continue;
        };
        private.insert(rel, why);
    }
    private
}

const HIDDEN: &str = "hidden";

/// Of [`private_files`] the hidden ones alone, for a folder that is packed as somebody made it.
fn hidden_files(dir: &Path, root: &str, starts: &[String]) -> BTreeMap<String, &'static str> {
    let mut hidden = private_files(dir, root, false, starts);
    hidden.retain(|_, why| *why == HIDDEN);
    hidden
}

/// `.libs` and `.dylibs` hold the native libraries of a Python wheel, `.vite` a bundler's list of
/// what it wrote.
fn is_hidden(path: &str) -> bool {
    path.split('/').any(|part| {
        part.starts_with('.') && !matches!(part, ".libs" | ".dylibs" | ".vite")
    })
}

/// A repository inside an ignored folder is listed as the folder alone, `data/other/`.
fn is_ignored(ignored: &BTreeSet<String>, path: &str) -> bool {
    ignored.contains(path) || ignored.iter().any(|f| f.ends_with('/') && path.starts_with(f.as_str()))
}

/// Word lists that come with a speech or language model. `tokens.json` is none: an app keeps its
/// sign-in there.
const MODEL_TOKENS: &[&str] = &["tokens.txt", "special_tokens_map.json", "added_tokens.json"];

/// Names that usually hold a password or a key. Code is never judged by its name.
fn private_name(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let is = |ends: &[&str]| ends.iter().any(|e| name.ends_with(e));
    !is(&[".py", ".pyw", ".js", ".cjs", ".mjs", ".ts", ".mts", ".jsx", ".tsx", ".css", ".html"])
        && (is(&[".pem", ".key", ".pfx", ".p12"])
            || name.contains("password")
            || ["id_rsa", "id_dsa", "id_ecdsa", "id_ed25519"].iter().any(|key| name.starts_with(key))
            || name.starts_with("credentials")
            || name.contains("secret")
            || (name.contains("token") && !name.contains("tokenizer") && !MODEL_TOKENS.contains(&&*name)))
}

fn say_left_out(file: &str, why: &str) {
    if is_python(file) {
        hprintln!(
            "  Warning: {file} is left out ({why}). If the plugin imports it, it will not start: \
             take it out of .gitignore or rename it."
        );
    } else {
        hprintln!("    without {file}: {why}");
    }
}

/// The files in `dir` that git ignores, relative to it. `None` when git cannot say: not installed,
/// failing, no repository, or the whole project lies in an ignored folder.
fn ignored_by_git(dir: &Path) -> Option<BTreeSet<String>> {
    let args = ["ls-files", "--others", "--ignored", "--exclude-standard", "-z", "--", "."];
    let out = crate::git::command(dir, &args).output().ok().filter(|o| o.status.success())?;
    let files: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    (!files.contains(PLUGIN_TOML_ENTRY)).then_some(files)
}

/// The files `[entry]` may start through an interpreter, as paths in the bundle; empty when it
/// starts none of the plugin's. More than one where either would do: `-m pkg.plugin` is
/// `pkg/plugin.py` or `pkg/plugin/__main__.py`.
///
/// `has` answers for the project or for the bundle. The registry asks the same rule of a bundle
/// (`startFileFindings`), and both are held to `testdata/start-file/cases.json`: a plugin that
/// starts must never be refused, so whatever this cannot read is passed over.
fn start_files(manifest: &toml::Value, has: &dyn Fn(&str) -> bool) -> Vec<String> {
    let Some(entry) = manifest.get("entry") else {
        return Vec::new();
    };
    let args: Vec<&str> = entry
        .get("args")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str())
        .collect();
    let command = entry.get("command").and_then(|c| c.as_str()).unwrap_or("");
    // Astra starts the plugin in `[entry] cwd`, relative to the plugin's folder.
    let cwd = entry.get("cwd").and_then(|c| c.as_str()).unwrap_or(".");
    let clean = |p: &str| {
        let joined = format!("{cwd}/{p}").replace('\\', "/");
        let mut parts: Vec<&str> = Vec::new();
        for part in joined.split('/').filter(|part| !part.is_empty() && *part != ".") {
            if part == ".." && parts.last().is_some_and(|last| *last != "..") {
                parts.pop();
            } else {
                parts.push(part);
            }
        }
        parts.join("/")
    };
    let program = command.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
    let program = program.trim_end_matches(".exe");
    let python = program == "py"
        || program
            .strip_prefix("python")
            .is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.'));
    if python {
        return match python_start(&args) {
            Some(PythonStart::Module(module)) => {
                let path = module.replace('.', "/");
                let top = clean(path.split('/').next().unwrap_or_default());
                // `-m uvicorn` starts an installed package. A module is the plugin's own when its
                // first name is a module or a folder of code here, or `src`, no package's name.
                let own = path.split('/').next() == Some("src")
                    || has(&format!("{top}.py"))
                    || has(&format!("{top}/*.py"));
                if own {
                    vec![clean(&format!("{path}.py")), clean(&format!("{path}/__main__.py"))]
                } else {
                    Vec::new()
                }
            }
            Some(PythonStart::Script(script)) if is_python(script) && !is_absolute(script) => {
                vec![clean(script)]
            }
            _ => Vec::new(),
        };
    }
    if matches!(program, "node" | "bun" | "deno") {
        // `--cwd app` moves the start, and `npm:foo` or `https://` is no file of the plugin's.
        if args.iter().any(|a| *a == "--cwd" || a.starts_with("--cwd=") || has_scheme(a)) {
            return Vec::new();
        }
        // Which option takes a value differs by program and version, so every script among the
        // arguments counts, and one that is there is enough. An argument that is none may be what
        // starts: `node . settings.js`.
        let words = args.iter().filter(|a| !a.starts_with('-') && **a != "run");
        let script = |a: &str| {
            !is_absolute(a) && [".js", ".cjs", ".mjs", ".ts", ".mts"].iter().any(|e| a.ends_with(e))
        };
        return if words.clone().all(|a| script(a)) {
            words.map(|a| clean(a)).collect()
        } else {
            Vec::new()
        };
    }
    Vec::new()
}

enum PythonStart<'a> {
    Module(&'a str),
    Script(&'a str),
}

/// What Python's own command line starts: the first of `-m`, `-c` and an argument that is no option.
fn python_start<'a>(args: &[&'a str]) -> Option<PythonStart<'a>> {
    let mut rest = args.iter().copied();
    while let Some(arg) = rest.next() {
        if arg.starts_with("--") {
            continue;
        }
        let Some(flags) = arg.strip_prefix('-') else {
            return Some(PythonStart::Script(arg));
        };
        // Short options may stand together, `-um pkg`; the first that takes a value ends them.
        if let Some(at) = flags.find(['m', 'c', 'X', 'W']) {
            let value = &flags[at + 1..];
            let value = if value.is_empty() { rest.next()? } else { value };
            match flags.as_bytes()[at] {
                b'm' => return Some(PythonStart::Module(value)),
                b'c' => return None,
                _ => {}
            }
        }
    }
    None
}

fn is_absolute(path: &str) -> bool {
    path.starts_with(['/', '\\']) || path.as_bytes().get(1) == Some(&b':')
}

/// `https://…`, `npm:…`, `jsr:…`. One letter before the colon is a Windows drive.
fn has_scheme(arg: &str) -> bool {
    arg.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1 && scheme.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

/// [`start_files`] of the project on disk.
fn start_files_in(manifest: &toml::Value, dir: &Path) -> Vec<String> {
    start_files(manifest, &|path| match path.strip_suffix("/*.py") {
        Some(folder) => holds_code(&dir.join(folder)),
        None => dir.join(path).is_file(),
    })
}

fn holds_code(folder: &Path) -> bool {
    WalkDir::new(folder).into_iter().filter_entry(|e| !excluded(e)).flatten().any(|e| {
        e.file_type().is_file() && is_python(&e.file_name().to_string_lossy())
    })
}

/// A bundle without the file its own `[entry]` starts installs everywhere and runs nowhere. The
/// registry refuses one too (`E_ENTRY_NOT_IN_BUNDLE`), so this is where the author hears it first.
fn refuse_absent_entry(manifest: &toml::Value, dir: &Path, builder: &BundleBuilder) -> Result<()> {
    let wanted = start_files_in(manifest, dir);
    if wanted.is_empty() || wanted.iter().any(|f| builder.contains(f)) {
        return Ok(());
    }
    Err(crate::output::Rejected::err(format!(
        "refusing to pack: `[entry]` starts {}, and the bundle would not contain it. Nothing was \
         written.\n\n  Check the path in plugin.toml, upper and lower case too. It is relative to \
         the plugin's folder.",
        wanted[0]
    )))
}

/// `check`'s half of [`refuse_absent_entry`]: the script `[entry]` starts, when the project does
/// not have it. JavaScript is left to `build`, which may be what writes it.
pub fn absent_start_file(manifest: &toml::Value, dir: &Path) -> Option<String> {
    let wanted = start_files_in(manifest, dir);
    let missing = !wanted.is_empty() && !wanted.iter().any(|f| dir.join(f).is_file());
    (missing && !dir.join("package.json").exists()).then(|| wanted[0].clone())
}

fn add_python_lockfiles(dir: &Path, builder: &mut BundleBuilder) -> Result<()> {
    for name in &["requirements.lock", "requirements.txt"] {
        let p = dir.join(name);
        if p.exists() && !builder.contains(name) {
            builder.add_path(name, &p)?;
        }
    }
    Ok(())
}

fn add_directory(
    target: &Path,
    builder: &mut BundleBuilder,
    base: &Path,
    left_out: &BTreeMap<String, &'static str>,
) -> Result<()> {
    // Sorted so the walk order is a property of the tree, not of the file
    // system's directory iteration order. The builder sorts too, but a
    // deterministic walk is what makes the *error* on a duplicate path
    // deterministic as well.
    let walk = WalkDir::new(target)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| !excluded(e));

    for entry in walk {
        let entry = entry.context("Failed to walk the plugin directory")?;
        let path = entry.path();

        // Symlinks are not followed (WalkDir's default) and are not packed: a
        // ZIP symlink entry is a link the extractor would have to resolve
        // against a directory the archive controls.
        if !entry.file_type().is_file() {
            continue;
        }

        let rel = path
            .strip_prefix(base)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");

        // The bundle's own generated entries never come from the tree.
        if rel == PLUGIN_TOML_ENTRY || left_out.contains_key(&rel) {
            continue;
        }
        // Nor does a bundle from an earlier build sitting in the plugin
        // directory. Without this, the second `astra-plugin build` in a row
        // packs the first one's output, and the third packs the second.
        if rel.ends_with(".astraplugin") {
            continue;
        }
        if builder.contains(&rel) {
            continue;
        }
        builder.add_path(&rel, path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boundary of `max_artifact_bytes`, which is the half of that rule a
    /// later edit can get wrong without anyone noticing.
    ///
    /// The rule itself was proved the only way it can be — by building an
    /// archive over the cap, once, by hand: a scaffolded python plugin with one
    /// 314,572,800-byte incompressible file in `ui/` packed to 314,628,268
    /// bytes and `build` exited 1. That is not something to run on every CI
    /// job. What IS worth running is the arithmetic, because `>` and `>=` are
    /// one keystroke apart, both read as correct, and getting either wrong
    /// turns a refusal into a warning or a warning into a refusal — the first
    /// silently restores the failure this rule exists to end, and the second
    /// refuses a legal 128 MiB plugin.
    #[test]
    fn the_artifact_cap_refuses_over_and_warns_at_half() {
        let cap = crate::commands::locale::cap("max_artifact_bytes") as u64;
        assert_eq!(
            cap, 268_435_456,
            "the cap moved. astra-registry owns this number — if it really changed there, this \
             literal and the row in spec/listing-limits.yaml both follow it, and \
             `tools/check-locales.py --rules C20` is what compares the two repositories."
        );

        assert_eq!(
            artifact_verdict(cap + 1, cap),
            ArtifactVerdict::Over,
            "one byte over the cap must be refused. The registry's comparison is \
             `head.size > max_artifact_bytes` in bot/ingest.mjs; a `build` one byte more \
             permissive than that hands the author back the post-tag refusal this rule exists \
             to move. Fix the comparison in `artifact_verdict`, not this line."
        );
        assert_eq!(
            artifact_verdict(cap, cap),
            ArtifactVerdict::Near,
            "a bundle EXACTLY at the cap is legal — the registry refuses `> cap`, not `>= cap`. \
             Refusing it here refuses a plugin the registry accepts, which is the direction a \
             pack-time gate must never be wrong in. Fix `artifact_verdict`, not this line."
        );

        // Half warns, one byte under half does not.
        assert_eq!(
            artifact_verdict(cap / 2, cap),
            ArtifactVerdict::Near,
            "the warning is at HALF the cap, inclusive, because at half a bundle can no longer \
             take one more payload the size of the one it is carrying. To move the threshold, \
             move ARTIFACT_WARN_RECIPROCAL and rewrite the sentence attached to it — a \
             threshold with no sentence is a number the next person deletes."
        );
        assert_eq!(
            artifact_verdict(cap / 2 - 1, cap),
            ArtifactVerdict::Quiet,
            "one byte under half must be silent. This prints on every build of a plugin that \
             size, and a warning an author cannot act on is one they learn to skip past."
        );

        // The case every real plugin in this repository is in: `examples/doom`,
        // the largest, at 15,638,822 bytes.
        assert_eq!(
            artifact_verdict(15_638_822, cap),
            ArtifactVerdict::Quiet,
            "examples/doom is the largest bundle this repository produces, at 5.8% of the cap. \
             If it now warns, the threshold has moved far enough that every real plugin warns, \
             and a warning everybody gets is one nobody reads."
        );

        assert_eq!(
            artifact_verdict(u64::MAX, cap),
            ArtifactVerdict::Over,
            "the doubling in the warning test overflows on a large enough artifact. It is a \
             `saturating_mul` for that reason: a plain `*` panics in debug and wraps in \
             release, and a wrapped product would report the largest possible bundle as quiet."
        );
    }

    /// A bundle over the cap, and the sentence its author reads.
    ///
    /// Separate from the arithmetic above because the arithmetic being right is
    /// not what makes this rule worth having — the message is. An author who
    /// hits this has already spent a `cargo build --release` and half a
    /// gigabyte of disk, and the only thing that saves them a second round is
    /// being told which cap, by how much, and which repair is the fake one.
    ///
    /// **What this does NOT cover, said out loud:** deleting the
    /// `check_artifact_size(&output_path, &verified)?` line from `run` leaves
    /// every test in this file green. Catching that needs an end-to-end build
    /// of an archive over 256 MiB, which is 600 MB of scratch and a full
    /// deflate pass over incompressible bytes — done once, by hand, and written
    /// down in
    /// `spec/listing-limits.yaml` rather than run on every CI job. That is a
    /// floor this test has by construction, not an oversight.
    #[test]
    fn an_oversized_bundle_is_told_which_cap_and_which_repair_is_fake() {
        let cap = crate::commands::locale::cap("max_artifact_bytes") as u64;
        let bundle = Bundle {
            manifest: crate::bundle::BundleManifest {
                schema: SCHEMA.to_string(),
                plugin_id: "big".into(),
                version: "0.1.0".into(),
                platform: Target::Noarch.platform(),
                protocol: PLUGIN_PROTOCOL_VERSION,
                min_astra_version: String::new(),
                capabilities: vec![],
                permissions: BTreeMap::new(),
                permissions_hash: String::new(),
                entry: ManifestEntry {
                    command: "./x".into(),
                    args: vec![],
                },
                files: vec![crate::bundle::FileEntry {
                    path: "ui/model.bin".into(),
                    sha256: String::new(),
                    size: cap + 1,
                    mode: "0644".into(),
                }],
            },
            manifest_digest: String::new(),
            artifact_sha256: String::new(),
            artifact_size: cap + 1,
            entries: vec![],
            signed: false,
        };

        let err = check_artifact_size(Path::new("big-0.1.0-noarch.astraplugin"), &bundle)
            .expect_err("a bundle over max_artifact_bytes must be refused");
        let msg = format!("{err:#}");

        // Exit 1 is "the artefact is wrong"; exit 2 is "the CLI could not
        // answer". A release workflow branches on that, and an oversized
        // bundle reported as 2 reads as the toolchain having fallen over.
        assert_eq!(
            crate::output::code_for(&err),
            1,
            "an oversized bundle is a rejection, not a tool failure"
        );

        for needle in [
            // The cap, exactly, so it can be compared with the registry's.
            "268435456",
            // The size, exactly, for the same reason.
            &(cap + 1).to_string()[..],
            // Which file, so `unzip -l` has somewhere to start.
            "ui/model.bin",
            // Where the number lives, in both repositories.
            "spec/listing-limits.yaml",
            "astra-registry/policy/limits.json",
            // The OTHER cap, named so it is not mistaken for this one. The two
            // are different numbers in different units and an author who
            // shrinks against the wrong one gets a second refusal.
            "max_extract_bytes",
            // And the repair that looks fastest and is fake: raising the copy.
            "What NOT to do: raise the number",
        ] {
            assert!(
                msg.contains(needle),
                "the refusal no longer contains {needle:?}. This message is the entire value of \
                 the rule — an author who gets a bare `too large` has to go and read another \
                 repository to find out by how much and what to do.\n\n{msg}"
            );
        }
    }

    /// `spec/icon-formats.yaml` is the list; this file only mirrors it.
    ///
    /// The failure this prevents is silent at both ends. `astra-plugin build`
    /// packs the formats below; `astra-registry`'s `ICON_FORMATS` decides which
    /// ones become a store card. A format in one list and not the other is an
    /// author who added an icon, watched the build pack it, and got a blank
    /// card with no error anywhere to explain it. The registry checks the same
    /// spec file from its side, so the two lists can only ever be wrong
    /// together with this file.
    #[test]
    fn the_packed_icon_formats_are_the_ones_the_spec_declares() {
        let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spec/icon-formats.yaml");
        let text = fs::read_to_string(&spec)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", spec.display()));
        let declared: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();

        assert_eq!(
            declared, ICON_FILENAMES,
            "spec/icon-formats.yaml and ICON_FILENAMES disagree. Order matters: it is the \
             preference order both this packer and the registry's picker use when a plugin \
             ships more than one icon."
        );
    }

    /// The substring test this replaces said "yes" to every one of these.
    ///
    /// Each is a real shape of `package.json`: a dependency called `build`
    /// (there is one on npm), a `prebuild` script, `"files": ["build"]`, and
    /// the word in a description. `<bundler> run build` against any of them
    /// fails with npm's "Missing script: build", which reads exactly like a
    /// build error and sent authors looking at their TypeScript.
    #[test]
    fn only_a_real_scripts_build_counts_as_a_build_script() {
        let dir = std::env::temp_dir().join("astra-cli-has-build-script");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let write = |json: &str| std::fs::write(dir.join("package.json"), json).unwrap();

        write(r#"{"scripts":{"build":"esbuild src/index.ts"}}"#);
        assert!(has_build_script(&dir));

        for decoy in [
            r#"{"dependencies":{"build":"^1.0.0"}}"#,
            r#"{"scripts":{"prebuild":"rm -rf dist"}}"#,
            r#"{"files":["build"]}"#,
            r#"{"description":"tools you build with"}"#,
            r#"{"scripts":{"build":"   "}}"#,
            r#"{"scripts":{}}"#,
            r#"{}"#,
            r#"not json at all"#,
        ] {
            write(decoy);
            assert!(
                !has_build_script(&dir),
                "substring-matched a decoy: {decoy}"
            );
        }

        std::fs::remove_file(dir.join("package.json")).unwrap();
        assert!(!has_build_script(&dir), "no package.json, no build script");
        let _ = std::fs::remove_dir_all(&dir);
    }

    const BASE: &str = r#"
[plugin]
id = "dice-roller"
name = "Dice Roller"
version = "0.1.1"

[entry]
command = "target/release/dice_roller"

[capabilities]
tools = true
actions = true
"#;

    #[test]
    fn stamping_rewrites_the_command_and_records_the_target() {
        let out = stamp_manifest(BASE, "./bin/dice_roller", Target::LinuxX64).unwrap();
        let parsed: toml::Value = toml::from_str(&out).unwrap();
        assert_eq!(
            parsed["entry"]["command"].as_str().unwrap(),
            "./bin/dice_roller"
        );
        assert_eq!(parsed["platform"]["os"][0].as_str().unwrap(), "linux");
        assert_eq!(parsed["platform"]["arch"][0].as_str().unwrap(), "x86_64");
        assert_eq!(parsed["bundle"]["target"].as_str().unwrap(), "linux-x64");
        assert_eq!(parsed["bundle"]["schema"].as_str().unwrap(), SCHEMA);
        // The author's other keys survive the edit.
        assert_eq!(parsed["plugin"]["name"].as_str().unwrap(), "Dice Roller");
    }

    #[test]
    fn noarch_stamps_empty_platform_lists() {
        let out = stamp_manifest(BASE, "node", Target::Noarch).unwrap();
        let parsed: toml::Value = toml::from_str(&out).unwrap();
        assert!(parsed["platform"]["os"].as_array().unwrap().is_empty());
        assert!(parsed["platform"]["arch"].as_array().unwrap().is_empty());
        assert_eq!(parsed["bundle"]["target"].as_str().unwrap(), "noarch");
    }

    #[test]
    fn stamping_overrides_an_authors_wrong_platform_claim() {
        let authored = format!("{BASE}\n[platform]\nos = [\"windows\"]\narch = [\"aarch64\"]\n");
        let out = stamp_manifest(&authored, "./bin/x", Target::LinuxX64).unwrap();
        let parsed: toml::Value = toml::from_str(&out).unwrap();
        assert_eq!(parsed["platform"]["os"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["platform"]["os"][0].as_str().unwrap(), "linux");
        assert_eq!(parsed["platform"]["arch"][0].as_str().unwrap(), "x86_64");
    }

    #[test]
    fn executables_come_from_the_declared_list_not_a_directory_prefix() {
        let toml_str =
            format!("{BASE}\n[bundle]\nexecutables = [\"runtime/python\", \"run.sh\"]\n");
        let manifest: toml::Value = toml::from_str(&toml_str).unwrap();
        let execs = declared_executables(&manifest).unwrap();
        assert!(execs.contains("runtime/python"));
        assert!(execs.contains("run.sh"));
        assert!(!execs.iter().any(|e| e.starts_with("bin/")));
    }

    #[test]
    fn a_traversing_executable_declaration_is_refused() {
        let toml_str = format!("{BASE}\n[bundle]\nexecutables = [\"../../bin/sh\"]\n");
        let manifest: toml::Value = toml::from_str(&toml_str).unwrap();
        assert!(declared_executables(&manifest).is_err());
    }

    #[test]
    fn capabilities_are_the_true_ones_sorted() {
        let manifest: toml::Value = toml::from_str(BASE).unwrap();
        assert_eq!(declared_capabilities(&manifest), vec!["actions", "tools"]);
    }

    /// **3.10's acceptance criterion, as a test.** `build` never claims a trust
    /// outcome it cannot deliver.
    ///
    /// The words are asserted rather than merely the absence of "Signed",
    /// because the failure this guards against is a future edit that reaches
    /// for a reassuring phrase — "verified", "trusted", "authentic" — over an
    /// artifact that has none of those properties. The only positive claim the
    /// note is allowed to make is about the *registry*.
    #[test]
    fn the_build_note_never_claims_a_trust_outcome() {
        let note = trust_note();
        assert!(note.contains("Unsigned."), "{note}");
        assert!(
            note.contains("Local keys are not a trust signal in Astra"),
            "{note}"
        );
        assert!(note.contains("trust comes from the registry"), "{note}");
        assert!(note.contains(TRUST_DOC_URL), "{note}");
        for forbidden in [
            "Signed with",
            "signed with",
            "verified",
            "trusted",
            "authentic",
        ] {
            assert!(
                !note.contains(forbidden),
                "the build note must not say {forbidden:?}: {note}"
            );
        }
    }

    /// `build` holds no reference to a signing key at all — not a call, not an
    /// import. The 3.10 change is that signing *moved*, and a module that still
    /// knew how to sign would be one careless `if` away from doing it again.
    #[test]
    fn build_does_not_link_the_signing_path() {
        let src = include_str!("build.rs");
        for forbidden in ["load_signing_key", "append_legacy_signature", "SIGNATURE"] {
            // The test module names them; the code above it must not.
            let code = src.split("#[cfg(test)]").next().unwrap();
            assert!(
                !code.contains(forbidden),
                "build.rs must not reference {forbidden:?} outside its tests"
            );
        }
    }

    /// The regression this file's `declared_permissions` was written wrong for.
    ///
    /// It read `reason` out of each entry by hand, so `types` and `scopes` never
    /// left `plugin.toml`. Reading the section with the daemon's own
    /// deserialiser is what makes the packer structurally unable to know fewer
    /// fields than the daemon does.
    #[test]
    fn the_whole_permission_request_survives_plugin_toml() {
        let manifest: toml::Value = toml::from_str(
            r#"
            [permissions]
            fire_trigger     = { reason = "Fires the on_dice_roll trigger you configure" }
            subscribe_events = { types = ["command_completed", "tool_started"], reason = "Watches" }
            set_variable     = { scopes = ["plugin"] }
            "#,
        )
        .unwrap();

        let packed = declared_permissions(&manifest).unwrap();
        assert_eq!(packed.len(), 3);
        assert_eq!(
            packed["subscribe_events"].types,
            vec!["command_completed".to_string(), "tool_started".to_string()],
            "subscribe_events.types is an allowlist the daemon enforces; dropping it \
             grants the permission over no events at all"
        );
        assert_eq!(packed["set_variable"].scopes, vec!["plugin".to_string()]);
        assert_eq!(
            packed["fire_trigger"].reason,
            "Fires the on_dice_roll trigger you configure"
        );
        // A bare `{reason}` request carries no empty lists into the hash.
        assert!(packed["fire_trigger"].types.is_empty());
        assert!(packed["fire_trigger"].scopes.is_empty());
    }

    /// An id this build does not recognise is packed anyway. `permissions_hash`
    /// covers the bytes three repositories hash, so dropping one here would make
    /// an old CLI and a new daemon disagree about what the author declared —
    /// and the id may be one the *user's* daemon knows perfectly well.
    #[test]
    fn an_unknown_permission_id_is_packed_rather_than_dropped() {
        let manifest: toml::Value =
            toml::from_str("[permissions]\ntime_travel = { reason = \"Nope\" }\n").unwrap();
        let packed = declared_permissions(&manifest).unwrap();
        assert_eq!(packed["time_travel"].reason, "Nope");
    }

    /// An absent section is the empty set, which §5.6 reads as default-deny.
    #[test]
    fn no_permissions_section_is_the_empty_set() {
        let manifest: toml::Value = toml::from_str("[capabilities]\ntools = true\n").unwrap();
        assert!(declared_permissions(&manifest).unwrap().is_empty());
    }

    /// `build` runs the validator, and it runs it BEFORE anything is written.
    ///
    /// The bypass this closes was proven, not supposed: two readers of
    /// `plugin.toml` live in this binary — `check`'s, through the shared
    /// manifest crate, and the hand-parsed `toml::Value` above — and only the
    /// first validated. A fixture whose description was Russian and whose only
    /// locale file was `ru.json` built clean, exit 0, with every rule `check`
    /// enforces one command away from being optional.
    #[test]
    fn build_refuses_what_check_refuses_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("astra-build-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("locales")).unwrap();
        // No Cargo.toml, no package.json, no pyproject: `detect_language` says
        // "unknown" and there is no build step, so what this exercises is the
        // gate and nothing else.
        fs::write(
            dir.join("plugin.toml"),
            "[plugin]\nid = \"chess\"\nname = \"Chess\"\nversion = \"0.1.0\"\n\
             description = \"Шахматы против локального бота\"\n\n\
             [entry]\ncommand = \"./chess\"\n\n[capabilities]\ntools = true\n",
        )
        .unwrap();
        fs::write(
            dir.join("locales/en.json"),
            "{\"listing.name\":\"Chess\",\"listing.description\":\"Шахматы против локального бота\"}",
        )
        .unwrap();
        // A real entry file, so that WITHOUT the gate this build SUCCEEDS. That
        // is what makes the mutation legible: remove the gate and this test
        // fails on `expect_err`, saying the description packed — rather than on
        // some later invariant, which would send the next reader after the wrong
        // thing entirely.
        fs::write(dir.join("chess"), b"#!/bin/sh\nexit 0\n").unwrap();

        let err = run(BuildOptions {
            path: dir.to_str().unwrap(),
            output: Some(dir.join("out.astraplugin").to_str().unwrap()),
            target: Some(Target::Noarch),
            reproducible: true,
            no_sign: false,
        })
        .expect_err("a description in another alphabet must not pack");
        let msg = format!("{err:#}");
        assert!(msg.contains("refusing to pack"), "{msg}");
        assert!(msg.contains("[E11]"), "{msg}");
        // Exit 1 — the plugin is wrong — and not 2, which means this tool could
        // not answer. Every release workflow branches on the difference.
        assert_eq!(crate::output::code_for(&err), 1, "{msg}");
        assert!(
            !dir.join("out.astraplugin").exists(),
            "`Nothing was written` has to be true: a truncated archive left behind is one an \
             author mistakes for a build"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn interpreted_languages_default_to_noarch() {
        let dir = dir_with("targets", BASE);
        for language in ["typescript", "python"] {
            assert_eq!(resolve_target(None, language, &dir).unwrap(), Target::Noarch);
        }
        assert_eq!(
            resolve_target(Some(Target::WindowsX64), "rust", &dir).unwrap(),
            Target::WindowsX64
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// Ten plugins in the catalogue said `os = ["windows"]` and were offered on every system.
    #[test]
    fn a_script_plugin_that_leaves_a_system_out_gets_a_bundle_for_each_it_names() {
        use Target::*;
        for (os, targets, default) in [
            ("[]", vec![Noarch], Noarch),
            (r#"["windows", "linux", "macos"]"#, vec![Noarch], Noarch),
            (r#"["solaris"]"#, vec![Noarch], Noarch),
            (r#"["windows"]"#, vec![WindowsX64], WindowsX64),
            (r#"["windows", "linux"]"#, vec![LinuxX64, WindowsX64], Noarch),
        ] {
            let dir = dir_with("os", &format!("{BASE}\n[platform]\nos = {os}\n"));
            assert_eq!(script_targets(&dir), targets, "{os}");
            assert_eq!(resolve_target(None, "python", &dir).unwrap(), default, "{os}");
            assert_eq!(resolve_target(Some(Noarch), "python", &dir).unwrap(), Noarch, "{os}");
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// `max_icon_bytes`, the registry's cap on the icon a release carries into
    /// its catalogue. Over it the registry DROPS the icon and publishes the
    /// release anyway (`W_ICON_DROPPED`), so `build` warns and never refuses —
    /// and the icon it measures is the one the registry picks: the first of
    /// `ICON_FILENAMES` present, so a small `icon.png` beside a huge `icon.svg`
    /// is fine and the reverse is not. Watched failing by measuring the LAST
    /// icon present, by `>=`, and by returning a refusal instead of a warning.
    #[test]
    fn an_icon_over_the_registry_cap_is_warned_about_and_never_refused() {
        let cap = crate::commands::locale::cap("max_icon_bytes") as u64;
        assert_eq!(
            cap, 8192,
            "the cap moved. astra-registry owns this number — if it really changed there, this \
             literal and the row in spec/listing-limits.yaml both follow it, and \
             `tools/check-locales.py --rules C20` is what compares the two repositories."
        );

        let dir = std::env::temp_dir().join(format!("astra-build-icon-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let png = |size: u64| {
            let mut bytes = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
            bytes.resize(size as usize, 0x42);
            bytes
        };

        assert_eq!(
            icon_size_warning(&dir),
            None,
            "no icon at all is not this rule's business"
        );

        fs::write(dir.join("icon.png"), png(cap)).unwrap();
        assert_eq!(
            icon_size_warning(&dir),
            None,
            "an icon exactly at the cap is one the registry keeps"
        );

        fs::write(dir.join("icon.png"), png(cap + 1)).unwrap();
        let warned = icon_size_warning(&dir).expect("one byte over the cap must be warned about");
        for want in [
            "icon.png",
            &(cap + 1).to_string(),
            &cap.to_string(),
            "max_icon_bytes",
            "drops",
            "128x128",
        ] {
            assert!(
                warned.contains(want),
                "the warning does not say {want:?}:\n{warned}"
            );
        }

        // The registry picks the first name in spec/icon-formats.yaml's order,
        // so a small PNG beside an oversized SVG is the icon that ships.
        fs::write(dir.join("icon.png"), png(100)).unwrap();
        fs::write(dir.join("icon.svg"), vec![b' '; (cap + 1) as usize]).unwrap();
        assert_eq!(
            icon_size_warning(&dir),
            None,
            "an oversized icon.svg beside a small icon.png was warned about, but the registry \
             picks the PNG"
        );
        fs::remove_file(dir.join("icon.png")).unwrap();
        assert!(
            icon_size_warning(&dir).is_some_and(|w| w.contains("icon.svg")),
            "with the PNG gone the oversized SVG is the icon, and it was not warned about"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// The same rule through `run`: an icon over `max_icon_bytes` builds, and is
    /// PACKED. The warning is the whole of what `build` does about it, because
    /// the registry lists the release and only the picture is lost. Watched
    /// failing by turning the warning in `run` into a `bail!`.
    #[test]
    fn a_build_with_an_icon_over_the_registry_cap_still_packs_it() {
        let cap = crate::commands::locale::cap("max_icon_bytes");
        let dir = std::env::temp_dir().join(format!("astra-build-icon-run-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("plugin.toml"),
            "[plugin]\nid = \"chess\"\nname = \"Chess\"\nversion = \"0.1.0\"\n\
             description = \"Plays chess against a local bot\"\n\n\
             [entry]\ncommand = \"./chess\"\n\n[capabilities]\ntools = true\n",
        )
        .unwrap();
        fs::write(dir.join("chess"), b"#!/bin/sh\nexit 0\n").unwrap();
        let mut icon = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
        icon.resize(cap * 4, 0x42);
        fs::write(dir.join("icon.png"), &icon).unwrap();

        let out = dir.join("out.astraplugin");
        run(BuildOptions {
            path: dir.to_str().unwrap(),
            output: Some(out.to_str().unwrap()),
            target: Some(Target::Noarch),
            reproducible: true,
            no_sign: false,
        })
        .expect("an icon over the registry's cap is a warning, never a refusal");
        let packed = crate::bundle::Bundle::open(&out).expect("the bundle verifies");
        assert!(
            packed.manifest.files.iter().any(|f| f.path == "icon.png"),
            "the oversized icon was left out of the bundle; the registry decides what to drop"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── the reserved top-level keys, `kind` and `requires` ─────────────────

    use crate::commands::validate::reserved_key_fixtures::{
        FUTURE_ITEM, KIND_REFUSAL, REQUIRES_REFUSAL, dir_with, plugin_with,
    };

    /// `build` over `manifest`, packed to `out.astraplugin` in its directory:
    /// the error and whether anything was written.
    fn pack(tag: &str, manifest: &str) -> (Result<()>, bool) {
        let dir = dir_with(tag, manifest);
        let out = dir.join("out.astraplugin");
        let got = run(BuildOptions {
            path: dir.to_str().unwrap(),
            output: Some(out.to_str().unwrap()),
            target: Some(Target::Noarch),
            reproducible: true,
            no_sign: false,
        });
        let written = out.exists();
        let _ = fs::remove_dir_all(&dir);
        (got, written)
    }

    fn pack_refusal(tag: &str, manifest: &str) -> String {
        let (got, written) = pack(tag, manifest);
        let err = got.expect_err("the reserved keys refuse this manifest; it must not pack");
        let msg = format!("{err:#}");
        assert_eq!(
            crate::output::code_for(&err),
            1,
            "a refusal is exit 1, not 2: {msg}"
        );
        assert!(!written, "`Nothing was written` has to be true: {msg}");
        msg
    }

    /// **`build` (the pack step) refuses another kind with the sentence.** It
    /// read the manifest as a `toml::Value` and asked `check` for errors only
    /// after `plugin.id` — so it packed a game integration as a plugin, and an
    /// item with no `[plugin]` failed as "plugin.id not found", exit 2.
    #[test]
    fn build_refuses_another_kind_and_writes_nothing() {
        let msg = pack_refusal("build-kind", &plugin_with("kind = \"game-integration\""));
        assert!(msg.contains(KIND_REFUSAL), "{msg}");
        let msg = pack_refusal("build-item", FUTURE_ITEM);
        assert!(msg.contains(KIND_REFUSAL), "{msg}");
        assert!(!msg.contains("plugin.id not found"), "{msg}");

        // `--all-targets` refuses once, as exit 1, and not as two skipped
        // targets and "could not be built", which is exit 2.
        let dir = dir_with("build-all", &plugin_with("kind = \"game-integration\""));
        let err = run_all_targets(BuildOptions {
            path: dir.to_str().unwrap(),
            output: None,
            target: None,
            reproducible: true,
            no_sign: false,
        })
        .expect_err("--all-targets must refuse it too");
        let _ = fs::remove_dir_all(&dir);
        let msg = format!("{err:#}");
        assert!(msg.contains(KIND_REFUSAL), "{msg}");
        assert_eq!(crate::output::code_for(&err), 1, "{msg}");
    }

    #[test]
    fn build_refuses_a_non_empty_requires_and_writes_nothing() {
        let msg = pack_refusal(
            "build-requires",
            &plugin_with("requires = [{ id = \"x\", range = \"^1\" }]"),
        );
        assert!(msg.contains(REQUIRES_REFUSAL), "{msg}");
    }

    /// The control, without which the refusals above prove nothing: the same
    /// plugin packs with no `kind`, and with `kind = "plugin"`.
    #[test]
    fn build_packs_kind_plugin_and_absent_kind() {
        for top in ["", "kind = \"plugin\"", "requires = []"] {
            let (got, written) = pack("build-pass", &plugin_with(top));
            got.unwrap_or_else(|e| panic!("{top:?} must pack: {e:#}"));
            assert!(written, "{top:?} packed and wrote nothing");
        }
    }

    /// zip 9 records the build host as each entry's "made by" system unless
    /// told otherwise. On Windows that is DOS, whose attributes carry no Unix
    /// mode, so a reader synthesises 0664 and the bundle fails its own mode
    /// check; and the same sources hash differently on Windows and Linux.
    /// Every entry is made by Unix, on every host.
    #[test]
    fn every_entry_is_made_by_unix_whatever_the_build_host() {
        let dir = dir_with("build-made-by-unix", &plugin_with(""));
        let out = dir.join("out.astraplugin");
        run(BuildOptions {
            path: dir.to_str().unwrap(),
            output: Some(out.to_str().unwrap()),
            target: Some(Target::Noarch),
            reproducible: true,
            no_sign: false,
        })
        .unwrap_or_else(|e| panic!("must pack: {e:#}"));
        let mut archive = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        assert!(archive.len() >= 2, "a manifest and at least one file");
        for i in 0..archive.len() {
            let entry = archive.by_index(i).unwrap();
            let name = entry.name().unwrap().into_owned();
            assert_eq!(
                entry.system(),
                zip::System::Unix,
                "{name} is made by {:?}",
                entry.system()
            );
            let mode = entry.unix_mode().map(|m| m & 0o7777);
            assert!(
                matches!(mode, Some(0o644 | 0o755)),
                "{name} has mode {mode:?}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// A Python plugin's folder packed as `build` packs it: the names in the bundle, or the refusal.
    fn packed_python(tag: &str, args: &str, files: &[&str]) -> Result<Vec<String>, String> {
        packed_python_in(tag, args, files, "")
    }

    /// The same with more lines for `[entry]`. A `.gitignore` among `files` makes it a repository
    /// that ignores `secret*`.
    fn packed_python_in(
        tag: &str,
        args: &str,
        files: &[&str],
        entry: &str,
    ) -> Result<Vec<String>, String> {
        let dir = dir_with(
            tag,
            &format!(
                "[plugin]\nid = \"one\"\nname = \"One\"\nversion = \"1.0.0\"\ndescription = \"A plugin\"\n\n\
                 [entry]\ncommand = \"python\"\nargs = {args}\nruntimes = [\"python\"]\n{entry}\n[capabilities]\ntools = true\n"
            ),
        );
        fs::write(dir.join("requirements.txt"), "").unwrap();
        fs::write(dir.join("pyproject.toml"), "").unwrap();
        for f in files {
            let path = dir.join(f);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let text = match *f {
                "logic.py" => "A = BASE / \"data\"\nB = 'prompts/one.txt'\n",
                ".gitignore" => "secret*\n",
                _ => "x = 1\n",
            };
            fs::write(path, text).unwrap();
        }
        if files.contains(&".gitignore") {
            let made = std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status();
            assert!(made.unwrap().success());
        }
        let out = dir.join("out.astraplugin");
        let got = run(BuildOptions {
            path: dir.to_str().unwrap(),
            output: Some(out.to_str().unwrap()),
            target: Some(Target::Noarch),
            reproducible: true,
            no_sign: false,
        });
        assert_eq!(got.is_ok(), out.exists(), "written if and only if it packed");
        let names = got.map_err(|e| format!("{e:#}")).map(|()| {
            let mut zip = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
            let mut names: Vec<String> =
                (0..zip.len()).map(|i| zip.by_index(i).unwrap().name().unwrap().to_string()).collect();
            names.retain(|n| !n.ends_with(".json") && !n.starts_with("requirements") && n != "plugin.toml");
            names.sort();
            names
        });
        let _ = fs::remove_dir_all(&dir);
        names
    }

    /// Three published plugins started `main.py` beside plugin.toml, and their bundles had no code.
    #[test]
    fn a_script_beside_the_manifest_is_packed_with_what_its_code_uses_and_nothing_else() {
        let names = packed_python(
            "py-root",
            r#"["-u", "main.py"]"#,
            &["main.py", "logic.py", "pkg/__init__.py", "pkg/a.py", "tests/__init__.py", "tests/t.py", ".env", "notes/n.py", "venv/__init__.py", "data/list.txt", "prompts/one.txt"],
        );
        assert_eq!(
            names.unwrap(),
            ["data/list.txt", "logic.py", "main.py", "pkg/__init__.py", "pkg/a.py", "prompts/one.txt"]
        );
    }

    /// A build on the author's own machine sees files that no release from CI has.
    #[test]
    fn hidden_files_and_what_git_ignores_stay_out_of_the_packed_folders() {
        let names = packed_python(
            "py-private",
            r#"["main.py"]"#,
            &[
                "main.py", "logic.py", "data/list.txt", "data/.env", "data/.keys/a.pem", "data/secret.pem",
                "secret_settings.py", ".gitignore",
            ],
        );
        assert_eq!(names.unwrap(), ["data/list.txt", "logic.py", "main.py"]);
    }

    /// No repository, so nobody can say what is ignored: the usual names of keys stay out.
    #[test]
    fn without_git_the_names_of_keys_stay_out_and_code_does_not() {
        let names = packed_python(
            "py-names",
            r#"["main.py"]"#,
            &[
                "main.py", "logic.py", "data/list.txt", "data/a.pem", "data/A.KEY", "data/id_rsa",
                "data/my-token.txt", "data/credentials", "data/client_secret.txt",
                "data/tokenizer.txt", "data/token_tools.py", "secrets.py",
            ],
        );
        assert_eq!(
            names.unwrap(),
            ["data/list.txt", "data/token_tools.py", "data/tokenizer.txt", "logic.py", "main.py", "secrets.py"]
        );
    }

    /// git lists it as the folder alone, and never the files in it.
    #[test]
    fn a_repository_inside_an_ignored_folder_stays_out() {
        let dir = dir_with("py-nested", BASE);
        for (f, text) in [(".gitignore", "own/\n"), ("data/own/a.txt", "x"), ("data/b.txt", "x")] {
            let path = dir.join(f);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        for at in [dir.clone(), dir.join("data/own")] {
            assert!(crate::git::command(&at, &["init", "-q"]).status().unwrap().success());
        }
        let private = private_files(&dir, "data", true, &[]);
        assert_eq!(private.get("data/own/a.txt"), Some(&"ignored by git"));
        assert!(!private.contains_key("data/b.txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_start_file_is_looked_for_where_astra_starts_it() {
        for (cwd, args, files, want) in [
            ("src", r#"["plugin.py"]"#, &["src/plugin.py"][..], &["src/plugin.py"][..]),
            ("./app", r#"["-m", "run"]"#, &["app/run.py", "app/x.txt"], &["app/run.py", "app/x.txt"]),
            (".", r#"["-m", "pkg"]"#, &["pkg/__main__.py"], &["pkg/__main__.py"]),
            (".", r#"["main.pyw"]"#, &["main.pyw"], &["main.pyw"]),
            ("app", r#"["../main.py"]"#, &["main.py", "app/x.txt"], &["main.py"]),
            // An installed package starts the plugin: no file of the project's to ask for.
            (".", r#"["-m", "uvicorn", "src.app:app"]"#, &["src/app.py"], &["src/app.py"]),
        ] {
            let names = packed_python_in("py-cwd", args, files, &format!("cwd = \"{cwd}\"\n"));
            assert_eq!(names.unwrap(), want, "{cwd} {args}");
        }
        let gone = packed_python_in("py-gone", r#"["plugin.py"]"#, &["src/other.py"], "cwd = \"src\"\n");
        assert!(gone.unwrap_err().contains("starts src/plugin.py"));
    }

    #[test]
    fn a_script_in_a_folder_of_its_own_is_packed_with_the_folder() {
        let names = packed_python("py-app", r#"["./app/run.py"]"#, &["app/run.py", "app/data/x.txt"]);
        assert_eq!(names.unwrap(), ["app/data/x.txt", "app/run.py"]);
    }

    /// The registry asks the same of every bundle, with the same cases.
    #[test]
    fn the_start_file_rule_is_the_registrys() {
        let cases = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/start-file/cases.json"),
        ).unwrap();
        let cases: serde_json::Value = serde_json::from_str(&cases).unwrap();
        let cases = cases["cases"].as_array().unwrap();
        assert!(cases.len() >= 32);
        for case in cases {
            let files: Vec<&str> =
                case["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
            let has = |path: &str| match path.strip_suffix("*.py") {
                Some(folder) => files.iter().any(|f| f.starts_with(folder) && is_python(f)),
                None => files.contains(&path),
            };
            let mut entry = toml::Table::new();
            entry.insert("command".into(), case["command"].as_str().unwrap().into());
            let args = case["args"].as_array().unwrap().iter();
            entry.insert("args".into(), args.map(|a| a.as_str().unwrap()).collect::<Vec<_>>().into());
            if let Some(cwd) = case["cwd"].as_str() {
                entry.insert("cwd".into(), cwd.into());
            }
            let manifest = toml::Value::Table([("entry".to_string(), entry.into())].into_iter().collect());
            let wanted = start_files(&manifest, &has);
            let missing = (!wanted.iter().any(|f| has(f))).then(|| wanted.first()).flatten();
            assert_eq!(missing.map(String::as_str), case["missing"].as_str(), "{case}");
        }
    }

    #[test]
    fn a_folder_the_code_imports_is_packed_and_its_own_code_counts() {
        let files = ["main.py", "logic.py", "plain/a.py", "data/x.txt", "prompts/one.txt", "tools/b.py"];
        // `logic.py` (see `packed_python_in`) names data/ and prompts/; nothing names plain/ or tools/.
        let names = packed_python("py-import", r#"["main.py"]"#, &files).unwrap();
        assert_eq!(names, ["data/x.txt", "logic.py", "main.py", "prompts/one.txt"]);
        for (code, taken) in [
            ("import plain", true),
            ("  from plain.a import x", true),
            ("import os, plain.a as p", true),
            ("import plainer", false),
            ("# plain words", false),
            ("from . import plain", false),
        ] {
            assert_eq!(imports(code, "plain"), taken, "{code}");
        }
    }

    /// `src/` too, and a project without requirements.txt, which is packed as it stands. What git
    /// ignores for another reason stays in there: a build step may have written it.
    #[test]
    fn a_private_file_stays_out_of_src_and_of_a_project_packed_whole() {
        let src = ["src/plugin.py", "src/.env", "src/secret_key.pem", ".gitignore", "src/secret_made.py"];
        let names = packed_python("py-src-private", r#"["-m", "src.plugin"]"#, &src).unwrap();
        assert_eq!(names, ["src/plugin.py", "src/secret_made.py"]);

        let dir = dir_with("whole", "[entry]\ncommand = \"./run\"\n");
        for f in ["run", ".env", "id_rsa", "data/x.txt", "bin/token-counter", "lib/token.js", "passwords.txt"] {
            fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            fs::write(dir.join(f), "").unwrap();
        }
        fs::write(dir.join(".gitignore"), "run\nid_rsa\nbin/\nlib/\npasswords.txt\n").unwrap();
        let git = std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status();
        assert!(git.unwrap().success());
        let private: Vec<String> = private_files(&dir, ".", false, &["bin/token-counter".to_string()]).into_keys().collect();
        assert_eq!(private, [".env", ".gitignore", "id_rsa", "passwords.txt"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Local builds of speech plugins and of plugins with vendored wheels lost these on the way.
    #[test]
    fn a_models_files_and_a_wheels_libraries_are_not_private() {
        for name in ["tokens.txt", "special_tokens_map.json", "tokenizer.json", "id_map.json", "token.py", "token.js"] {
            assert!(!private_name(name), "{name}");
        }
        for name in ["token.json", "tokens.json", "id_rsa", "id_ed25519.pub", "my_secret.txt", "Passwords.txt", "a/b.pem"] {
            assert!(private_name(name), "{name}");
        }
        for path in ["src/vendor/PIL/.dylibs/libjpeg.dylib", "numpy/.libs/blas.dll", "ui/.vite/manifest.json"] {
            assert!(!is_hidden(path), "{path}");
        }
        for path in [".env", "dist/.env", "src/.git/x", "vendor/.libs/.env"] {
            assert!(is_hidden(path), "{path}");
        }
    }

    /// The scaffold's shape stays as it was: a helper script at the root is not the plugin's.
    #[test]
    fn a_plugin_started_from_src_packs_src_alone() {
        for args in [r#"["-m", "src.plugin"]"#, r#"["src/plugin.py"]"#] {
            let names = packed_python("py-src", args, &["src/__init__.py", "src/plugin.py", "release.py"]);
            assert_eq!(names.unwrap(), ["src/__init__.py", "src/plugin.py"], "{args}");
        }
    }

    #[test]
    fn a_bundle_without_its_own_start_file_is_refused() {
        for args in [r#"["main.py"]"#, r#"["-m", "src.other"]"#] {
            let said = packed_python("py-none", args, &["src/plugin.py"]).unwrap_err();
            assert!(said.contains("`[entry]` starts "), "{said}");
        }
    }
}
