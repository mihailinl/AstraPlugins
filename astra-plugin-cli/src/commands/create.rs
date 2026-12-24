//! `astra-plugin new` — scaffold a plugin project.
//!
//! # Templates
//!
//! A template is a *named starting point*, and what it names is a capability
//! set plus the example code for it. That indirection is the point:
//! `--capabilities ui_contributions,dom_access` requires knowing the daemon's
//! vocabulary before writing a line, and the vocabulary is not the question an
//! author has. The question is "I want to add a tool" / "I am writing a speech
//! engine", and `--template tool` / `--template stt` are those sentences.
//!
//! `--capabilities` still works and still wins, because the templates are a
//! shortcut and not a cage.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::output::Verdict;
use crate::templates;
use crate::{hprintln, output};

/// The template names, in the order `--help` should list them.
///
/// `clap` validates against this, so a typo is refused with the list rather
/// than silently scaffolding the default.
pub const TEMPLATE_NAMES: [&str; 11] = [
    "tool",
    "tts",
    "stt",
    "stt-streaming",
    "ai-provider",
    "ui",
    "desktop-widget",
    "native-widget",
    "action-trigger",
    "client",
    "blank",
];

/// What each template asks the generators for.
///
/// `stt-streaming` is `stt` plus a marker the code generators read: same
/// manifest capability (there is only one STT capability), different example —
/// `stt_transcribe_stream` rather than `stt_transcribe`. Which one an author
/// starts from decides whether their plugin can emit partial results at all,
/// and retrofitting the streaming hook onto a finished unary one is the change
/// people get subtly wrong.
///
/// The marker is filtered out before the manifest is written; see
/// [`manifest_capabilities`].
const TEMPLATE_CAPABILITIES: &[(&str, &[&str])] = &[
    ("tool", &["tools"]),
    ("tts", &["tts"]),
    ("stt", &["stt"]),
    ("stt-streaming", &["stt", STREAMING_MARKER]),
    ("ai-provider", &["ai_provider"]),
    ("ui", &["ui_contributions"]),
    (
        "desktop-widget",
        &["ui_contributions", DESKTOP_WIDGET_MARKER],
    ),
    ("native-widget", &["native_widgets"]),
    ("action-trigger", &["actions", "triggers"]),
    ("client", &["client", "event_handlers"]),
    ("blank", &[]),
];

/// Not a capability — a instruction to the code generators. Never written to a
/// manifest.
pub const STREAMING_MARKER: &str = "stt_streaming";
pub const DESKTOP_WIDGET_MARKER: &str = "desktop_widget";

pub struct NewOptions<'a> {
    pub name: &'a str,
    pub lang: &'a str,
    pub template: &'a str,
    pub ui: &'a str,
    /// Overrides the template's capability set when present.
    pub capabilities: Option<&'a str>,
    pub out_dir: &'a str,
}

