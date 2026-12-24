//! What an author should hear before publishing, that nothing refuses.
//!
//! Every finding here is a registry finding with `refusal: false`: `check`
//! and `publish --dry-run` print it, `dev` prints it as a note, `build` never
//! sees it, and `--strict` does not fail on it. None of them is a gate, so
//! each one is written to stay silent when it is not sure.
//!
//! * `N_README_REWRITTEN` — the catalogue keeps [`MAX_README_BYTES`] of
//!   `README.md` and cuts the rest, which nobody sees until a user does not.
//! * `W_README_NOT_ENGLISH`, `W_PERMISSION_REASON_NOT_ENGLISH`,
//!   `W_CONFIG_LABEL_NOT_ENGLISH` — text shown as written to every user. The
//!   registry's English gate covers the card (`plugin.description`,
//!   `commands::locale`'s E11) and nothing below it.
//! * `W_PERMISSION_LOOKS_UNUSED` — a permission every installer is shown and
//!   no line of the plugin asks for.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

use astra_plugin_manifest::{Permission, PluginManifest};
use serde_json::Value;

use crate::commands::locale::{is_latin_script, latin_fraction};

/// astra-registry's `MAX_README_BYTES` (`bot/lib/assets.mjs`), in UTF-8 bytes.
/// `tools/check-example-pages.py` (C41) reads this line, holds it against its
/// own copy and holds that one against the registry: keep the `N * M` shape.
pub const MAX_README_BYTES: usize = 16 * 1024;

/// (the registry-style code, the whole sentence).
pub type Finding = (&'static str, String);

pub fn findings(dir: &Path, m: &PluginManifest) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Ok(bytes) = fs::read(dir.join("README.md")) {
        check_readme(&String::from_utf8_lossy(&bytes), &mut out);
    }
    check_reasons(m, &mut out);
    check_config_labels(m, &mut out);
    check_unused_permissions(dir, m, &mut out);
    out
}

// ── the README ───────────────────────────────────────────────────────────────

fn check_readme(text: &str, out: &mut Vec<Finding>) {
    // The registry turns CRLF into LF before it measures, so a checkout on
    // Windows must not be told it is longer than the same file is on Linux.
    let text = text.replace("\r\n", "\n");
    if text.len() > MAX_README_BYTES {
        out.push((
            "N_README_REWRITTEN",
            format!(
                "N_README_REWRITTEN: README.md is {} bytes and the catalogue keeps \
                 {MAX_README_BYTES} (UTF-8 bytes, not characters). The end is cut at a line and \
                 replaced by a link to GitHub, so whoever reads the plugin's page in Astra does \
                 not see it. Move detail into a file beside README.md and link to it, and put \
                 what people must read first.",
                text.len()
            ),
        ));
    }
    if readme_has_no_english(&text) {
        out.push((
            "W_README_NOT_ENGLISH",
            "W_README_NOT_ENGLISH: README.md has no English paragraph. The catalogue shows this \
             one file to everyone, whatever language their Astra is set to. Write it in English; \
             other languages can follow below. This is a script check (60% Latin letters), not a \
             language detector, and the registry does not refuse over it."
                .to_string(),
        ));
    }
}

/// Fewer letters than this is a heading or a label, not evidence either way.
const PARAGRAPH_LETTERS: usize = 30;

/// True when the page's prose is mostly another script AND no paragraph of it
/// is Latin. The second half is what lets a bilingual page pass however the
/// two halves weigh.
fn readme_has_no_english(text: &str) -> bool {
    let mut paragraphs = vec![String::new()];
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(open) = fence {
            if trimmed.starts_with(open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) {
            fence = Some(open);
            continue;
        }
        if trimmed.is_empty() {
            paragraphs.push(String::new());
            continue;
        }
        let paragraph = paragraphs.last_mut().expect("never empty");
        // Code and addresses are Latin in every language.
        for (i, span) in line.split('`').enumerate() {
            if i % 2 == 0 {
                for word in span.split_whitespace().filter(|w| !w.contains("://")) {
                    paragraph.push_str(word);
                    paragraph.push(' ');
                }
            }
        }
    }
    let all = paragraphs.join(" ");
    latin_fraction(&all).1 >= PARAGRAPH_LETTERS
        && !is_latin_script(&all)
        && !paragraphs
            .iter()
            .any(|p| latin_fraction(p).1 >= PARAGRAPH_LETTERS && is_latin_script(p))
}

// ── text Astra shows as written ──────────────────────────────────────────────

/// Has letters, and most of them are not Latin.
fn not_english(text: &str) -> bool {
    latin_fraction(text).1 > 0 && !is_latin_script(text)
}

fn check_reasons(m: &PluginManifest, out: &mut Vec<Finding>) {
    for (id, request) in &m.permissions.0 {
        if !not_english(&request.reason) {
            continue;
        }
        out.push((
            "W_PERMISSION_REASON_NOT_ENGLISH",
            format!(
                "W_PERMISSION_REASON_NOT_ENGLISH: [permissions.{id}] reason is not in English. \
                 The consent sheet shows it as written to everyone who installs the plugin, and \
                 no locale file can translate it. Write it in English."
            ),
        ));
    }
}

