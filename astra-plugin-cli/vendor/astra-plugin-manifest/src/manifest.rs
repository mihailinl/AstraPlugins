//! `plugin.toml` — the manifest itself.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::capabilities::Capabilities;
use crate::permissions::Permissions;
use crate::platform::{PlatformRequirements, current_platform};

/// Loaded locale data for a plugin — maps language code to flat key-value translations.
pub type PluginLocales = HashMap<String, HashMap<String, String>>;

/// Complete plugin manifest parsed from `plugin.toml`.
///
/// Deliberately **not** `deny_unknown_fields`: sections are added over releases
/// — `[permissions]` was the last one — and an older daemon must skip a section
/// it does not know rather than refuse the plugin. `[capabilities]` is the
/// exception, and [`Capabilities`] explains why.
#[derive(Debug, Clone, Deserialize)]
pub struct PluginManifest {
    pub plugin: PluginMeta,
    pub entry: EntryConfig,
    /// What the plugin **implements**, daemon→plugin.
    #[serde(default)]
    pub capabilities: Capabilities,
    /// What the plugin asks to **call**, plugin→daemon — and it is an *ask*.
    ///
    /// Absent means no host RPC beyond the always-allowed bootstrap set (§5.6).
    /// The set a plugin actually holds is resolved by the daemon from its
    /// provenance and is never read from here for a plugin that has a trust
    /// record: a manifest lives in the plugin's own directory, which the plugin
    /// can write.
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub config: Option<ConfigSection>,
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
    #[serde(default)]
    pub platform: PlatformRequirements,
    #[serde(default)]
    pub build: Option<BuildSection>,
    #[serde(default)]
    pub ui: Option<UiSection>,
    /// The widgets it draws on Astra's bar and the island (`[[native_widgets]]`), listed in
    /// Settings before the plugin runs; with `capabilities.native_widgets`.
    #[serde(default)]
    pub native_widgets: Vec<NativeWidgetDecl>,
    /// **Reserved, fail-closed: what KIND of Workshop item this is.** Absent or `"plugin"`.
    ///
    /// The Workshop will carry other kinds (game integrations, libraries, characters, animation
    /// packs — `MARKETPLACE_PLAN.md`), each with its own installer. The rest of this struct is
    /// deliberately lenient about unknown keys, so without this a build that predates kinds would
    /// read a game integration's `kind = "game-integration"` as noise and install it as a plugin.
    /// [`check_reserved_keys`] refuses it instead, with a sentence a person can act on.
    #[serde(default)]
    pub kind: Option<toml::Value>,
    /// **Reserved, fail-closed: other items this one needs** (`[{ id, range }]`). Absent or empty.
    ///
    /// No resolver exists in this build, so an item that needs one cannot be installed correctly:
    /// installing it without its dependencies is a broken install that LOOKS successful.
    #[serde(default)]
    pub requires: Option<toml::Value>,
    /// **What the plugin declares about its own tools** (`[tools]`), read through
    /// [`PluginManifest::tool_danger`]. Kept as raw TOML on purpose: a value this build does not
    /// understand is ignored entry by entry, and never makes the whole manifest unparseable — a
    /// typo in `[tools.danger]` must cost that one declaration, not the plugin.
    ///
    /// Today it holds one table, `[tools.danger]`: tool name → `"low"`. It is a CLAIM, and only
    /// half the rule: the daemon honours a declared `low` solely for a catalogue release the
    /// moderators reviewed (the manifest is inside the reviewed bundle, so a running plugin
    /// cannot raise its own claim afterwards). Everywhere else every plugin tool is `High`.
    #[serde(default)]
    pub tools: Option<toml::Value>,
}

/// The one level a plugin may declare for a tool in `[tools.danger]`.
pub const DECLARABLE_TOOL_DANGER: &str = "low";

/// What `[tools.danger]` declares, as [`PluginManifest::tool_danger`] reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolDangerDeclarations {
    /// The tool names (as the plugin lists them, without the `plugin__<id>__` prefix) declared
    /// `"low"`.
    pub low: std::collections::BTreeSet<String>,
    /// One sentence per entry (or section) that was ignored, for the reader's log. Never an
    /// error: a manifest with a bad declaration still loads.
    pub ignored: Vec<String>,
}

impl ToolDangerDeclarations {
    /// Read the raw `[tools]` value. Lenient by design: anything but a string `"low"` under
    /// `[tools.danger]` is ignored with a sentence; any other key under `[tools]` is a newer
    /// build's and is skipped silently.
    pub fn read(tools: Option<&toml::Value>) -> Self {
        let mut out = Self::default();
        let Some(tools) = tools else {
            return out;
        };
        let Some(table) = tools.as_table() else {
            out.ignored.push(format!(
                "`tools` must be a table, not {}; no tool danger was read",
                tools.type_str()
            ));
            return out;
        };
        let Some(danger) = table.get("danger") else {
            return out;
        };
        let Some(danger) = danger.as_table() else {
            out.ignored.push(format!(
                "`[tools.danger]` must be a table of tool name = \"{DECLARABLE_TOOL_DANGER}\", \
                 not {}; no tool danger was read",
                danger.type_str()
            ));
            return out;
        };
        for (name, level) in danger {
            match level.as_str() {
                Some(DECLARABLE_TOOL_DANGER) if !name.trim().is_empty() => {
                    out.low.insert(name.clone());
                }
                Some(DECLARABLE_TOOL_DANGER) => out
                    .ignored
                    .push("`[tools.danger]` names an empty tool; ignored".to_string()),
                _ => out.ignored.push(format!(
                    "`[tools.danger]` {name} = {level} is ignored: the only level a plugin may \
                     declare is \"{DECLARABLE_TOOL_DANGER}\""
                )),
            }
        }
        out
    }
}