pub fn run(opts: NewOptions<'_>) -> Result<Verdict> {
    let name = opts.name;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        anyhow::bail!("Plugin name must be lowercase alphanumeric with hyphens");
    }

    let lang = opts.lang.to_lowercase();
    if !["rust", "python", "py", "typescript", "ts"].contains(&lang.as_str()) {
        anyhow::bail!("Supported languages: rust, python (py), typescript (ts)");
    }

    // `--capabilities` beats `--template`; a template with no capability
    // (`blank`) is a real answer and not an empty override.
    let owned: Vec<String>;
    let caps: Vec<&str> = match opts.capabilities {
        Some(list) => {
            owned = list
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            owned.iter().map(String::as_str).collect()
        }
        None => template_capabilities(opts.template)?.to_vec(),
    };

    // Markers belong to a built-in template, never to an author capability list.
    let checked_caps = if opts.capabilities.is_some() {
        caps.clone()
    } else {
        manifest_capabilities(&caps)
    };
    for cap in checked_caps {
        super::validate::check_capability_name(cap)?;
    }

    let out_path = Path::new(opts.out_dir);
    if out_path.exists() {
        anyhow::bail!("Directory '{}' already exists", opts.out_dir);
    }

    fs::create_dir_all(out_path)
        .with_context(|| format!("Failed to create directory '{}'", opts.out_dir))?;

    let manifest_caps = manifest_capabilities(&caps);
    if !["vanilla", "react"].contains(&opts.ui) {
        anyhow::bail!("Supported frontends: vanilla, react");
    }
    // The full list, markers included: the label floor depends on whether the
    // frame is the page or a desktop widget. The manifest writes no marker.
    let mut manifest = templates::generate_manifest(name, &lang, &caps);
    if manifest_caps.contains(&"ui_contributions") {
        let floor = templates::ui::minimum_version();
        if manifest
            .lines()
            .any(|line| line.starts_with("min_astra_version ="))
        {
            // The label floor's comment above this line says to delete it if
            // the keys go; the UI Kit floor that replaces it must not go with
            // them, so it says so.
            manifest = manifest
                .lines()
                .map(|line| {
                    if line.starts_with("min_astra_version =") {
                        format!(
                            "# The UI Kit this plugin's frame loads needs Astra {floor}, so the line\n\
                             # stays, at that value, even if the keys go.\n\
                             min_astra_version = \"{floor}\""
                        )
                    } else {
                        line.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
        } else {
            manifest = manifest.replacen(
                "[plugin]",
                &format!("[plugin]\nmin_astra_version = \"{floor}\""),
                1,
            );
        }
        templates::ui::generate(out_path, opts.ui)?;
        if caps.contains(&DESKTOP_WIDGET_MARKER) {
            templates::desktop_widget::generate_frontend(out_path, opts.ui)?;
        }
    }
    fs::write(out_path.join("plugin.toml"), manifest)?;

    // No proto is scaffolded: the SDKs own the protocol and ship their own
    // generated stubs. A copy in the author's project could only ever drift.

    // The generators see the marker; the manifest never does.
    match lang.as_str() {
        "rust" => generate_rust_project(out_path, name, &caps)?,
        "python" | "py" => generate_python_project(out_path, name, &caps)?,
        "typescript" | "ts" => generate_typescript_project(out_path, name, &caps)?,
        _ => unreachable!(),
    }

    let mut readme = templates::generate_readme(name, &lang, &manifest_caps);
    if manifest_caps.contains(&"ui_contributions") {
        readme.push_str("\n## UI Kit\n\nThe served files live in ui/. Vanilla calls astra.loadUi({apiVersion: 1}), h and mount. React uses the local @astra/plugin-ui authoring package; run bun install --frozen-lockfile in frontend/ before astra-plugin build or dev. The frontend is independent of the backend language. Do not bundle another React runtime.\n");
    }
    if caps.contains(&DESKTOP_WIDGET_MARKER) {
        readme.push_str("\n## Desktop widget\n\nThis template needs the unreleased desktop-widget runtime and matching SDK checkout. The version floor will be set when that runtime ships. Add this widget twice from Home to see independent instance settings and counts. Choose Compact or List; open its popover, Details and custom settings. The host also renders the title/color/limit fields. Save applies the settings draft and Cancel discards it. All views share one HTML entrypoint and use astra.widget context. Preview is read-only. Overlay widgets are separate.\n");
    }
    fs::write(out_path.join("README.md"), readme)?;

    // Both of these are the plugin's face in the store, and `astra-plugin
    // build` has always packed them when it found them. Scaffolding the icon
    // rather than mentioning it in the docs is the whole point: a file that
    // exists gets replaced, a file that has to be created from nothing does not.
    let icon = templates::generate_icon(name);
    fs::write(out_path.join("icon.svg"), icon)?;

    let gitignore = templates::generate_gitignore(&lang);
    fs::write(out_path.join(".gitignore"), gitignore)?;

    // The store card's text, and the plugin's own strings. Same argument as the
    // icon above: a `locales/` directory that exists gets edited, and one an
    // author has to learn about from a document does not — which is how a
    // listing reaches the catalogue in a language nobody asked about.
    //
    // The lock goes at the ROOT and not inside `locales/`: every top-level
    // `*.json` in there is loaded as a locale keyed on its stem, so
    // `locales/locales.lock.json` would become a phantom locale named
    // `locales.lock`.
    let (en, lock) = templates::generate_locales(name, &caps);
    fs::create_dir_all(out_path.join("locales"))?;
    fs::write(out_path.join("locales").join("en.json"), en)?;
    fs::write(out_path.join(super::locale::LOCK_FILE), lock)?;

    hprintln!("Created plugin project '{name}' at {}/", opts.out_dir);
    hprintln!("Language: {lang}");
    hprintln!("Template: {}", opts.template);
    hprintln!(
        "Capabilities: {}",
        if manifest_caps.is_empty() {
            "none".to_string()
        } else {
            manifest_caps.join(", ")
        }
    );
    hprintln!("Locales: locales/en.json — your store card's text and your plugin's strings.");
    hprintln!("         `astra-plugin locale add ru` to translate it.");
    hprintln!();
    hprintln!("Next steps:");
    hprintln!("  cd {}", opts.out_dir);
    match lang.as_str() {
        // --release, because that is where entry.command points.
        "rust" => hprintln!("  cargo build --release"),
        "python" | "py" => hprintln!("  pip install -r requirements.txt"),
        "typescript" | "ts" => hprintln!(
            "  {} install",
            if crate::toolchain::exists("bun") {
                "bun"
            } else {
                "npm"
            }
        ),
        _ => {}
    }
    if manifest_caps.contains(&"ui_contributions") && opts.ui == "react" {
        hprintln!("  cd frontend && bun install --frozen-lockfile && cd ..");
    }
    hprintln!("  astra-plugin test .");
    hprintln!("  astra-plugin dev .");

    output::emit(
        "new",
        &Verdict::Pass,
        serde_json::json!({
            "name": name,
            "path": opts.out_dir,
            "language": lang,
            "template": opts.template,
            "ui": opts.ui,
            "capabilities": manifest_caps,
        }),
    );
    Ok(Verdict::Pass)
}

/// The capability list a template implies, marker included.
fn template_capabilities(template: &str) -> Result<&'static [&'static str]> {
    TEMPLATE_CAPABILITIES
        .iter()
        .find(|(name, _)| *name == template)
        .map(|(_, caps)| *caps)
        .with_context(|| {
            format!(
                "Unknown template '{template}'. Available: {}",
                TEMPLATE_NAMES.join(", ")
            )
        })
}

/// The same list with the code-generator markers removed — what may be written
/// to `plugin.toml`.
pub(crate) fn manifest_capabilities<'a>(caps: &[&'a str]) -> Vec<&'a str> {
    caps.iter()
        .copied()
        .filter(|c| !c.is_empty() && *c != STREAMING_MARKER && *c != DESKTOP_WIDGET_MARKER)
        .collect()
}