/// Property names whose literal `title` or `description` is not Latin.
fn literal_labels(schema: &Value, out: &mut BTreeSet<String>) {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return;
    };
    for (name, property) in properties {
        let written = ["title", "description"].into_iter().any(|key| {
            property
                .get(key)
                .and_then(Value::as_str)
                .is_some_and(not_english)
        });
        if written {
            out.insert(name.clone());
        }
        literal_labels(property, out);
        if let Some(items) = property.get("items") {
            literal_labels(items, out);
        }
    }
}

fn check_config_labels(m: &PluginManifest, out: &mut Vec<Finding>) {
    let Some(schema) = m
        .config
        .as_ref()
        .and_then(|c| serde_json::from_str::<Value>(&c.schema).ok())
    else {
        return;
    };
    let mut names = BTreeSet::new();
    literal_labels(&schema, &mut names);
    if names.is_empty() {
        return;
    }
    out.push((
        "W_CONFIG_LABEL_NOT_ENGLISH",
        format!(
            "W_CONFIG_LABEL_NOT_ENGLISH: config.schema writes a title or description out in a \
             non-Latin script for: {}. A literal string is shown as written in every language. \
             Put a $key there, with the English text in locales/en.json and yours beside it.",
            names.into_iter().collect::<Vec<_>>().join(", ")
        ),
    ));
}

// ── permissions no line asks for ─────────────────────────────────────────────

/// Permission → the names under which a plugin's source uses it: the host
/// methods of the three SDKs and the RPC in `proto/plugin.proto`
/// (`docs/en/reference/manifest.md` says which RPC each permission gates).
/// `receive_attachments` gates no RPC; a tool asks for the pictures.
const USES: &[(Permission, &[&str])] = &[
    (Permission::FireTrigger, &["fire_trigger", "fire_trigger_caused_by", "fireTrigger", "FireTrigger"]),
    (Permission::SetVariable, &["set_variable", "setVariable", "SetVariable"]),
    (Permission::SendChatMessage, &["send_chat_message", "sendChatMessage", "SendChatMessage"]),
    (Permission::PushToUi, &["push_to_ui", "pushToUi", "PushToUi"]),
    (
        Permission::SetThemeContribution,
        &["set_theme_contribution", "setThemeContribution", "SetThemeContribution"],
    ),
    (Permission::ReadAiSettings, &["get_ai_settings", "getAiSettings", "GetAiSettings"]),
    (
        Permission::Speak,
        &["speak", "stop_speaking", "stopSpeaking", "Speak", "StopSpeaking"],
    ),
    (Permission::ReadUserIdentity, &["get_user_identity", "getUserIdentity", "GetUserIdentity"]),
    (
        Permission::ReceiveAttachments,
        &["wants_attachments", "wantsAttachments", "with_attachments", "WantsAttachments"],
    ),
    (
        Permission::RequestSettingsChange,
        &["request_settings_change", "requestSettingsChange", "RequestSettingsChange"],
    ),
    (Permission::ProposeCommands, &["propose_command", "proposeCommand", "ProposeCommand"]),
];

/// Signs of a plugin that talks to the daemon without the SDK's methods, where
/// a call can be spelled in ways a search for names does not see.
const RAW_CLIENT: &[&str] = &[
    "PluginHostService",
    "PluginHostServiceClient",
    "PluginHostServiceStub",
    "plugin_host_service_client",
    "plugin_pb2_grpc",
    "loadPackageDefinition",
];

fn check_unused_permissions(dir: &Path, m: &PluginManifest, out: &mut Vec<Finding>) {
    let declared = m.capabilities.as_list();
    let needed = |id: &str| {
        super::CAPABILITY_NEEDS
            .iter()
            .any(|(cap, permission)| *permission == id && declared.iter().any(|c| c == cap))
    };
    let asked: Vec<_> = USES
        .iter()
        .filter(|(p, _)| m.permissions.contains(*p) && !needed(p.id()))
        .collect();
    if asked.is_empty() {
        return;
    }
    let Some(sources) = Sources::read(dir) else {
        return;
    };
    // Without the SDK anywhere, the code that runs is not what was read: a
    // shipped binary, or a language this cannot judge.
    if !sources.uses_sdk || RAW_CLIENT.iter().any(|w| sources.words.contains(*w)) {
        return;
    }
    for (permission, names) in asked {
        let id = permission.id();
        if sources.words.contains(id) || names.iter().any(|n| sources.words.contains(*n)) {
            continue;
        }
        let risk = if permission.is_high_risk() {
            " It is high-risk: the person installing ticks a box of its own for it."
        } else {
            ""
        };
        out.push((
            "W_PERMISSION_LOOKS_UNUSED",
            format!(
                "W_PERMISSION_LOOKS_UNUSED: [permissions] {id} looks unused: the plugin's \
                 sources nowhere mention any of {}.{risk} Everyone who installs the plugin is asked for \
                 it, so declare it in the release that first calls it. If the call is made in a \
                 way this search cannot see, ignore this.",
                names.join(", ")
            ),
        ));
    }
}

