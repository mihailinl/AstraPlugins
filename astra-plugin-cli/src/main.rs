//! `astra-plugin` — the whole authoring loop: scaffold, run, check, test,
//! build, sign, publish.
//!
//! # The command set, and what is deliberately not in it
//!
//! There is **no `login`**. Getting a plugin listed routes through a browser
//! the author is already signed into — the registry reads attested bundles off
//! a GitHub Release and verifies each one from scratch, so a submission carries
//! a repository and a tag and nothing else. That means no keyring to integrate
//! with, no credentials file to leak, and no token in a shell history. A
//! `login` here would be a credential store built to hold something nothing
//! asks for.
//!
//! **Amended 2026-09-24, CLI 0.4.0 (contract ROLL-47 row C3).** This paragraph
//! used to add "no second account to create", and from this release that is
//! false. A repository is now bound to a Minice account holding
//! `publish:plugin` (since contract 4.0.0, 2026-10-10): the author mints a
//! binding token in the panel, signed in to that account,
//! and `init-ci --binding <token>` writes it into the owner file. The rest
//! stands, and C26 is what holds it — this CLI still has no `login`, stores no
//! credential, and calls no service: the token is public text in a file, and
//! the panel is a page `publish` opens in the author's own browser.
//!
//! **Amended 2026-12-01, the agent key (contract 6.46.0, ID-78).** From this
//! version the last sentence holds with one exception, and only when the user
//! asks for it with `--agent-key`, the key in `ASTRA_AGENT_KEY` or on stdin.
//! Then, and only then, it calls two services: minice-id, to
//! exchange the key for an access token of at most five minutes, and the
//! plugins service, to do one of the two things a key can do — mint a binding
//! (`init-ci --agent-key`) or submit a release (`publish --agent-key`). It
//! still stores nothing: no key file, no token cache, no login. Both calls and
//! the key's handling are `src/agent_key.rs`, and C26 now holds the HTTP client to
//! that one file. Without a key, everything above is still exactly true.
//!
//! # `--json` and exit codes
//!
//! Every subcommand takes `--json` and prints exactly one document. Exit codes
//! are 0 / 1 / 2 and the split matters — see [`crate::output`].
//!
//! # `RUST_LOG`
//!
//! Documented since 0.1 and inert until now: no subscriber was ever installed,
//! so every `tracing` event this CLI and its dependencies emitted went nowhere.
//! `main` installs one.

mod agent_key;
mod binding;
mod bundle;
mod commands;
mod daemon;
mod git;
mod github;
mod locales;
mod output;
mod panel;
mod templates;
mod toolchain;

use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::output::Verdict;