fn generate_rust_project(out_path: &Path, name: &str, capabilities: &[&str]) -> Result<()> {
    let src_dir = out_path.join("src");
    fs::create_dir_all(&src_dir)?;

    let cargo_toml = templates::rust::generate_cargo_toml(name);
    fs::write(out_path.join("Cargo.toml"), cargo_toml)?;

    let main_rs = templates::rust::generate_main_rs(name, capabilities);
    fs::write(src_dir.join("main.rs"), main_rs)?;

    Ok(())
}

fn generate_python_project(out_path: &Path, name: &str, capabilities: &[&str]) -> Result<()> {
    let src_dir = out_path.join("src");
    fs::create_dir_all(&src_dir)?;

    let plugin_py = templates::python::generate_plugin_py(name, capabilities);
    fs::write(src_dir.join("plugin.py"), plugin_py)?;

    let requirements = templates::python::generate_requirements();
    fs::write(out_path.join("requirements.txt"), requirements)?;

    let pyproject = templates::python::generate_pyproject(name);
    fs::write(out_path.join("pyproject.toml"), pyproject)?;

    // §5.6: every template ships one passing test. Level 1, through the real
    // capability servicer, so a declared-but-unrouted tool fails here.
    let tests_dir = out_path.join("tests");
    fs::create_dir_all(&tests_dir)?;
    fs::write(
        tests_dir.join("test_plugin.py"),
        templates::python::generate_test_py(name, capabilities),
    )?;

    Ok(())
}