const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "py", "pyw", "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue", "svelte",
    "html", "go", "cs", "java", "kt", "c", "cc", "cpp", "h", "hpp", "swift", "rb", "lua", "sh",
];
/// Skipped wherever they are: other people's code, and generated clients,
/// which name every RPC there is.
const SKIPPED_ANYWHERE: &[&str] =
    &["node_modules", "vendor", "third_party", "generated", "__pycache__", "site-packages"];
/// Skipped at the plugin's root only, where they are build output. Deeper down
/// a directory called `build` can be the author's own module.
const SKIPPED_AT_ROOT: &[&str] = &["target", "dist", "build", "out"];

const MAX_FILE_BYTES: u64 = 512 * 1024;
const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

#[derive(Default)]
struct Sources {
    words: HashSet<String>,
    uses_sdk: bool,
    bytes: u64,
    entries: usize,
}

impl Sources {
    /// `None` when some of the plugin's own code could not be read — a link, a
    /// file over the bound, too much of it, or a local package from outside
    /// this directory. The call may be in exactly that part.
    fn read(dir: &Path) -> Option<Sources> {
        let mut sources = Sources::default();
        sources.walk(dir, true)?;
        Some(sources)
    }

    fn walk(&mut self, dir: &Path, root: bool) -> Option<()> {
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return None;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type().ok()?;
            if name.starts_with('.')
                || SKIPPED_ANYWHERE.contains(&name.as_str())
                || (root && SKIPPED_AT_ROOT.contains(&name.as_str()))
            {
                continue;
            }
            let source = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| SOURCE_EXTENSIONS.contains(&e));
            if kind.is_symlink() {
                if source || path.is_dir() {
                    return None;
                }
            } else if kind.is_dir() {
                // A virtual environment under any name.
                if !path.join("pyvenv.cfg").exists() {
                    self.walk(&path, false)?;
                }
            } else if matches!(name.as_str(), "Cargo.toml" | "package.json" | "requirements.txt") {
                if reaches_outside(&name, &fs::read_to_string(&path).ok()?) {
                    return None;
                }
            } else if source && !is_generated(&name) {
                let len = entry.metadata().ok()?.len();
                self.bytes += len;
                if len > MAX_FILE_BYTES || self.bytes > MAX_TOTAL_BYTES {
                    return None;
                }
                let bytes = fs::read(&path).ok()?;
                self.add(&String::from_utf8_lossy(&bytes));
            }
        }
        Some(())
    }

    fn add(&mut self, text: &str) {
        self.uses_sdk |= text.contains("astra_plugin_sdk") || text.contains("astra-plugin-sdk");
        for word in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if !word.is_empty() && !self.words.contains(word) {
                self.words.insert(word.to_string());
            }
        }
    }
}

fn is_generated(name: &str) -> bool {
    name.ends_with("_pb2.py")
        || name.ends_with("_pb2_grpc.py")
        || name.ends_with("_pb.js")
        || name.ends_with("_pb.ts")
        || name.ends_with(".d.ts")
}

/// Does this package file pull in local code, other than the SDK, that may
/// live where the walk does not go?
fn reaches_outside(name: &str, text: &str) -> bool {
    let is_sdk = |s: &str| s.contains("astra-plugin-") || s.contains("astra_plugin_");
    match name {
        "Cargo.toml" => text
            .parse::<toml::Table>()
            .map_or(true, |t| cargo_path_outside(&toml::Value::Table(t))),
        "package.json" => serde_json::from_str::<Value>(text).map_or(true, |json| {
            ["dependencies", "devDependencies"]
                .iter()
                .filter_map(|k| json.get(k).and_then(Value::as_object))
                .flatten()
                .filter(|(dep, _)| !is_sdk(dep))
                .filter_map(|(_, v)| v.as_str())
                .any(|v| {
                    ["file:..", "link:..", "portal:..", "workspace:", "../"]
                        .iter()
                        .any(|p| v.starts_with(p))
                })
        }),
        _ => text
            .lines()
            .map(str::trim)
            .any(|l| (l.starts_with("..") || l.starts_with("-e ..")) && !is_sdk(l)),
    }
}

fn cargo_path_outside(value: &toml::Value) -> bool {
    let Some(table) = value.as_table() else {
        return false;
    };
    table.iter().any(|(key, v)| {
        let outside = v
            .get("path")
            .and_then(toml::Value::as_str)
            .is_some_and(|p| p.starts_with("..") || p.starts_with('/'));
        (outside && !key.starts_with("astra-plugin-") && !is_sdk_path(v)) || cargo_path_outside(v)
    })
}

/// The SDK renamed in `[dependencies]` (`astra = { package = …, path = … }`).
fn is_sdk_path(dependency: &toml::Value) -> bool {
    dependency
        .get("path")
        .and_then(toml::Value::as_str)
        .is_some_and(|p| p.contains("astra-plugin-"))
}

#[cfg(test)]
#[path = "author_warnings_tests.rs"]
mod tests;