/// The two reserved top-level keys, judged the same way wherever a manifest is read: from the raw
/// document in [`PluginManifest::from_str`] (so the refusal wins even when the rest of a future
/// manifest would not parse as a plugin's), and from the parsed struct in
/// [`PluginManifest::validate`] (so a caller that deserializes directly is held too).
///
/// Absent `kind` or `"plugin"` passes; any other kind is refused. Absent `requires`, an empty
/// list, an empty table or an empty string passes; anything else is refused.
pub fn check_reserved_keys(
    kind: Option<&toml::Value>,
    requires: Option<&toml::Value>,
) -> Result<()> {
    match kind {
        None => {}
        Some(toml::Value::String(k)) if k == "plugin" => {}
        Some(toml::Value::String(k)) => anyhow::bail!(
            "this item is a {k}; this version of Astra installs plugins only. Update Astra to \
             install it."
        ),
        Some(other) => anyhow::bail!(
            "`kind` must be a string such as \"plugin\", not {}",
            other.type_str()
        ),
    }
    let empty = match requires {
        None => true,
        Some(toml::Value::Array(a)) => a.is_empty(),
        Some(toml::Value::Table(t)) => t.is_empty(),
        Some(toml::Value::String(s)) => s.trim().is_empty(),
        Some(_) => false,
    };
    if !empty {
        anyhow::bail!(
            "this item requires other items, and this version of Astra cannot install \
             dependencies. Update Astra to install it."
        );
    }
    Ok(())
}

/// The most games a plugin's `[plugin] target` may name.
pub const MAX_TARGETS: usize = 16;

/// Refuse a `[plugin] target` that is too long, repeats a game or names a key a plugin may not.
fn check_target(target: &[String]) -> Result<()> {
    use crate::game_key::GameKeySpelling;
    const SPELLINGS: &str = "a Steam appid (\"3527290\"), \"epic-<name>\" or \"gog-<id>\"";
    if target.len() > MAX_TARGETS {
        anyhow::bail!(
            "plugin.target names {} games; at most {MAX_TARGETS} are allowed",
            target.len()
        );
    }
    for (i, key) in target.iter().enumerate() {
        if target[..i].contains(key) {
            anyhow::bail!("plugin.target names '{key}' twice");
        }
        let spelling = GameKeySpelling::parse(key);
        if matches!(spelling, Some(GameKeySpelling::Local)) {
            anyhow::bail!(
                "plugin.target '{key}' is a game added by hand; its key differs from machine \
                 to machine, so a plugin cannot name it"
            );
        }
        // A leading zero is a second spelling of a Steam appid (and `"0"` names no game); an
        // `epic-` or `gog-` key never starts with a digit.
        if spelling.is_none() || key.starts_with('0') {
            anyhow::bail!(
                "plugin.target '{key}' is not a game key a plugin may name (expected {SPELLINGS})"
            );
        }
    }
    Ok(())
}

/// Plugin identity and metadata.
#[derive(Debug, Clone, Deserialize)]
pub struct PluginMeta {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub license: String,
    #[serde(default)]
    pub homepage: String,
    /// The oldest Astra this plugin works on, as a semver version (`"0.9.0"`).
    /// Empty = no requirement.
    ///
    /// Its *syntax* is validated by [`PluginManifest::validate`] everywhere. Its
    /// *value* is compared against the running Astra only in a build that knows
    /// one — see [`crate::host_astra_version`]. It existed for a whole release
    /// as a field that was parsed and never read, so a plugin needing a daemon
    /// feature the host did not have installed cleanly and then failed at the
    /// one call that needed it, which the user reads as "this plugin is broken".
    #[serde(default)]
    pub min_astra_version: String,
    /// The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells
    /// a game's key (`target = ["3527290"]`; [`crate::game_key`]). The daemon's Link server
    /// reads it: a plugin learns WHICH game sent a Link event only when `target` names that
    /// game, and only for that game. A game the user added by hand (`local-…`) has a key that
    /// differs from machine to machine, so a plugin never names one. Empty = no game.
    ///
    /// Validated by [`PluginManifest::validate`] everywhere, CLI included.
    #[serde(default)]
    pub target: Vec<String>,
    /// How long the daemon waits for `CallTool` / `ExecuteAction` before giving
    /// up, in seconds. `None` → the daemon's `PLUGIN_CALL_TIMEOUT`.
    ///
    /// A plugin that fronts a long-running agent must declare this: the daemon's
    /// default is deliberately lower than "forever", and a plugin whose own work
    /// budget exceeds it would have its result thrown away while its subprocess
    /// keeps running (`coding-agents` ships a 180 s default). Per-plugin, the
    /// same way `McpServerConfig::timeout_secs` is per-server.
    #[serde(default)]
    pub call_timeout_secs: Option<u64>,
}

/// How to start the plugin process.
#[derive(Debug, Clone, Deserialize)]
pub struct EntryConfig {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_cwd")]
    pub cwd: String,
    #[serde(default)]
    pub runtimes: Vec<String>,
}

fn default_cwd() -> String {
    ".".to_string()
}

/// JSON Schema for plugin configuration (auto-generates settings UI).
#[derive(Debug, Clone, Deserialize)]
pub struct ConfigSection {
    /// JSON Schema as a string.
    pub schema: String,
}

/// Build metadata added by `astra-plugin build`.
#[derive(Debug, Clone, Deserialize)]
pub struct BuildSection {
    #[serde(default)]
    pub bundled: bool,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub python_version: String,
    #[serde(default)]
    pub requirements_lock: String,
}

/// Where a native widget can be drawn: the bar's three sizes, the island Home grid's three
/// (2 × 2, 4 × 2 and 4 × 4 cells), and the card a click opens beside the widget
/// (`astra_core::native_widget::Format`).
pub const NATIVE_WIDGET_FORMATS: &[&str] = &[
    "bar.s", "bar.m", "bar.l", "island.s", "island.m", "island.l", "flyout",
];