fn generate_typescript_project(out_path: &Path, name: &str, capabilities: &[&str]) -> Result<()> {
    let src_dir = out_path.join("src");
    fs::create_dir_all(&src_dir)?;

    let index_ts = templates::typescript::generate_index_ts(name, capabilities);
    fs::write(src_dir.join("index.ts"), index_ts)?;

    let package_json = templates::typescript::generate_package_json(name);
    fs::write(out_path.join("package.json"), package_json)?;

    let tsconfig = templates::typescript::generate_tsconfig();
    fs::write(out_path.join("tsconfig.json"), tsconfig)?;

    // The scaffold's `test` script globs `test/*.test.mjs`. Without this file it
    // matches nothing, and `node --test` reports `pass 0, fail 0` and exits 0 —
    // a green check that asserts nothing, which is worse than no check at all.
    let test_dir = out_path.join("test");
    fs::create_dir_all(&test_dir)?;
    fs::write(
        test_dir.join("plugin.test.mjs"),
        templates::typescript::generate_test_ts(name, capabilities),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_bridge_in_head(dir: &Path) {
        let html = fs::read_to_string(dir.join("ui/index.html")).unwrap();
        let head = html.find("<head>").expect("explicit head");
        let bridge = html
            .find("<script src=\"http://astra-plugin.localhost/bridge/astra-bridge.js\"")
            .expect("bridge script");
        let first_script = html.find("<script").expect("first script");
        let end_head = html.find("</head>").expect("closed head");
        let body = html.find("<body>").expect("body");
        assert_eq!(
            bridge, first_script,
            "bridge initializes before other scripts"
        );
        assert!(head < bridge && bridge < end_head && end_head < body);
    }
    #[test]
    fn all_backend_frontend_scaffolds_have_real_ui_assets_and_kit_floor() {
        for backend in ["rust", "python", "typescript"] {
            for frontend in ["vanilla", "react"] {
                let dir = std::env::temp_dir().join(format!(
                    "astra-kit-{}-{}-{}",
                    std::process::id(),
                    backend,
                    frontend
                ));
                let _ = fs::remove_dir_all(&dir);
                run(NewOptions {
                    name: "kit-demo",
                    lang: backend,
                    template: "ui",
                    ui: frontend,
                    capabilities: None,
                    out_dir: dir.to_str().unwrap(),
                })
                .unwrap();
                let manifest_text = fs::read_to_string(dir.join("plugin.toml")).unwrap();
                let manifest: toml::Value = toml::from_str(&manifest_text).unwrap();
                assert_eq!(
                    manifest["plugin"]["min_astra_version"].as_str().unwrap(),
                    templates::ui::minimum_version()
                );
                // The page label is a key, so the label floor's "delete this
                // line" sits above the UI Kit floor — which says to keep it.
                let en = fs::read_to_string(dir.join("locales/en.json")).unwrap();
                assert!(en.contains("\"ui.main.label\""), "{en}");
                assert!(
                    manifest_text.contains("The UI Kit this plugin's frame loads needs Astra"),
                    "{manifest_text}"
                );
                if backend == "typescript" {
                    // N13 notes any TypeScript source naming `locales/` beside
                    // an `import`; a fresh scaffold must not earn that note.
                    let ts = fs::read_to_string(dir.join("src/index.ts")).unwrap();
                    assert!(!ts.contains("locales/"), "{ts}");
                }
                assert!(dir.join("ui/index.html").is_file());
                assert_bridge_in_head(&dir);
                if frontend == "react" {
                    assert!(dir.join("frontend/bun.lock").is_file());
                    assert!(
                        dir.join("frontend/vendor/astra-plugin-ui/index.d.ts")
                            .is_file()
                    );
                } else {
                    assert!(!dir.join("frontend/package.json").exists());
                }
                fs::remove_dir_all(dir).unwrap();
            }
        }
    }

    #[test]
    fn the_internal_widget_marker_is_refused_as_an_author_capability() {
        let dir = std::env::temp_dir().join(format!("astra-widget-marker-{}", std::process::id()));
        let result = run(NewOptions {
            name: "widget-demo",
            lang: "rust",
            template: "blank",
            ui: "vanilla",
            capabilities: Some(DESKTOP_WIDGET_MARKER),
            out_dir: dir.to_str().unwrap(),
        });
        assert!(
            result.is_err(),
            "an internal marker is not a public capability"
        );
        assert!(
            !dir.exists(),
            "invalid author input must be refused before creating a project"
        );
    }

    #[test]
    fn desktop_widget_scaffolds_are_typed_and_request_only_the_existing_capability() {
        for backend in ["rust", "python", "typescript"] {
            for frontend in ["vanilla", "react"] {
                let dir = std::env::temp_dir().join(format!(
                    "astra-widget-{}-{}-{}",
                    std::process::id(),
                    backend,
                    frontend
                ));
                let _ = fs::remove_dir_all(&dir);
                run(NewOptions {
                    name: "widget-demo",
                    lang: backend,
                    template: "desktop-widget",
                    ui: frontend,
                    capabilities: None,
                    out_dir: dir.to_str().unwrap(),
                })
                .unwrap();
                let manifest_text = fs::read_to_string(dir.join("plugin.toml")).unwrap();
                // The widget's labels are literal, so its manifest must not
                // claim `$keys` — which it would if the marker were stripped
                // before `generate_manifest` sees it.
                assert!(
                    !manifest_text.contains("`$keys`"),
                    "{backend}/{frontend}:\n{manifest_text}"
                );
                let en = fs::read_to_string(dir.join("locales/en.json")).unwrap();
                assert!(!en.contains("ui.main.label"), "{en}");
                let manifest: toml::Value = toml::from_str(&manifest_text).unwrap();
                let caps = manifest["capabilities"].as_table().unwrap();
                assert_eq!(caps.len(), 1);
                assert_eq!(caps["ui_contributions"].as_bool(), Some(true));
                assert!(
                    !manifest["permissions"]
                        .as_table()
                        .unwrap()
                        .contains_key("dom_access")
                );
                let source = fs::read_to_string(dir.join(match backend {
                    "rust" => "src/main.rs",
                    "python" => "src/plugin.py",
                    _ => "src/index.ts",
                }))
                .unwrap();
                assert!(
                    source.contains("counter")
                        && source.contains("compact")
                        && source.contains("settings")
                );
                assert!(
                    !source.contains("UiContrib.page(")
                        && !source.contains("UiContribution::page(")
                        && !source.contains("@ui_page(")
                );
                let ui = fs::read_to_string(dir.join(if frontend == "react" {
                    "frontend/App.tsx"
                } else {
                    "ui/main.js"
                }))
                .unwrap();
                assert!(ui.contains("astra.widget.getContext") && ui.contains("context.preview"));
                assert_bridge_in_head(&dir);
                fs::remove_dir_all(dir).unwrap();
            }
        }
    }

    /// **No scaffold writes `kind` or `requires`.** Both are reserved top-level
    /// keys (contract 3.14.0) that every reader refuses unless they are absent,
    /// `"plugin"` or empty; a scaffold that wrote one would start every new
    /// plugin one edit away from being refused as a different kind of item.
    /// Asked of the raw TOML and of the daemon's own `from_str`, for every
    /// template in every language — `generate_manifest` is the one writer.
    #[test]
    fn no_scaffold_writes_a_reserved_top_level_key() {
        for (template, caps) in TEMPLATE_CAPABILITIES {
            let caps = manifest_capabilities(caps);
            for lang in ["rust", "python", "typescript"] {
                let text = crate::templates::generate_manifest("demo", lang, &caps);
                let raw: toml::Table = text.parse().expect("the scaffold is TOML");
                for key in ["kind", "requires"] {
                    assert!(
                        !raw.contains_key(key),
                        "--template {template} --lang {lang} writes the reserved `{key}`:\n{text}"
                    );
                }
                let parsed = astra_plugin_manifest::PluginManifest::from_str(&text)
                    .unwrap_or_else(|e| panic!("--template {template} --lang {lang}: {e:#}"));
                assert!(parsed.kind.is_none() && parsed.requires.is_none());
            }
        }
    }

    #[test]
    fn every_named_template_has_a_capability_set() {
        for name in TEMPLATE_NAMES {
            assert!(
                template_capabilities(name).is_ok(),
                "`--template {name}` is offered in --help and maps to nothing"
            );
        }
        assert_eq!(
            TEMPLATE_CAPABILITIES.len(),
            TEMPLATE_NAMES.len(),
            "a capability set exists for a template --help does not offer"
        );
    }

    /// The scaffold's `locales/en.json` declares `msg.done.*` exactly when the
    /// scaffold's SOURCE resolves it.
    ///
    /// They arrived separately and disagreed for every template: `en.json`
    /// always carried the two plural rows and no generated source in any
    /// language referenced them, so an author's first locale file held two keys
    /// they could not trace to anything. Two files, one fact, and the fact is
    /// "does this scaffold use the runtime plane".
    #[test]
    fn the_seeded_keys_are_the_ones_the_generated_source_resolves() {
        const KEY: &str = "msg.done";

        // A floor before the comparison: this walks a table, and a table that
        // stops yielding templates would pass this test in silence.
        assert!(
            TEMPLATE_CAPABILITIES.len() >= 8,
            "{} template(s) — this walk is looking at the wrong table",
            TEMPLATE_CAPABILITIES.len()
        );

        let mut with_runtime = 0usize;
        for (template, caps) in TEMPLATE_CAPABILITIES {
            let caps = caps.to_vec();
            let (en, _) = crate::templates::generate_locales("demo", &caps);
            let seeded = en.contains(KEY);
            if seeded {
                with_runtime += 1;
            }
            for (language, source) in [
                (
                    "rust",
                    crate::templates::rust::generate_main_rs("demo", &caps),
                ),
                (
                    "python",
                    crate::templates::python::generate_plugin_py("demo", &caps),
                ),
                (
                    "typescript",
                    crate::templates::typescript::generate_index_ts("demo", &caps),
                ),
            ] {
                assert_eq!(
                    source.contains(KEY),
                    seeded,
                    "--template {template} --lang {language}: locales/en.json {} `{KEY}` and \
                     the generated source {} it. One of the two was written without the other.",
                    if seeded { "declares" } else { "omits" },
                    if source.contains(KEY) {
                        "resolves"
                    } else {
                        "never mentions"
                    }
                );
            }
        }
        assert!(
            with_runtime > 0,
            "no template seeds the runtime plane at all — either the predicate stopped saying \
             yes to anything, or this walk stopped reading en.json"
        );
    }

    /// The same coupling for the DECLARED plane, which has a third half: a
    /// `$key` in the generated source is resolved by the daemon, so the
    /// manifest must also carry the `min_astra_version` that says which daemon.
    ///
    /// All three have to move together. A key with no source is a key an author
    /// cannot trace; a source with no key renders as its own name; and either
    /// without the floor installs happily on an older Astra and shows the user
    /// `$action.do_something.label` in the command editor.
    ///
    /// The manifest is generated from the same list `run` hands it — markers
    /// included — because whether a frame carries `ui.main.label` depends on
    /// whether it is the page or a desktop widget, and only the marker says so.
    #[test]
    fn a_scaffold_that_declares_keys_also_names_the_daemon_that_resolves_them() {
        const KEYS: [&str; 3] = [
            "action.do_something.label",
            "trigger.something_happened.label",
            // The one left out first time round, because searching the
            // generated Python for `contribution` finds nothing: `@ui_page` is
            // a class decorator, and it IS the contribution.
            "ui.main.label",
        ];

        let mut with_keys = 0usize;
        let mut seeded_by = [0usize; KEYS.len()];
        for (template, caps) in TEMPLATE_CAPABILITIES {
            let caps = caps.to_vec();
            let (en, _) = crate::templates::generate_locales("demo", &caps);
            let manifest = crate::templates::generate_manifest("demo", "rust", &caps);

            for (i, key) in KEYS.into_iter().enumerate() {
                let seeded = en.contains(key);
                if seeded {
                    seeded_by[i] += 1;
                }
                for (language, source) in [
                    (
                        "rust",
                        crate::templates::rust::generate_main_rs("demo", &caps),
                    ),
                    (
                        "python",
                        crate::templates::python::generate_plugin_py("demo", &caps),
                    ),
                    (
                        "typescript",
                        crate::templates::typescript::generate_index_ts("demo", &caps),
                    ),
                ] {
                    assert_eq!(
                        source.contains(key),
                        seeded,
                        "--template {template} --lang {language}: locales/en.json {} `{key}` \
                         and the generated source {} it",
                        if seeded { "declares" } else { "omits" },
                        if source.contains(key) {
                            "resolves"
                        } else {
                            "never mentions"
                        }
                    );
                }
            }

            let any = KEYS.iter().any(|k| en.contains(k));
            if any {
                with_keys += 1;
            }
            assert_eq!(
                manifest.contains("min_astra_version"),
                any,
                "--template {template}: the scaffold {} a `$key` the daemon resolves and its \
                 manifest {} a min_astra_version",
                if any { "declares" } else { "declares no" },
                if manifest.contains("min_astra_version") {
                    "carries"
                } else {
                    "omits"
                }
            );
        }
        assert!(
            with_keys > 0,
            "no template seeds the declared plane — either the predicate stopped saying yes \
             to anything, or this walk stopped reading en.json"
        );
        // Per key, or a predicate that stopped saying yes for ONE of them (the
        // page, say) would leave this test comparing nothing with nothing.
        for (key, n) in KEYS.iter().zip(seeded_by) {
            assert!(n > 0, "no template seeds `{key}`");
        }
    }

    #[test]
    fn every_template_capability_is_one_the_daemon_knows() {
        // The marker is the one exception, and it is filtered before it can
        // reach a manifest. Everything else has to be a real capability, or
        // `astra-plugin new --template x` scaffolds a manifest the daemon
        // refuses to parse.
        for (name, caps) in TEMPLATE_CAPABILITIES {
            for cap in manifest_capabilities(caps) {
                assert!(
                    crate::commands::validate::check_capability_name(cap).is_ok(),
                    "template `{name}` declares `{cap}`, which is not a capability"
                );
            }
        }
    }

    #[test]
    fn the_streaming_marker_never_reaches_a_manifest() {
        let caps = template_capabilities("stt-streaming").unwrap();
        assert!(caps.contains(&STREAMING_MARKER), "the generators need it");
        assert_eq!(
            manifest_capabilities(caps),
            vec!["stt"],
            "plugin.toml must see only real capabilities"
        );
    }

    #[test]
    fn blank_is_blank() {
        assert!(manifest_capabilities(template_capabilities("blank").unwrap()).is_empty());
    }

    #[test]
    fn an_unknown_template_names_the_alternatives() {
        let err = template_capabilities("webhook").unwrap_err().to_string();
        assert!(err.contains("stt-streaming"), "{err}");
    }

    /// A scratch directory, without pulling in `tempfile` for three tests.
    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("astra-new-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// §5.6: *every* `astra-plugin new` template contains one passing test.
    ///
    /// Rust carries its test inside `src/main.rs`; Python and TypeScript get a
    /// file each. The TypeScript scaffold is the reason this test is worth
    /// having: its `package.json` has always declared `"test": "node --test
    /// test/*.test.mjs"`, and for as long as no `test/` directory was written
    /// that glob matched nothing — `node --test` then reports `pass 0, fail 0`
    /// and exits 0. A green check asserting nothing is worse than no check.
    #[test]
    fn every_scaffold_ships_a_test_that_exercises_the_plugin() {
        let caps = vec!["tools"];

        let py = scratch("py");
        generate_python_project(&py, "gate-py", &caps).unwrap();
        let py_test = fs::read_to_string(py.join("tests/test_plugin.py")).unwrap();
        assert!(
            py_test.contains("def test_"),
            "no test function:\n{py_test}"
        );
        assert!(
            py_test.contains("Harness") && py_test.contains("call_tool(\"hello\""),
            "the Python test must drive the scaffolded tool through the harness:\n{py_test}"
        );
        // The class it imports has to be the class the scaffold defines.
        let py_src = fs::read_to_string(py.join("src/plugin.py")).unwrap();
        assert!(py_src.contains("class GatePy(Plugin):"), "{py_src}");
        assert!(
            py_test.contains("from src.plugin import GatePy"),
            "{py_test}"
        );
        let _ = fs::remove_dir_all(&py);

        let ts = scratch("ts");
        generate_typescript_project(&ts, "gate-ts", &caps).unwrap();
        let ts_test = fs::read_to_string(ts.join("test/plugin.test.mjs")).unwrap();
        assert!(ts_test.contains("test("), "no test:\n{ts_test}");
        assert!(
            ts_test.contains("Harness") && ts_test.contains("callTool(\"hello\""),
            "the TypeScript test must drive the scaffolded tool:\n{ts_test}"
        );
        // The glob in `package.json` has to match the file we just wrote.
        let pkg = fs::read_to_string(ts.join("package.json")).unwrap();
        assert!(pkg.contains("test/*.test.mjs"), "{pkg}");
        let _ = fs::remove_dir_all(&ts);

        let rs = scratch("rs");
        generate_rust_project(&rs, "gate-rs", &caps).unwrap();
        let rs_src = fs::read_to_string(rs.join("src/main.rs")).unwrap();
        assert!(rs_src.contains("#[cfg(test)]"), "{rs_src}");
        assert!(rs_src.contains("Harness::new"), "{rs_src}");
        let _ = fs::remove_dir_all(&rs);
    }

    /// No template may scaffold a required hook that refuses to answer.
    ///
    /// `astra-plugin test` is this project's own conformance suite, and a fresh
    /// scaffold has to pass it on the first run — otherwise the first red run an
    /// author ever sees is one they did not cause, which teaches them that red
    /// is normal. The TTS and STT templates used to `bail!`/`throw`/`raise` in
    /// exactly the hook their capability makes required, so
    /// `astra-plugin new --template tts && astra-plugin test .` failed out of
    /// the box in all three languages.
    #[test]
    fn no_template_scaffolds_a_hook_that_refuses_to_answer() {
        for (template, caps) in TEMPLATE_CAPABILITIES {
            let py = templates::python::generate_plugin_py("demo", caps);
            let ts = templates::typescript::generate_index_ts("demo", caps);
            let rs = templates::rust::generate_main_rs("demo", caps);

            for (lang, src) in [("python", &py), ("typescript", &ts), ("rust", &rs)] {
                for refusal in [
                    "NotImplementedError",
                    "not yet implemented",
                    "not implemented yet",
                ] {
                    assert!(
                        !src.contains(refusal),
                        "template `{template}` ({lang}) scaffolds a hook that refuses to \
                         answer ({refusal:?}); `astra-plugin test` fails on it out of the box"
                    );
                }
            }

            // A declared capability whose required hook is simply absent fails
            // the same way, as UNIMPLEMENTED. `ai_provider` is the one that got
            // missed: Python and TypeScript scaffolded an empty plugin for it.
            if caps.contains(&"ai_provider") {
                assert!(py.contains("ai_complete"), "python `{template}`:\n{py}");
                assert!(ts.contains("complete("), "typescript `{template}`:\n{ts}");
                assert!(rs.contains("ai_complete"), "rust `{template}`:\n{rs}");
            }
        }
    }

    /// `--capabilities web_search` must scaffold the hook in every language.
    ///
    /// There is no web-search template — the capability arrives through
    /// `--capabilities` — and a declared capability whose required hook is
    /// absent fails `astra-plugin test` as UNIMPLEMENTED. The scaffold answers
    /// with an in-band `not_configured` refusal, which is an answer.
    #[test]
    fn the_web_search_capability_scaffolds_its_hook() {
        let caps: &[&str] = &["web_search"];
        let py = templates::python::generate_plugin_py("demo", caps);
        assert!(py.contains("async def web_search(self, request)"), "{py}");
        assert!(py.contains("WebSearchErrorCode, WebSearchResponse"), "{py}");
        let ts = templates::typescript::generate_index_ts("demo", caps);
        assert!(ts.contains("webSearch: (_req) =>"), "{ts}");
        assert!(ts.contains("WebSearch }"), "{ts}");
        let rs = templates::rust::generate_main_rs("demo", caps);
        assert!(rs.contains("async fn web_search("), "{rs}");
        // The macro infers `web_search` from the hook, so the attribute stays
        // bare and the scaffold carries no stand-in tool.
        assert!(rs.contains("#[astra::plugin]\nimpl"), "{rs}");
        assert!(!rs.contains("async fn hello"), "{rs}");
    }

    /// `--capabilities image_provider` must scaffold its required hook in every
    /// language — answering with an in-band `not_configured` refusal, which is
    /// an answer, rather than UNIMPLEMENTED — and the optional model list,
    /// without which Astra never sends a picture to edit.
    #[test]
    fn the_image_provider_capability_scaffolds_its_hooks() {
        let caps: &[&str] = &["image_provider"];
        let py = templates::python::generate_plugin_py("demo", caps);
        assert!(
            py.contains("async def image_generate(self, request)"),
            "{py}"
        );
        assert!(py.contains("async def image_get_models(self)"), "{py}");
        assert!(
            py.contains("ImageErrorCode, ImageModelInfo, ImageModelList, ImageResponse"),
            "{py}"
        );
        let ts = templates::typescript::generate_index_ts("demo", caps);
        assert!(ts.contains("generate: (_req) =>"), "{ts}");
        assert!(ts.contains("ImageGeneration }"), "{ts}");
        let rs = templates::rust::generate_main_rs("demo", caps);
        assert!(rs.contains("async fn image_generate("), "{rs}");
        assert!(rs.contains("async fn image_models("), "{rs}");
        // The macro infers `image_provider` from the hook, so the attribute
        // stays bare and the scaffold carries no stand-in tool.
        assert!(rs.contains("#[astra::plugin]\nimpl"), "{rs}");
        assert!(!rs.contains("async fn hello"), "{rs}");
    }

    /// `--capabilities music_provider` must scaffold its required hook in every
    /// language, answering with an in-band refusal rather than UNIMPLEMENTED.
    #[test]
    fn the_music_provider_capability_scaffolds_its_hook() {
        let caps: &[&str] = &["music_provider"];
        let py = templates::python::generate_plugin_py("demo", caps);
        assert!(
            py.contains("async def music_control(self, request)"),
            "{py}"
        );
        assert!(py.contains("MusicErrorCode, MusicRefusal"), "{py}");
        let ts = templates::typescript::generate_index_ts("demo", caps);
        assert!(ts.contains("publisher: new MusicPublisher()"), "{ts}");
        assert!(ts.contains("MusicPublisher, MusicRefusal"), "{ts}");
        let rs = templates::rust::generate_main_rs("demo", caps);
        assert!(rs.contains("async fn music_control("), "{rs}");
        assert!(
            rs.contains("fn music_publisher(&self) -> Option<MusicPublisher>"),
            "{rs}"
        );
    }

    /// `--template stt-streaming` must scaffold the STREAMING hook.
    ///
    /// It is the only thing separating it from `--template stt`: both declare
    /// the same single `stt` capability, and the hook the author starts from is
    /// what decides whether their plugin can ever emit a partial result.
    #[test]
    fn the_streaming_template_scaffolds_the_streaming_hook() {
        let streaming = template_capabilities("stt-streaming").unwrap();
        let unary = template_capabilities("stt").unwrap();

        let py = templates::python::generate_plugin_py("demo", streaming);
        assert!(py.contains("async def stt_transcribe_stream"), "{py}");
        let ts = templates::typescript::generate_index_ts("demo", streaming);
        assert!(ts.contains("async *transcribeStream"), "{ts}");
        let rs = templates::rust::generate_main_rs("demo", streaming);
        assert!(rs.contains("stt_transcribe_stream"), "{rs}");

        // And `--template stt` must still scaffold the unary one, or the two
        // templates are the same template.
        let py = templates::python::generate_plugin_py("demo", unary);
        assert!(!py.contains("stt_transcribe_stream"), "{py}");
        let ts = templates::typescript::generate_index_ts("demo", unary);
        // The unary template MENTIONS `transcribeStream` in a comment pointing
        // at it; what it must not do is implement it.
        assert!(!ts.contains("async *transcribeStream"), "{ts}");
        assert!(ts.contains("transcribe: ("), "{ts}");
    }

    /// A scaffold must not warn about the SDK it was scaffolded with.
    ///
    /// The Python capability types are dataclasses now; a hook that returns a
    /// bare dict still works for one more minor and emits a
    /// `DeprecationWarning` naming the replacement. Emitting that on a freshly
    /// generated plugin's first daemon call teaches the author to ignore the
    /// warning, which is the opposite of what it is for.
    #[test]
    fn the_python_scaffold_uses_the_types_it_tells_authors_to_use() {
        for (template, caps) in TEMPLATE_CAPABILITIES {
            let caps = manifest_capabilities(caps);
            let src = templates::python::generate_plugin_py("demo", &caps);
            assert!(
                !src.contains("\"parameters_json\":"),
                "template `{template}` returns a raw tool dict; use `@tool`:\n{src}"
            );
            if caps.contains(&"tts") {
                assert!(
                    src.contains("VoiceInfo("),
                    "template `{template}` returns a raw voice dict:\n{src}"
                );
            }
        }
    }
}