#[derive(Parser)]
#[command(
    name = "astra-plugin",
    version,
    about = "Astra Plugin Development CLI",
    after_help = "Exit codes: 0 success · 1 the plugin/bundle is wrong · 2 the CLI could not run \
                  the check.\nRUST_LOG controls trace output, e.g. RUST_LOG=astra_plugin=debug."
)]
struct Cli {
    /// Print one JSON document instead of human output. Progress lines are
    /// suppressed so the output is safe to pipe.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

impl Commands {
    /// The subcommand's name, for the `RUST_LOG` trace. One place, so a new
    /// subcommand that forgets it shows up as a compile error.
    fn name(&self) -> &'static str {
        match self {
            Commands::New { .. } => "new",
            Commands::Dev { .. } => "dev",
            Commands::Build { .. } => "build",
            Commands::Sign { .. } => "sign",
            Commands::Verify { .. } => "verify",
            Commands::Test { .. } => "test",
            Commands::Doctor { .. } => "doctor",
            Commands::Logs { .. } => "logs",
            Commands::Check { .. } => "check",
            Commands::InitCi { .. } => "init-ci",
            Commands::Version { .. } => "version",
            Commands::Publish { .. } => "publish",
            Commands::Keygen { .. } => "keygen",
            Commands::Locale { .. } => "locale",
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new plugin project from a template
    #[command(alias = "create")]
    New {
        /// Plugin name (lowercase, hyphens allowed)
        name: String,

        /// Programming language
        #[arg(short, long, default_value = "rust")]
        lang: String,

        /// What kind of plugin this is. Picks the capabilities and the example
        /// code; `--capabilities` overrides the capability set it implies.
        #[arg(short, long, default_value = "tool", value_parser = commands::create::TEMPLATE_NAMES)]
        template: String,

        /// Frontend independent of the backend language (for UI contributions)
        #[arg(long, default_value = "vanilla", value_parser = ["vanilla", "react"])]
        ui: String,

        /// Capabilities (comma-separated: tools, tts, stt, wakeword, ai_provider, web_search,
        /// image_provider, music_provider, client, actions, triggers, ui_contributions,
        /// event_handlers, dom_access, native_widgets).
        /// Overrides whatever --template implies.
        #[arg(short, long, alias = "caps")]
        capabilities: Option<String>,

        /// Output directory (default: ./<name>)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Start a plugin in dev mode (sideload into the running Astra + hot-reload)
    Dev {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Daemon gRPC address. Defaults to the port the running daemon wrote
        /// to <config>/daemon.port, else 127.0.0.1:32000.
        #[arg(long)]
        daemon_addr: Option<String>,

        /// Spawn the plugin process directly instead of asking the daemon to.
        /// The plugin cannot register with Astra this way — see the note it prints.
        #[arg(long)]
        standalone: bool,
    },

    /// Build a plugin into a distributable .astraplugin bundle
    Build {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Output file path. Defaults to <id>-<version>-<target>.astraplugin,
        /// which is the name a published bundle must have — the target segment
        /// is the registry's platform key.
        #[arg(short, long)]
        output: Option<String>,

        /// Platform this bundle is for: linux-x64, windows-x64, macos-arm64, or noarch.
        /// Defaults to the host for native plugins and noarch for
        /// TypeScript/Python.
        #[arg(long)]
        target: Option<String>,

        /// Assert deterministic packing: sorted entries, mtime 1980-01-01,
        /// fixed compression level. Two builds from the same inputs produce
        /// the same sha256.
        #[arg(long)]
        reproducible: bool,

        /// Deprecated no-op: `build` never signs. Kept because the pinned
        /// release workflow passes it, and dropping the flag would break every
        /// already-published author workflow. Removed with the format's
        /// legacy pair.
        #[arg(long, hide = true)]
        no_sign: bool,

        /// Build every bundle this plugin needs to be installable everywhere
        /// Astra runs. One file for TypeScript and Python (noarch); one per
        /// platform for Rust, each from its own `cargo build --target`.
        #[arg(long, conflicts_with = "target")]
        all_targets: bool,
    },

    /// Append the retiring in-ZIP SIGNATURE/PUBKEY pair to a built bundle.
    ///
    /// An optional second factor, not a trust signal: Astra checks the in-ZIP
    /// pair against a pinned Astra publisher key, so a bundle signed with your
    /// own key is untrusted exactly as an unsigned one is. What makes Astra
    /// install a plugin is the registry record countersigning sha256(whole
    /// file). Both this command and the format entries it writes are removed
    /// in a future release.
    Sign {
        /// The .astraplugin to sign, in place.
        file: String,

        /// Read the Ed25519 seed from this path instead of
        /// ~/.astra/plugin-keys/private.key. A path, never the key itself.
        #[arg(long)]
        key: Option<String>,
    },

    /// Verify a built .astraplugin bundle and print its digests
    Verify {
        /// Path to the .astraplugin file
        file: String,
    },

    /// Run the conformance suite against a real plugin process.
    ///
    /// Starts the plugin the way the daemon starts it, against a mock daemon
    /// serving PluginHostService, and calls every inbound hook that the
    /// manifest's capabilities imply. A hook `spec/hooks.yaml` marks
    /// `required` may not answer UNIMPLEMENTED; an `optional` one may, because
    /// UNIMPLEMENTED is the protocol's way of saying "this hook is absent".
    Test {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Use whatever is already built instead of building first.
        #[arg(long)]
        no_build: bool,

        /// Write the machine-readable conformance report here.
        #[arg(long)]
        report: Option<String>,
    },

    /// Answer, in one command, every question asked when a plugin will not
    /// start: toolchains, the daemon, the manifest, the entry point,
    /// permissions, the platform block, the release workflow.
    Doctor {
        /// Path to plugin directory (default: current directory). Project
        /// checks are skipped when it holds no plugin.toml.
        #[arg(default_value = ".")]
        path: String,

        /// Daemon gRPC address to probe.
        #[arg(long)]
        daemon_addr: Option<String>,
    },

    /// Read a plugin's output from the daemon that spawned it
    Logs {
        /// Plugin id. Default: the plugin.id of the manifest in --path.
        plugin_id: Option<String>,

        /// Where to look for a plugin.toml when no id is given
        #[arg(long, default_value = ".")]
        path: String,

        /// Daemon gRPC address
        #[arg(long)]
        daemon_addr: Option<String>,

        /// How many lines of tail to ask for
        #[arg(short = 'n', long, default_value_t = 200)]
        lines: i32,

        /// Keep polling until Ctrl+C
        #[arg(short, long)]
        follow: bool,
    },

    /// Check a plugin manifest, config schema and release workflow
    #[command(alias = "validate")]
    Check {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Treat warnings as errors
        #[arg(long)]
        strict: bool,

        /// Apply the fixes that can be applied mechanically, then re-check.
        /// Only rewrites what it can prove; everything else is still reported.
        #[arg(long)]
        fix: bool,

        /// Ask GitHub whether the release workflow pin is current. Off by
        /// default: `astra-plugin dev` runs `check --strict` on every start,
        /// and the release workflow tells the check what it is running from
        /// through ASTRA_PLUGIN_WORKFLOW_SHA, so neither needs the network.
        #[arg(long)]
        resolve_pin: bool,

        /// Read the binding line from this tag's commit instead of the working
        /// tree, as the registry will: `<tag>^{commit}` of the repository root,
        /// whatever `plugin-dir` says. Local git only.
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,
    },

    /// Write .github/workflows/release.yml: a short workflow you own that builds
    /// and releases on a tag. --reusable writes a pinned caller of the Astra
    /// reusable workflow instead.
    InitCi {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Implies --reusable: a 40-hex commit to pin (used verbatim, no
        /// network), or a ref name to resolve. Default: the released workflow
        /// tag, else the default branch head.
        #[arg(long = "ref")]
        workflow_ref: Option<String>,

        /// Set the extra apt packages the Linux build needs, e.g.
        /// "libasound2-dev pkg-config". With --reusable, omitted, an existing
        /// file's value is kept.
        #[arg(long)]
        linux_packages: Option<String>,

        /// Implies --reusable: never touch the network, keep the pin already
        /// in the file.
        #[arg(long)]
        offline: bool,

        /// Write the caller of the Astra reusable workflow, pinned to a commit
        /// of it, instead of a workflow you own. Re-run it to upgrade the pin;
        /// it keeps your inputs. A file that already calls the reusable
        /// workflow stays that way on a re-run without this flag.
        #[arg(long, conflicts_with_all = ["binding", "agent_key"])]
        reusable: bool,

        /// Write `astra-binding: <TOKEN>` as the first line of the repository
        /// root's `.well-known/astra-plugin-owner`, removing every earlier
        /// binding line in any case, and do nothing else. TOKEN is the one the
        /// panel minted. No network.
        #[arg(long, value_name = "TOKEN", conflicts_with_all = ["workflow_ref", "linux_packages", "offline"])]
        binding: Option<String>,

        /// Mint the binding token with an agent key, for the `origin`
        /// repository, and write its line as `--binding` would. Takes no value:
        /// the key comes from ASTRA_AGENT_KEY, else one line of stdin. Calls
        /// minice-id and the plugins service (ASTRA_ID_URL, ASTRA_PLUGINS_URL
        /// override them).
        #[arg(long, conflicts_with_all = ["workflow_ref", "linux_packages", "offline", "binding"])]
        agent_key: bool,
    },

    /// Set the version in plugin.toml and every other manifest at once
    Version {
        /// The new version, strict semver and without a leading 'v'
        version: String,

        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Allow a version that sorts below the current one. Astra refuses to
        /// install a downgrade, so such a release is uninstallable.
        #[arg(long)]
        allow_downgrade: bool,
    },

    /// Release this version and submit it: check, tag, wait, submit.
    ///
    /// Runs the local checks, tags HEAD and pushes that one tag if origin does
    /// not have it (it asks first), waits for your workflow's GitHub Release,
    /// then opens the panel's submission page. It commits nothing, pushes no
    /// branch and never moves a tag; run it again to resume. It uploads no
    /// bundle: the registry reads them off your GitHub Release and verifies
    /// each one. You submit in the panel, signed in to the Minice account the
    /// repository is bound to — or, with an agent key, the CLI submits for you
    /// and holds the key only for the run.
    Publish {
        /// Path to plugin directory (default: current directory)
        #[arg(default_value = ".")]
        path: String,

        /// Run every check the registry runs that can be run locally, name the
        /// ones only the registry can run, and stop.
        #[arg(long)]
        dry_run: bool,

        /// No longer needed, and removed in the next minor release: the
        /// registry detects a new tag by itself. Prints that, then opens the
        /// same submission page.
        #[arg(long)]
        notify: bool,

        /// Source repository as `owner/name`. Default: the `origin` remote.
        #[arg(long)]
        repo: Option<String>,

        /// Release tag. Default: the plugin's tag prefix plus its version.
        #[arg(long)]
        tag: Option<String>,

        /// Only print the submission page's URL: no checks, no tag, no push,
        /// no wait, no browser.
        #[arg(long)]
        print_url: bool,

        /// Tag and push without asking. Needed where there is no terminal.
        #[arg(long)]
        yes: bool,

        /// Do not wait for the GitHub Release; go to the submission at once.
        #[arg(long)]
        no_wait: bool,

        /// Minutes to wait for the GitHub Release.
        #[arg(long, default_value_t = 30, value_name = "MINUTES")]
        timeout: u64,

        /// Submit the release with an agent key instead of opening the panel.
        /// Takes no value: the key comes from ASTRA_AGENT_KEY, else one line of
        /// stdin; the variable alone never submits. Calls minice-id and the
        /// plugins service (ASTRA_ID_URL, ASTRA_PLUGINS_URL override them).
        /// --dry-run still wins: no network.
        #[arg(long, conflicts_with_all = ["print_url", "notify"])]
        agent_key: bool,
    },

    /// Generate the OPTIONAL Ed25519 keypair `astra-plugin sign` uses.
    ///
    /// You do not need one to publish: `build` does not read it, and Astra's
    /// trust comes from the registry record over sha256(whole file), not from
    /// any key you hold.
    Keygen {
        /// Overwrite existing keypair
        #[arg(long)]
        force: bool,
    },

    /// Manage `locales/` — the plugin's translations, and its store card's text.
    ///
    /// A plugin ships one flat `locales/<code>.json` per language beside
    /// `plugin.toml`. `astra-plugin check` and `astra-plugin build` enforce the
    /// rules over that directory; these commands are how you satisfy them
    /// without reading them.
    Locale {
        #[command(subcommand)]
        command: LocaleCommands,

        /// Path to plugin directory (default: current directory)
        #[arg(long, default_value = ".", global = true)]
        path: String,
    },
}

#[derive(Subcommand)]
enum LocaleCommands {
    /// The vocabulary, what this plugin ships, key counts and deltas.
    ///
    /// Always prints how many codes `spec/locales.yaml` declares beside how
    /// many this plugin ships, so an empty result reads as empty rather than
    /// as a pass.
    Ls,

    /// Seed a locale from `en.json`, with the plural rows that code needs.
    ///
    /// Keeps every value already translated, and NAMES every key it removes
    /// because `en.json` no longer declares it. Refuses a code Astra cannot be
    /// set to — `zh-CN` is packed, digested, signed and read by nothing.
    Add {
        /// A language code from `spec/locales.yaml`, e.g. `ru`.
        code: String,

        /// Delete translated values `en.json` cannot seed, instead of refusing.
        ///
        /// Needed only when a key was renamed or dropped out of `en.json` and
        /// the translation of the old one is still here. Without it those
        /// values are a refusal, because this command cannot tell a rename
        /// from a deletion and a translation is the one thing in `locales/`
        /// that cannot be regenerated.
        #[arg(long)]
        prune: bool,
    },

    /// Rewrite `locales.lock.json`, and `en.json`'s two `listing.*` keys.
    ///
    /// State is DERIVED from what is on disk, never asserted: a value equal to
    /// English is untranslated, a value that differs is stamped with a digest
    /// of the English it was made against, and a digest that no longer matches
    /// is stale. A stale entry is not re-stamped without `--accept`.
    Sync {
        /// `ru` or `ru:msg.done.other` — accept a stale translation as still
        /// correct. Prints what it accepted, and lands in a committed diff.
        #[arg(long, value_name = "CODE[:KEY]")]
        accept: Vec<String>,
    },

    /// The locale rules alone, without the rest of `astra-plugin check`.
    Check,

    /// Which `$keys` in `plugin.toml` are absent from `locales/en.json`.
    Extract,

    /// Walk `[config] schema` locally and print every string, marking which
    /// are `$` references and which are hardcoded literals.
    ///
    /// This is the half `locale pseudo` structurally cannot reach: `qps` is
    /// not a language `Settings::validate` accepts, so the daemon can never be
    /// asked for a `qps` config schema.
    Render {
        /// The language to render as. Falls back to English per key.
        #[arg(long, default_value = "en")]
        lang: String,
    },

    /// Write `locales/qps.json` — every English string, bracketed and padded.
    ///
    /// Run the plugin against it and anything still in plain English is a
    /// string that never reached a locale file. `astra-plugin build` refuses a
    /// bundle carrying it.
    Pseudo,
}

#[tokio::main]
async fn main() -> ExitCode {
    // Before clap: clap's "unexpected value '…'" and publish's "Invalid path:
    // …" both print the argument back, and an agent key typed into argv must
    // not be printed a second time. Exit 2, a bad command line.
    if agent_key::argv_holds_key(std::env::args_os().skip(1)) {
        eprintln!("Error: {}", agent_key::KEY_IN_ARGV);
        return ExitCode::from(2);
    }
    let cli = Cli::parse();
    output::set_json(cli.json);
    init_tracing();

    match dispatch(cli).await {
        Ok(verdict) => ExitCode::from(verdict.code() as u8),
        Err(e) => {
            // Never on stdout: in --json mode stdout carries the document and
            // nothing else, and a caller piping us must not have to strip
            // diagnostics out of it.
            eprintln!("Error: {e:#}");
            ExitCode::from(output::code_for(&e) as u8)
        }
    }
}

/// Install a `tracing` subscriber so `RUST_LOG` does something.
///
/// Default `warn`: this CLI's user-facing output is `println!`, and turning
/// dependency logs on by default would bury it. To stderr for the same reason
/// `--json` exists — a trace line on stdout corrupts the document.
fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .finish()
        .with(tracing_subscriber::filter::filter_fn(|meta| {
            !hides_secrets(meta.target(), *meta.level())
        }))
        .try_init();
}

/// The HTTP stack's DEBUG and TRACE events, which no `RUST_LOG` turns on.
///
/// `ureq_proto` at TRACE prints every byte it writes and reads, 16 to a row,
/// ASCII beside the hex — the agent key in the exchange's form body, the
/// access token in the `Authorization` header. ID-78 forbids the key in a log,
/// and a `RUST_LOG=trace` a user pastes into a bug report is a log. A
/// directive in `RUST_LOG` cannot re-enable them: this filter sits beside the
/// env filter, and both must say yes.
fn hides_secrets(target: &str, level: tracing::Level) -> bool {
    let wire = ["ureq", "ureq_proto", "rustls"]
        .iter()
        .any(|c| target == *c || target.starts_with(&format!("{c}::")));
    wire && level > tracing::Level::INFO
}

async fn dispatch(cli: Cli) -> Result<Verdict> {
    tracing::debug!(
        version = env!("CARGO_PKG_VERSION"),
        json = cli.json,
        command = cli.command.name(),
        "astra-plugin starting"
    );
    match cli.command {
        Commands::New {
            name,
            lang,
            template,
            ui,
            capabilities,
            output,
        } => {
            let out_dir = output.unwrap_or_else(|| name.clone());
            commands::create::run(commands::create::NewOptions {
                name: &name,
                lang: &lang,
                template: &template,
                ui: &ui,
                capabilities: capabilities.as_deref(),
                out_dir: &out_dir,
            })
        }
        Commands::Dev {
            path,
            daemon_addr,
            standalone,
        } => {
            // `--json` promises one document per run, and `dev` is a loop that
            // does not finish — it would have to emit fragments, which is a
            // different contract wearing the same flag. Refusing is the honest
            // answer; `astra-plugin check --json` and `astra-plugin test --json`
            // are the machine-readable halves of what `dev` does.
            if cli.json {
                anyhow::bail!(
                    "`dev --json` is not a thing: --json prints one document and `dev` never \
                     finishes. Use `astra-plugin check --json` and `astra-plugin test --json`, \
                     or `astra-plugin logs --json` for a snapshot of the output."
                );
            }
            commands::dev::run(&path, daemon_addr.as_deref(), standalone).await?;
            Ok(Verdict::Pass)
        }
        Commands::Build {
            path,
            output,
            target,
            reproducible,
            no_sign,
            all_targets,
        } => {
            let target = target.as_deref().map(bundle::Target::parse).transpose()?;
            let opts = commands::build::BuildOptions {
                path: &path,
                output: output.as_deref(),
                target,
                reproducible,
                no_sign,
            };
            if all_targets {
                commands::build::run_all_targets(opts)?;
            } else {
                commands::build::run(opts)?;
            }
            output::emit("build", &Verdict::Pass, serde_json::json!({ "path": path }));
            Ok(Verdict::Pass)
        }
        Commands::Sign { file, key } => {
            commands::sign::run(commands::sign::SignOptions {
                file: &file,
                key: key.as_deref(),
            })?;
            output::emit(
                "sign",
                &Verdict::Pass,
                serde_json::json!({
                    "file": file,
                    "what_this_does_not_mean": commands::sign::what_this_does_not_mean(),
                }),
            );
            Ok(Verdict::Pass)
        }
        Commands::Verify { file } => match commands::verify::run(&file, cli.json) {
            Ok(()) => Ok(Verdict::Pass),
            // A file that is there and does not verify is the bundle being
            // wrong — exit 1. A file that is not there is the CLI being unable
            // to answer — exit 2. Every release workflow branches on this.
            //
            // `Rejected` is the OUTER error and the original is folded into
            // its message, not the other way round: `err.context(Rejected)`
            // attaches Rejected as a context *object*, which `anyhow`'s
            // `chain()` does not yield, so the classification would be
            // invisible to `code_for`.
            Err(e) if std::path::Path::new(&file).is_file() => Err(output::Rejected::err(format!(
                "the bundle did not verify: {e:#}"
            ))),
            Err(e) => Err(e),
        },
        Commands::Test {
            path,
            no_build,
            report,
        } => {
            commands::test::run(commands::test::TestOptions {
                path: &path,
                no_build,
                report: report.as_deref(),
            })
            .await
        }
        Commands::Doctor { path, daemon_addr } => {
            commands::doctor::run(commands::doctor::DoctorOptions {
                path: &path,
                daemon_addr: daemon_addr.as_deref(),
            })
            .await
        }
        Commands::Logs {
            plugin_id,
            path,
            daemon_addr,
            lines,
            follow,
        } => {
            commands::logs::run(commands::logs::LogsOptions {
                plugin_id: plugin_id.as_deref(),
                path: &path,
                daemon_addr: daemon_addr.as_deref(),
                lines,
                follow,
            })
            .await
        }
        Commands::Check {
            path,
            strict,
            fix,
            resolve_pin,
            tag,
        } => commands::validate::run_full(commands::validate::CheckOptions {
            path: &path,
            strict,
            fix,
            resolve_pin,
            tag: tag.as_deref(),
            // The command an author runs before they publish, so it is the one
            // that answers for the registry's rules while a rename is free.
            gate: commands::validate::Gate::Check,
            emit: true,
        }),
        Commands::InitCi {
            path,
            workflow_ref,
            linux_packages,
            offline,
            reusable,
            binding,
            agent_key,
        } => {
            let minted = commands::init_ci::run(commands::init_ci::InitCiOptions {
                path: &path,
                workflow_ref: workflow_ref.as_deref(),
                linux_packages: linux_packages.as_deref(),
                offline,
                binding: binding.as_deref(),
                agent_key,
                reusable,
            })?;
            let mut doc = serde_json::json!({
                "path": path,
                "binding": binding.is_some() || minted.is_some(),
            });
            if let Some(minted) = minted {
                doc["minted"] = serde_json::Value::Object(minted);
            }
            output::emit("init-ci", &Verdict::Pass, doc);
            Ok(Verdict::Pass)
        }
        Commands::Version {
            version,
            path,
            allow_downgrade,
        } => {
            commands::version::run(commands::version::VersionOptions {
                path: &path,
                version: &version,
                allow_downgrade,
            })?;
            output::emit(
                "version",
                &Verdict::Pass,
                serde_json::json!({ "path": path, "version": version }),
            );
            Ok(Verdict::Pass)
        }
        Commands::Publish {
            path,
            dry_run,
            notify,
            repo,
            tag,
            print_url,
            yes,
            no_wait,
            timeout,
            agent_key,
        } => {
            let done = commands::publish::run(commands::publish::PublishOptions {
                path: &path,
                repo: repo.as_deref(),
                tag: tag.as_deref(),
                dry_run,
                notify,
                print_url,
                agent_key,
                yes,
                no_wait,
                timeout: std::time::Duration::from_secs(timeout.saturating_mul(60)),
            })?;
            let mut doc = serde_json::json!({ "path": path, "dry_run": dry_run, "url": done.url });
            if let Some((tag, released)) = done.release {
                doc["tag"] = tag.into();
                doc["commit"] = released.commit.into();
                doc["pushed_tag"] = released.pushed.into();
                doc["release_url"] = released.release_url.into();
                doc["failed_workflow_url"] = released.failed_run.into();
            }
            if let Some(answer) = done.submission {
                // The service's answer, member for member, beside the three
                // keys every document carries and the ones above — which win.
                let obj = doc.as_object_mut().expect("a json! object");
                for (k, v) in answer {
                    if !matches!(
                        k.as_str(),
                        "command"
                            | "ok"
                            | "exit_code"
                            | "path"
                            | "dry_run"
                            | "url"
                            | "tag"
                            | "commit"
                            | "pushed_tag"
                            | "release_url"
                            | "failed_workflow_url"
                    ) {
                        obj.entry(k).or_insert(v);
                    }
                }
            }
            output::emit("publish", &Verdict::Pass, doc);
            Ok(Verdict::Pass)
        }
        Commands::Keygen { force } => {
            commands::keygen::run(force)?;
            output::emit("keygen", &Verdict::Pass, serde_json::json!({}));
            Ok(Verdict::Pass)
        }
        Commands::Locale { command, path } => {
            use commands::locale::Sub;
            let sub = match command {
                LocaleCommands::Ls => Sub::Ls,
                LocaleCommands::Add { code, prune } => Sub::Add { code, prune },
                LocaleCommands::Sync { accept } => Sub::Sync { accept },
                LocaleCommands::Check => Sub::Check,
                LocaleCommands::Extract => Sub::Extract,
                LocaleCommands::Render { lang } => Sub::Render { lang },
                LocaleCommands::Pseudo => Sub::Pseudo,
            };
            commands::locale::run(&path, sub)
        }
    }
}