/// One widget a plugin draws (`[[native_widgets]]`).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NativeWidgetDecl {
    /// Lowercase letters, digits and hyphens; unique in the plugin.
    pub id: String,
    /// What Settings calls it.
    pub name: String,
    /// Of [`NATIVE_WIDGET_FORMATS`]; at least one that is not `flyout`.
    pub formats: Vec<String>,
}

impl NativeWidgetDecl {
    fn check(&self) -> Result<()> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 32
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            anyhow::bail!(
                "native_widgets: id '{}' must be 1-32 lowercase letters, digits or hyphens",
                self.id
            );
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            anyhow::bail!("native_widgets '{}': a name of 1-40 characters", self.id);
        }
        if let Some(bad) = self
            .formats
            .iter()
            .find(|f| !NATIVE_WIDGET_FORMATS.contains(&f.as_str()))
        {
            anyhow::bail!(
                "native_widgets '{}': unknown format '{bad}' (one of {})",
                self.id,
                NATIVE_WIDGET_FORMATS.join(", ")
            );
        }
        if !self.formats.iter().any(|f| f != "flyout") {
            anyhow::bail!(
                "native_widgets '{}': at least one format to show it in (bar.s, bar.m, bar.l, island.s, island.m, island.l)",
                self.id
            );
        }
        Ok(())
    }
}

/// UI contribution definitions declared in plugin.toml.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UiSection {
    #[serde(default)]
    pub contributions: Vec<UiContributionDef>,
}

/// A static UI contribution definition from the manifest.
#[derive(Debug, Clone, Deserialize)]
pub struct UiContributionDef {
    pub id: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub css_target: String,
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub icon_svg: String,
    #[serde(default)]
    pub width: i32,
    #[serde(default)]
    pub height: i32,
    #[serde(default)]
    pub transparent: bool,
    #[serde(default = "default_pointer_events")]
    pub pointer_events: bool,
    #[serde(default)]
    pub z_index: i32,
    #[serde(default)]
    pub props: HashMap<String, String>,
}

fn default_pointer_events() -> bool {
    true
}

/// Reserved MS-DOS device names. Creating `<plugins_dir>/con/` on Windows does not
/// create a directory — the path resolves to the console device, so opens succeed,
/// writes go nowhere and `remove_dir_all` behaves in ways no caller anticipates.
/// Refused on every OS, not just Windows: a plugin published from Linux with
/// `id = "con"` must not be installable-here / broken-there, and the Linux CI is
/// where this test actually runs.
///
/// `pub` because the registry bot rejects such an id at ingest, before any daemon
/// ever sees the bundle, and it must use this predicate rather than its own.
pub fn is_reserved_device_name(id: &str) -> bool {
    // `plugin.id` is already constrained to lowercase, but compare
    // case-insensitively so this predicate stays correct if reused.
    let lower = id.to_ascii_lowercase();
    // Windows matches the device name before the first '.', so `con.txt` is also
    // the console. Ids carry no dots today; the split keeps that from mattering.
    let stem = lower.split('.').next().unwrap_or("");
    if matches!(stem, "con" | "prn" | "aux" | "nul") {
        return true;
    }
    // `com1`..`com9` / `lpt1`..`lpt9`. Byte-wise: `stem` may hold non-ASCII, and
    // slicing it by index would panic on a char boundary.
    let b = stem.as_bytes();
    b.len() == 4 && matches!(&b[..3], b"com" | b"lpt") && b[3].is_ascii_digit() && b[3] != b'0'
}

impl PluginManifest {
    /// Parse a `plugin.toml` from a file path.
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        Self::from_str(&content)
    }

    /// Parse a `plugin.toml` from a string.
    pub fn from_str(content: &str) -> Result<Self> {
        // The reserved keys first, off the raw document: a future item's manifest (a game
        // integration has no `[entry]`) would otherwise fail below as "Failed to parse
        // plugin.toml", which tells nobody that the answer is "update Astra".
        if let Ok(raw) = content.parse::<toml::Table>() {
            check_reserved_keys(raw.get("kind"), raw.get("requires"))?;
        }
        let manifest: PluginManifest =
            toml::from_str(content).context("Failed to parse plugin.toml")?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// What `[tools.danger]` declares (see [`PluginManifest::tools`]). Never fails.
    pub fn tool_danger(&self) -> ToolDangerDeclarations {
        ToolDangerDeclarations::read(self.tools.as_ref())
    }

    /// Basic validation of required fields.
    ///
    /// SECURITY: `plugin.id` becomes a **path component** — `<plugins_dir>/<id>/` —
    /// the moment an archive is installed, and that directory is created and
    /// `remove_dir_all`'d. So this is the charset gate that stops an
    /// attacker-supplied id from naming a directory somewhere else. It is not the
    /// only gate: the install path also proves component-wise that the resolved
    /// directory is a direct child of `plugins_dir`
    /// (`PluginManager::plugin_dir_for`). Two independent checks, because this
    /// one is only reached if every parse site remembers to go through
    /// [`Self::from_str`] / [`Self::from_file`] — a bare `toml::from_str` on the
    /// install path skipped it for a whole release.
    pub fn validate(&self) -> Result<()> {
        check_reserved_keys(self.kind.as_ref(), self.requires.as_ref())?;
        if self.plugin.id.is_empty() {
            anyhow::bail!("plugin.id is required");
        }
        if self.plugin.name.is_empty() {
            anyhow::bail!("plugin.name is required");
        }
        if self.plugin.version.is_empty() {
            anyhow::bail!("plugin.version is required");
        }
        if self.entry.command.is_empty() {
            anyhow::bail!("entry.command is required");
        }
        // Validate plugin ID: lowercase alphanumeric + hyphens
        if !self
            .plugin
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            anyhow::bail!(
                "plugin.id must be lowercase alphanumeric with hyphens: '{}'",
                self.plugin.id
            );
        }
        // A trailing dot or space is silently STRIPPED by the Win32 path layer, so
        // `foo.` and `foo` name the same directory there while comparing unequal in
        // Rust — enough to make an id-vs-directory check disagree with the filesystem.
        // The charset rule above already excludes both characters; this is deliberate
        // belt-and-braces, so relaxing the charset later (dots in ids are a common
        // request) cannot silently reintroduce the hole.
        if self.plugin.id.ends_with('.') || self.plugin.id.ends_with(' ') {
            anyhow::bail!(
                "plugin.id must not end with a dot or space: '{}'",
                self.plugin.id
            );
        }
        if is_reserved_device_name(&self.plugin.id) {
            anyhow::bail!(
                "plugin.id '{}' is a reserved Windows device name",
                self.plugin.id
            );
        }
        // Syntax always, in every consumer: a `min_astra_version` that is not a
        // semver version is a declared constraint that constrains nothing, and
        // the author must hear about it from `astra-plugin check` rather than
        // from a user's daemon.
        self.required_astra_version()?;
        check_target(&self.plugin.target)?;
        self.check_native_widgets()?;
        // Value only where a host version exists to compare against. A tool
        // validating a manifest is not a host, and refusing to *check* a plugin
        // because it needs a newer Astra than the CLI's own version would be
        // nonsense.
        if let Some(host) = crate::host_astra_version() {
            self.check_min_astra_version(host)?;
        }
        Ok(())
    }

    /// `[[native_widgets]]` and `capabilities.native_widgets` go together; each widget is
    /// well-formed and its id unique.
    fn check_native_widgets(&self) -> Result<()> {
        match (
            self.capabilities.native_widgets,
            self.native_widgets.is_empty(),
        ) {
            (true, true) => anyhow::bail!(
                "capabilities.native_widgets is set but no [[native_widgets]] is declared"
            ),
            (false, false) => anyhow::bail!(
                "[[native_widgets]] is declared but capabilities.native_widgets is not set"
            ),
            _ => {}
        }
        if self.native_widgets.len() > 16 {
            anyhow::bail!("at most 16 [[native_widgets]]");
        }
        let mut seen = std::collections::HashSet::new();
        for widget in &self.native_widgets {
            widget.check()?;
            if !seen.insert(widget.id.as_str()) {
                anyhow::bail!("native_widgets: the id '{}' is declared twice", widget.id);
            }
        }
        Ok(())
    }

    /// The parsed `plugin.min_astra_version`, or `None` when the manifest
    /// declares no requirement.
    ///
    /// `Err` when the field is present and unparseable — see [`Self::validate`].
    pub fn required_astra_version(&self) -> Result<Option<semver::Version>> {
        let required = self.plugin.min_astra_version.trim();
        if required.is_empty() {
            return Ok(None);
        }
        let parsed = semver::Version::parse(required).with_context(|| {
            format!(
                "plugin.min_astra_version '{}' is not a semver version (expected e.g. \"0.9.0\")",
                self.plugin.min_astra_version
            )
        })?;
        Ok(Some(parsed))
    }

    /// Refuse a plugin that needs a newer Astra than `astra_version`.
    ///
    /// Called from [`Self::validate`] in a build that knows the running Astra,
    /// so it covers every path that parses a manifest through the validating
    /// constructors — install from an archive, import, sideload, and `discover()`
    /// at boot. That last one is deliberate and not merely incidental: a plugin
    /// can also become incompatible without anyone installing anything, by the
    /// user *downgrading* Astra, and the honest answer there is the same named
    /// refusal rather than a plugin that starts and then misbehaves.
    ///
    /// `astra_version` is a parameter rather than a read of the host constant so
    /// the rule is testable at versions this build is not — and so the registry
    /// bot can ask "would this install on Astra 0.9.0?" without being one.
    ///
    /// Semver comparison throughout, including its pre-release rule:
    /// `0.2.0-rc1 < 0.2.0`, so a release candidate does NOT satisfy a plugin
    /// that asked for the final. That is the conservative reading and the one
    /// semver specifies.
    pub fn check_min_astra_version(&self, astra_version: &str) -> Result<()> {
        let Some(required) = self.required_astra_version()? else {
            return Ok(());
        };
        // Our own version comes from `CARGO_PKG_VERSION`, which cargo guarantees
        // is semver — but if that ever stopped being true, disabling every
        // plugin on the machine would be a far worse failure than not enforcing
        // this one field, so an unparseable host version skips the comparison.
        let Ok(running) = semver::Version::parse(astra_version) else {
            return Ok(());
        };
        anyhow::ensure!(
            running >= required,
            "Plugin '{}' requires Astra {} or newer, but this is Astra {}. Update Astra, or \
             install a build of the plugin that supports {}.",
            self.plugin.id,
            required,
            running,
            running
        );
        Ok(())
    }

    /// Load locale files from a plugin's `locales/` directory.
    /// Files should be named `en.json`, `ru.json`, etc. — flat key-value JSON maps.
    pub fn load_locales(plugin_dir: &Path) -> PluginLocales {
        let locales_dir = plugin_dir.join("locales");
        let mut locales = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&locales_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "json") {
                    if let Some(lang) = path.file_stem().and_then(|s| s.to_str()) {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            if let Ok(map) =
                                serde_json::from_str::<HashMap<String, String>>(&content)
                            {
                                locales.insert(lang.to_string(), map);
                            }
                        }
                    }
                }
            }
        }
        locales
    }

    /// Check if this plugin is compatible with the current platform.
    ///
    /// Reads the host from [`current_platform`] — the same single source
    /// [`crate::host_platform_key`] derives the registry artifact key from, so
    /// the "which host is this?" answer cannot differ between the compatibility
    /// check and the download lookup.
    pub fn is_platform_compatible(&self) -> bool {
        let (current_os, current_arch) = current_platform();

        let os_ok = self.platform.os.is_empty() || self.platform.os.iter().any(|s| s == current_os);
        let arch_ok =
            self.platform.arch.is_empty() || self.platform.arch.iter().any(|s| s == current_arch);

        os_ok && arch_ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_astra_version;

    /// A plugin whose own work budget exceeds the daemon default declares it
    /// here. If this key ever stops deserializing, the daemon silently reverts
    /// to `PLUGIN_CALL_TIMEOUT` and starts discarding results from long-running
    /// plugins (agent runners) while their subprocess keeps going — a failure
    /// that looks like the plugin being broken.
    #[test]
    fn call_timeout_is_optional_and_parses() {
        let base = r#"
[plugin]
id = "slow-plugin"
name = "Slow Plugin"
version = "1.0.0"
"#;
        let manifest = PluginManifest::from_str(&format!(
            r#"{base}
[entry]
command = "python"
"#
        ))
        .unwrap();
        assert_eq!(
            manifest.plugin.call_timeout_secs, None,
            "absent key must mean 'use the daemon default', not zero"
        );

        let manifest = PluginManifest::from_str(&format!(
            r#"{base}call_timeout_secs = 300

[entry]
command = "python"
"#
        ))
        .unwrap();
        assert_eq!(manifest.plugin.call_timeout_secs, Some(300));
    }

    #[test]
    fn native_widgets_are_declared_with_their_capability() {
        let base = r#"
[plugin]
id = "focus"
name = "Focus"
version = "1.0.0"

[entry]
command = "python"
"#;
        let with = |caps: &str, widgets: &str| {
            PluginManifest::from_str(&format!(
                "{base}
{caps}
{widgets}"
            ))
            .and_then(|m| m.validate().map(|_| m))
        };
        let widget = r#"
[[native_widgets]]
id = "timer"
name = "Таймер"
formats = ["bar.m", "flyout"]
"#;
        let caps = "[capabilities]
native_widgets = true";
        let manifest = with(caps, widget).unwrap();
        assert_eq!(manifest.native_widgets[0].formats, ["bar.m", "flyout"]);
        assert!(
            manifest
                .capabilities
                .as_list()
                .contains(&"native_widgets".to_string())
        );
        assert!(with(caps, "").is_err(), "the capability without a widget");
        assert!(with("", widget).is_err(), "a widget without the capability");
        let flyout_only = widget.replace(r#"["bar.m", "flyout"]"#, r#"["flyout"]"#);
        assert!(with(caps, &flyout_only).is_err());
        let unknown = widget.replace("bar.m", "bar.xl");
        assert!(
            with(caps, &unknown)
                .unwrap_err()
                .to_string()
                .contains("bar.xl")
        );
        let twice = format!("{widget}{widget}");
        assert!(
            with(caps, &twice)
                .unwrap_err()
                .to_string()
                .contains("twice")
        );
    }

    const TOOL_DANGER_BASE: &str = r#"
[plugin]
id = "dice"
name = "Dice"
version = "1.0.0"

[entry]
command = "python"

[capabilities]
tools = true
"#;

    /// `[tools.danger]` parses, and only a string `"low"` is a declaration.
    #[test]
    fn tool_danger_reads_low_and_ignores_every_other_value() {
        let manifest = PluginManifest::from_str(&format!(
            "{TOOL_DANGER_BASE}\n[tools.danger]\nroll = \"low\"\npeek = \"low\"\n\
             wipe = \"high\"\nodd = 3\nshout = \"LOW\"\n"
        ))
        .expect("a bad level is ignored, never an error");
        let declared = manifest.tool_danger();
        assert_eq!(
            declared.low.iter().map(String::as_str).collect::<Vec<_>>(),
            vec!["peek", "roll"]
        );
        assert_eq!(declared.ignored.len(), 3, "{:?}", declared.ignored);
        assert!(declared.ignored.iter().any(|l| l.contains("wipe")));
    }

    /// A manifest from before `[tools]` existed parses and declares nothing.
    #[test]
    fn a_manifest_without_tools_declares_nothing() {
        let declared = PluginManifest::from_str(TOOL_DANGER_BASE)
            .unwrap()
            .tool_danger();
        assert_eq!(declared, ToolDangerDeclarations::default());
    }

    /// A `[tools]` of the wrong shape, or an unknown key in it, still loads the plugin.
    #[test]
    fn a_malformed_tools_section_is_ignored_not_refused() {
        for extra in [
            "tools = 5\n",
            "[tools]\ndanger = \"low\"\n",
            "[tools]\nfuture = true\n[tools.danger]\nroll = \"low\"\n",
        ] {
            let manifest = PluginManifest::from_str(&format!("{extra}{TOOL_DANGER_BASE}"))
                .unwrap_or_else(|e| panic!("{extra:?} refused the plugin: {e}"));
            let declared = manifest.tool_danger();
            if extra.contains("future") {
                assert!(declared.low.contains("roll") && declared.ignored.is_empty());
            } else {
                assert!(
                    declared.low.is_empty() && declared.ignored.len() == 1,
                    "{extra:?}"
                );
            }
        }
    }

    #[test]
    fn test_parse_basic_manifest() {
        let toml = r#"
[plugin]
id = "test-plugin"
name = "Test Plugin"
version = "1.0.0"
description = "A test plugin"
author = "Test"

[entry]
command = "python"
args = ["-m", "test_plugin"]
runtimes = ["python"]

[capabilities]
tools = true
tts = true
"#;
        let manifest = PluginManifest::from_str(toml).unwrap();
        assert_eq!(manifest.plugin.id, "test-plugin");
        assert_eq!(manifest.plugin.name, "Test Plugin");
        assert!(manifest.capabilities.tools);
        assert!(manifest.capabilities.tts);
        assert!(!manifest.capabilities.stt);
        assert_eq!(manifest.entry.command, "python");
        assert_eq!(manifest.entry.args, vec!["-m", "test_plugin"]);
        assert_eq!(manifest.capabilities.as_list(), vec!["tools", "tts"]);
    }

    /// The whole manifest, not the four sections a fork happened to know.
    ///
    /// `[platform]`, `[build]`, `[ui]`, `[dependencies]` and
    /// `plugin.call_timeout_secs` are the five the CLI's own struct silently
    /// dropped; this asserts one type parses all of them.
    #[test]
    fn every_section_of_the_manifest_round_trips() {
        let toml = r#"
[plugin]
id = "kitchen-sink"
name = "Kitchen Sink"
version = "1.2.3"
description = "Every section"
author = "Astra Team"
license = "MIT"
homepage = "https://example.invalid/"
min_astra_version = "0.0.1"
call_timeout_secs = 180

[entry]
command = "{venv}/python"
args = ["-m", "sink"]
cwd = "."
runtimes = ["python"]

[capabilities]
tools = true
ui_contributions = true

[permissions]
fire_trigger = { reason = "rolls the dice" }
subscribe_events = { types = ["command_completed"] }

[dependencies]
astra-plugin-sdk = ">=0.6,<0.7"

[platform]
os = ["linux", "windows"]
arch = ["x86_64"]

[build]
bundled = true
language = "python"
python_version = "3.12"
requirements_lock = "requirements.lock"

[ui]
[[ui.contributions]]
id = "sink-panel"
slot = "sidebar"
label = "Sink"
width = 320
height = 240
z_index = 5

[ui.contributions.props]
theme = "dark"
"#;
        let m = PluginManifest::from_str(toml).unwrap();
        assert_eq!(m.plugin.call_timeout_secs, Some(180));
        assert_eq!(
            m.permissions.known(),
            vec![
                crate::Permission::FireTrigger,
                crate::Permission::SubscribeEvents
            ],
            "[permissions] is a section of the ONE manifest type, not a second parse"
        );
        assert_eq!(
            m.permissions.event_types(),
            Some(["command_completed".to_string()].as_slice())
        );
        assert_eq!(m.plugin.min_astra_version, "0.0.1");
        assert_eq!(m.dependencies.len(), 1);
        assert_eq!(
            m.dependencies.get("astra-plugin-sdk").map(String::as_str),
            Some(">=0.6,<0.7")
        );
        assert_eq!(m.platform.os, vec!["linux", "windows"]);
        assert_eq!(m.platform.arch, vec!["x86_64"]);
        let build = m.build.as_ref().expect("[build] parses");
        assert!(build.bundled);
        assert_eq!(build.python_version, "3.12");
        let ui = m.ui.as_ref().expect("[ui] parses");
        assert_eq!(ui.contributions.len(), 1);
        assert_eq!(ui.contributions[0].id, "sink-panel");
        assert_eq!(ui.contributions[0].width, 320);
        assert!(
            ui.contributions[0].pointer_events,
            "pointer_events defaults to true"
        );
        assert_eq!(
            ui.contributions[0].props.get("theme").map(String::as_str),
            Some("dark")
        );
    }

    /// The drift, as a manifest. `ui_panels` was the CLI's invention; a plugin
    /// carrying it declared nothing at all, and the only symptom was the store
    /// showing no capabilities.
    #[test]
    fn a_misspelled_capability_key_fails_the_whole_manifest() {
        let toml = r#"
[plugin]
id = "drifted"
name = "Drifted"
version = "1.0.0"

[entry]
command = "./bin/x"

[capabilities]
ui_panels = true
"#;
        let err = PluginManifest::from_str(toml)
            .expect_err("an unknown capability key must fail the parse")
            .to_string();
        assert!(err.contains("plugin.toml"), "{err}");
    }

    /// §5.6's default-deny, at the manifest level: the overwhelming majority of
    /// plugin.tomls in the wild have no `[permissions]` section at all, and the
    /// parse must give them the empty set rather than fail or invent one.
    #[test]
    fn a_manifest_with_no_permissions_section_parses_as_the_empty_set() {
        let m = PluginManifest::from_str(
            "[plugin]\nid = \"quiet\"\nname = \"Quiet\"\nversion = \"1.0.0\"\n\n\
             [entry]\ncommand = \"./bin/x\"\n",
        )
        .expect("no [permissions] is a legal manifest");
        assert!(m.permissions.is_empty());
        assert!(!m.permissions.contains(crate::Permission::FireTrigger));
    }

    /// `[capabilities]` and `[permissions]` are orthogonal and share two names.
    /// A manifest that implements `dom_access` and one that is allowed to *use*
    /// it are different claims, and the parse keeps them apart.
    #[test]
    fn dom_access_as_a_capability_is_not_dom_access_as_a_permission() {
        let m = PluginManifest::from_str(
            "[plugin]\nid = \"dommy\"\nname = \"Dommy\"\nversion = \"1.0.0\"\n\n\
             [entry]\ncommand = \"./bin/x\"\n\n[capabilities]\ndom_access = true\n",
        )
        .unwrap();
        assert!(m.capabilities.dom_access);
        assert!(
            !m.permissions.contains(crate::Permission::DomAccess),
            "declaring the capability must not carry the permission across"
        );
    }

    #[test]
    fn test_parse_with_config_schema() {
        let toml = r#"
[plugin]
id = "my-plugin"
name = "My Plugin"
version = "0.1.0"

[entry]
command = "./plugin"

[config]
schema = """
{
  "type": "object",
  "properties": {
    "name": { "type": "string", "default": "test" }
  }
}
"""
"#;
        let manifest = PluginManifest::from_str(toml).unwrap();
        assert!(manifest.config.is_some());
        let schema = &manifest.config.unwrap().schema;
        assert!(schema.contains("\"type\": \"object\""));
    }

    #[test]
    fn test_invalid_id() {
        let toml = r#"
[plugin]
id = "Invalid Plugin"
name = "Test"
version = "1.0.0"

[entry]
command = "test"
"#;
        assert!(PluginManifest::from_str(toml).is_err());
    }

    /// SECURITY canary for the id-as-path-component rule. Every string here would
    /// have become `<plugins_dir>/<id>/` — created, then `remove_dir_all`'d — if the
    /// install path had trusted the archive's manifest.
    #[test]
    fn ids_that_are_not_safe_path_components_are_refused() {
        let manifest_with = |id: &str| {
            format!(
                r#"
[plugin]
id = "{id}"
name = "Test"
version = "1.0.0"

[entry]
command = "test"
"#
            )
        };
        for id in [
            "../evil",
            "../../../x",
            "..",
            "/etc",
            "a/b",
            r"a\b",
            "con",
            "prn",
            "aux",
            "nul",
            "com1",
            "lpt9",
            "foo.",
            "foo ",
        ] {
            assert!(
                PluginManifest::from_str(&manifest_with(id)).is_err(),
                "plugin.id '{id}' must be refused — it is not a safe path component"
            );
        }
        // …and the shape a real plugin uses still parses.
        assert!(PluginManifest::from_str(&manifest_with("my-plugin-2")).is_ok());
    }

    #[test]
    fn test_missing_command() {
        let toml = r#"
[plugin]
id = "test"
name = "Test"
version = "1.0.0"

[entry]
command = ""
"#;
        assert!(PluginManifest::from_str(toml).is_err());
    }

    #[test]
    fn test_build_section() {
        let toml = r#"
[plugin]
id = "test"
name = "Test"
version = "1.0.0"

[entry]
command = "{venv}/python"
args = ["-m", "test"]
runtimes = ["python"]

[build]
bundled = true
language = "python"
python_version = "3.12"
requirements_lock = "requirements.lock"
"#;
        let manifest = PluginManifest::from_str(toml).unwrap();
        let build = manifest.build.unwrap();
        assert!(build.bundled);
        assert_eq!(build.language, "python");
        assert_eq!(build.python_version, "3.12");
    }

    // ── `min_astra_version` (production plan 1.4) ──

    fn manifest_needing(min_astra_version: &str) -> String {
        format!(
            "[plugin]\nid = \"needy\"\nname = \"Needy\"\nversion = \"1.0.0\"\n\
             min_astra_version = \"{min_astra_version}\"\n\n[entry]\ncommand = \"./bin/x\"\n"
        )
    }

    /// The acceptance case: a bundle asking for an Astra that does not exist yet
    /// is refused, and the refusal names both versions — the one it wants and the
    /// one it got. Anything less leaves the user reading "failed to install".
    ///
    /// Only a build that *is* a host enforces this. In the CLI's build there is
    /// no running Astra, and a `check` that refused to look at a plugin because
    /// it targets a newer daemon than the tool would be useless — so the
    /// assertion there is the opposite one: it parses.
    #[test]
    fn a_plugin_needing_a_newer_astra_is_refused_by_name() {
        let Some(host) = host_astra_version() else {
            PluginManifest::from_str(&manifest_needing("99.0.0"))
                .expect("a tool build validates the manifest, not a particular host");
            return;
        };
        let err = PluginManifest::from_str(&manifest_needing("99.0.0"))
            .expect_err("99.0.0 is newer than any Astra this code can be built as")
            .to_string();
        assert!(err.contains("99.0.0"), "{err}");
        assert!(err.contains(host), "{err}");
    }

    /// Absent, equal and older all install. Equal especially: `>=`, not `>`, or
    /// every plugin that pins the current release locks itself out of it.
    #[test]
    fn absent_equal_and_older_requirements_are_satisfied() {
        let manifest = PluginManifest::from_str(
            "[plugin]\nid = \"plain\"\nname = \"Plain\"\nversion = \"1.0.0\"\n\n\
             [entry]\ncommand = \"./bin/x\"\n",
        )
        .expect("no requirement means no check");
        assert_eq!(manifest.plugin.min_astra_version, "");

        if let Some(host) = host_astra_version() {
            PluginManifest::from_str(&manifest_needing(host))
                .expect("a plugin pinning exactly this Astra must install on it");
        }
        PluginManifest::from_str(&manifest_needing("0.0.1"))
            .expect("an older requirement is satisfied by a newer Astra");
    }

    /// A typo in the field must not read as "no requirement" — that is how a
    /// declared constraint silently stops constraining anything. Enforced in
    /// **every** consumer, host or not: this is the check `astra-plugin check`
    /// owes the author before a release exists.
    #[test]
    fn an_unparseable_requirement_is_an_error_not_a_pass() {
        let err = PluginManifest::from_str(&manifest_needing("nightly"))
            .expect_err("'nightly' is not a semver version")
            .to_string();
        assert!(err.contains("min_astra_version"), "{err}");
    }

    /// Semver's pre-release rule, stated as a test because it is the one place
    /// the comparison is not obvious: 0.2.0-rc1 is BEFORE 0.2.0, so a release
    /// candidate does not satisfy a plugin that asked for the final.
    #[test]
    fn a_release_candidate_does_not_satisfy_the_final_version() {
        let manifest: PluginManifest = toml::from_str(&manifest_needing("0.2.0")).unwrap();
        assert!(manifest.check_min_astra_version("0.2.0-rc1").is_err());
        assert!(manifest.check_min_astra_version("0.2.0").is_ok());
        assert!(manifest.check_min_astra_version("0.2.1").is_ok());
        assert!(manifest.check_min_astra_version("0.1.9").is_err());
    }

    /// Disabling every plugin on the machine because our OWN version string went
    /// strange is a worse failure than not enforcing one manifest field.
    #[test]
    fn an_unparseable_host_version_skips_the_check_rather_than_refusing_everything() {
        let manifest: PluginManifest = toml::from_str(&manifest_needing("99.0.0")).unwrap();
        assert!(manifest.check_min_astra_version("not-a-version").is_ok());
    }

    // ── The reserved keys `kind` / `requires` (Workshop kinds, MARKETPLACE_PLAN.md) ──

    /// A minimal valid plugin with extra top-level lines prepended (top-level keys must come
    /// before the first table).
    fn plugin_with(top: &str) -> String {
        format!(
            "{top}\n[plugin]\nid = \"kinded\"\nname = \"Kinded\"\nversion = \"1.0.0\"\n\n\
             [entry]\ncommand = \"./bin/x\"\n"
        )
    }

    fn refusal(content: &str) -> String {
        format!(
            "{:#}",
            PluginManifest::from_str(content).expect_err("must be refused")
        )
    }

    /// Every plugin that exists today names no kind, and a plugin may say so out loud.
    #[test]
    fn a_plugin_with_no_kind_or_kind_plugin_is_accepted() {
        assert!(PluginManifest::from_str(&plugin_with("")).is_ok());
        assert!(PluginManifest::from_str(&plugin_with("kind = \"plugin\"")).is_ok());
        assert!(PluginManifest::from_str(&plugin_with("requires = []")).is_ok());
    }

    /// **Another kind is refused by name**, even when the rest is a perfectly good plugin — the
    /// case this exists for: without it the field is an unknown key and the item installs AS a
    /// plugin.
    #[test]
    fn another_kind_is_refused_by_name() {
        let why = refusal(&plugin_with("kind = \"game-integration\""));
        assert!(
            why.contains("this item is a game-integration")
                && why.contains("installs plugins only"),
            "{why}"
        );
        assert!(refusal(&plugin_with("kind = 5")).contains("must be a string"));
    }

    /// **A real future item manifest gets the sentence, not a parse error.** This is the
    /// proposal's own `astra-item.toml` (astra-bepinex `docs/GAME-INTEGRATIONS.md` §4): no
    /// `[plugin]`, no `[entry]`, so the struct cannot deserialize — and the person must still be
    /// told to update Astra rather than that the file is broken.
    #[test]
    fn a_future_item_manifest_is_refused_for_its_kind_not_its_shape() {
        let item = "id = \"astra.peak\"\nkind = \"game-integration\"\nversion = \"1.0.0\"\n\
                    requires = [{ id = \"astra.unity-foundation\", range = \">=1.2, <2\" }]\n\
                    [target]\nruntime = \"unity-mono\"\nloader = \"bepinex5\"\n";
        let why = refusal(item);
        assert!(why.contains("this item is a game-integration"), "{why}");
        assert!(!why.contains("Failed to parse"), "{why}");
    }

    /// **A dependency this build cannot resolve is refused**: installing the item without it would
    /// look like success and work like nothing.
    #[test]
    fn a_non_empty_requires_is_refused() {
        let why = refusal(&plugin_with(
            "requires = [{ id = \"astra.unity-foundation\", range = \">=1.2\" }]",
        ));
        assert!(why.contains("cannot install dependencies"), "{why}");
        assert!(PluginManifest::from_str(&plugin_with("requires = \"astra.lib\"")).is_err());
    }

    /// **The struct path holds too**: a caller that deserializes directly and then validates is
    /// refused the same way (the `from_str` pre-check is not the only gate).
    #[test]
    fn validate_refuses_a_kind_on_a_directly_parsed_manifest() {
        let manifest: PluginManifest = toml::from_str(&plugin_with("kind = \"animset\"")).unwrap();
        let why = format!("{:#}", manifest.validate().expect_err("must be refused"));
        assert!(why.contains("this item is a animset"), "{why}");
    }

    fn target_refusal(target: &str) -> String {
        let content = format!(
            "[plugin]\nid = \"t\"\nname = \"T\"\nversion = \"1.0.0\"\ntarget = {target}\n\n\
             [entry]\ncommand = \"./bin/x\"\n"
        );
        refusal(&content)
    }

    fn target_of(target: &str) -> Vec<String> {
        let content = format!(
            "[plugin]\nid = \"t\"\nname = \"T\"\nversion = \"1.0.0\"\ntarget = {target}\n\n\
             [entry]\ncommand = \"./bin/x\"\n"
        );
        PluginManifest::from_str(&content).unwrap().plugin.target
    }

    #[test]
    fn target_absent_is_empty_and_game_keys_are_accepted() {
        let m = PluginManifest::from_str(&plugin_with("")).unwrap();
        assert!(m.plugin.target.is_empty());
        assert_eq!(
            target_of(r#"["3527290", "epic-fortnite", "gog-1207658930"]"#).len(),
            3
        );
        let sixteen: Vec<String> = (1..=16).map(|n| format!("\"{n}\"")).collect();
        assert_eq!(target_of(&format!("[{}]", sixteen.join(","))).len(), 16);
    }

    #[test]
    fn target_refuses_each_bad_entry_by_name() {
        let local = target_refusal(r#"["local-0123456789abcdef"]"#);
        assert!(
            local.contains("added by hand") && local.contains("local-0123456789abcdef"),
            "{local}"
        );
        for bad in [
            r#"["0620"]"#,
            r#"["4294967296"]"#,
            r#"["0"]"#,
            r#"["epic-Fortnite"]"#,
            r#"["gog-007"]"#,
            r#"[""]"#,
        ] {
            let why = target_refusal(bad);
            assert!(
                why.contains("not a game key a plugin may name") && why.contains("gog-<id>"),
                "{bad}: {why}"
            );
        }
        let many: Vec<String> = (1..=17).map(|n| format!("\"{n}\"")).collect();
        let why = target_refusal(&format!("[{}]", many.join(",")));
        assert!(why.contains("at most 16"), "{why}");
        let why = target_refusal(r#"["620", "620"]"#);
        assert!(why.contains("twice") && why.contains("620"), "{why}");
    }
}
