use std::path::PathBuf;

use astra_plugin_manifest::{ALL_PERMISSIONS, Permission, PluginManifest};

use super::*;

/// A plugin directory holding `files`, and its manifest with `extra` under
/// `[plugin]`.
fn plugin(tag: &str, extra: &str, files: &[(&str, &str)]) -> (PathBuf, PluginManifest) {
    let dir = std::env::temp_dir().join(format!("astra-author-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let manifest = format!(
        "[plugin]\nid = \"one\"\nname = \"One\"\nversion = \"1.0.0\"\n\n[entry]\ncommand = \"one\"\n\n{extra}"
    );
    fs::write(dir.join("plugin.toml"), &manifest).unwrap();
    for (path, text) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    (dir, toml::from_str(&manifest).unwrap())
}

fn codes(tag: &str, extra: &str, files: &[(&str, &str)]) -> Vec<&'static str> {
    let (dir, m) = plugin(tag, extra, files);
    let found = findings(&dir, &m).into_iter().map(|f| f.0).collect();
    let _ = fs::remove_dir_all(&dir);
    found
}

#[test]
fn the_readme_limit_is_in_bytes_and_inclusive() {
    let at = "a".repeat(MAX_README_BYTES);
    assert!(codes("at", "", &[("README.md", &at)]).is_empty());
    assert_eq!(codes("over", "", &[("README.md", &format!("{at}a"))]), ["N_README_REWRITTEN"]);
    // Two bytes a letter: under the limit in characters, over it in bytes.
    let wide = "é".repeat(MAX_README_BYTES / 2 + 1);
    assert_eq!(codes("wide", "", &[("README.md", &wide)]), ["N_README_REWRITTEN"]);
    // CRLF is measured as the registry measures it, as LF.
    let crlf = "abc\r\n".repeat(MAX_README_BYTES / 4);
    assert!(codes("crlf", "", &[("README.md", &crlf)]).is_empty());
}

#[test]
fn a_readme_with_no_english_is_named_and_a_bilingual_one_is_not() {
    let russian = "# Плагин\n\nЭтот плагин бросает кости и пишет результат в разговор, когда вы просите.\n\n\
                   ```\ncargo build --release --workspace --all-targets --all-features\n```\n\n\
                   Смотрите https://example.com/a/very/long/address/of/the/documentation/page\n";
    assert_eq!(codes("ru", "", &[("README.md", russian)]), ["W_README_NOT_ENGLISH"]);
    let both = format!("{russian}{}\n\nThis plugin rolls dice and posts the result back.\n", russian);
    assert!(codes("both", "", &[("README.md", &both)]).is_empty());
    assert!(codes("short", "", &[("README.md", "# Кости\n")]).is_empty());
}

#[test]
fn reasons_and_literal_labels_in_another_script_are_named() {
    let extra = "[permissions]\nclient = { reason = \"Отвечает в чате\" }\n\n[config]\n\
                 schema = '''{\"type\":\"object\",\"properties\":{\
                 \"token\":{\"type\":\"string\",\"title\":\"Токен бота\"},\
                 \"ok\":{\"type\":\"string\",\"title\":\"$config.ok\",\"enum\":[\"Русский\"]}}}'''\n";
    let (dir, m) = plugin("text", extra, &[]);
    let found = findings(&dir, &m);
    let codes: Vec<_> = found.iter().map(|f| f.0).collect();
    assert_eq!(codes, ["W_PERMISSION_REASON_NOT_ENGLISH", "W_CONFIG_LABEL_NOT_ENGLISH"]);
    assert!(found[1].1.contains("for: token."), "{}", found[1].1);
}

const SPEAK: &str = "[permissions]\nsend_chat_message = { reason = \"Dictation\" }\n";
const UNUSED: [&str; 1] = ["W_PERMISSION_LOOKS_UNUSED"];

#[test]
fn a_permission_nothing_asks_for_looks_unused_in_each_language() {
    for (tag, path, idle, calling) in [
        ("rs", "src/main.rs", "use astra_plugin_sdk::prelude::*;", "host.send_chat_message(t, c, false)"),
        ("py", "src/plugin.py", "from astra_plugin_sdk import AstraPlugin", "self.host.send_chat_message(t)"),
        ("ts", "src/plugin.ts", "import {} from \"astra-plugin-sdk\";", "ctx.sendChatMessage(t)"),
    ] {
        assert_eq!(codes(tag, SPEAK, &[(path, idle)]), UNUSED, "{tag}");
        let used = format!("{idle}\n{calling}");
        assert!(codes(tag, SPEAK, &[(path, &used)]).is_empty(), "{tag}");
    }
}

/// `doctor` asks for the permission a declared capability needs; this must not ask to remove it.
#[test]
fn what_a_declared_capability_needs_is_not_called_unused() {
    let extra = format!("[capabilities]\nclient = true\n\n{SPEAK}");
    assert!(codes("needed", &extra, &[("src/main.py", "import astra_plugin_sdk")]).is_empty());
}

#[test]
fn silence_when_the_call_may_be_where_this_cannot_read() {
    let sdk = ("src/main.py", "import astra_plugin_sdk");
    assert!(codes("binary", SPEAK, &[("bin/plugin", "\u{0}ELF")]).is_empty());
    assert!(codes("ui-only", SPEAK, &[("ui/panel.js", "render()")]).is_empty());
    let raw = ("src/raw.py", "getattr(PluginHostServiceStub(c), name)()");
    assert!(codes("raw", SPEAK, &[sdk, raw]).is_empty());
    let big = "x".repeat(MAX_FILE_BYTES as usize + 1);
    assert!(codes("big", SPEAK, &[sdk, ("src/big.js", &big)]).is_empty());
    let shared = "[dependencies]\nastra-plugin-sdk = \"0.7\"\nshared = { path = \"../shared\" }\n";
    assert!(codes("cargo", SPEAK, &[sdk, ("Cargo.toml", shared)]).is_empty());
    let npm = "{\"dependencies\":{\"shared\":\"file:../shared\"}}";
    assert!(codes("npm", SPEAK, &[sdk, ("package.json", npm)]).is_empty());
    // The SDK itself, by path, is the normal shape of an example.
    let own = "[dependencies]\nastra-plugin-sdk = { path = \"../../astra-plugin-sdk\" }\n";
    assert_eq!(codes("own", SPEAK, &[sdk, ("Cargo.toml", own)]), UNUSED);
    // Other people's code and build output name calls the plugin never makes.
    let skipped = [
        sdk,
        ("node_modules/a/i.js", "sendChatMessage"),
        ("vendor/a.rs", "send_chat_message"),
        ("target/a.rs", "send_chat_message"),
        ("dist/a.js", "sendChatMessage"),
        ("src/plugin_pb2_grpc.py", "PluginHostService"),
        ("README.md", "send_chat_message"),
    ];
    assert_eq!(codes("skipped", SPEAK, &skipped), UNUSED);
    // `build` below the root is the author's own module.
    let module = ("src/build/a.py", "host.send_chat_message(x)");
    assert!(codes("module", SPEAK, &[sdk, module]).is_empty());
}

#[cfg(unix)]
#[test]
fn a_linked_source_directory_means_silence() {
    let (dir, m) = plugin("link", SPEAK, &[("src/main.py", "import astra_plugin_sdk")]);
    std::os::unix::fs::symlink(std::env::temp_dir(), dir.join("shared")).unwrap();
    assert!(findings(&dir, &m).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

/// A new permission has to be given its calls, or left out on purpose.
#[test]
fn every_permission_is_mapped_or_left_out() {
    // The SDKs subscribe by themselves from a handler's declaration; the other
    // two gate no call.
    let left_out = [Permission::SubscribeEvents, Permission::DomAccess, Permission::Client];
    for p in ALL_PERMISSIONS {
        let mapped = USES.iter().any(|(q, _)| q == p);
        assert!(mapped != left_out.contains(p), "{}", p.id());
    }
}

/// A renamed SDK method would turn every plugin that uses it into a warning.
#[test]
fn the_mapped_names_are_methods_the_three_sdks_have() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let read = |p: &str| fs::read_to_string(root.join(p)).unwrap();
    let rust = read("astra-plugin-sdk/src/host_client.rs");
    let python = read("astra-plugin-sdk-python/astra_plugin_sdk/host_client.py");
    let ts = read("astra-plugin-sdk-ts/src/host-client.ts");
    for (p, names) in USES {
        if *p == Permission::ReceiveAttachments {
            continue;
        }
        let snake = names[0];
        let camel = names.iter().find(|n| {
            n.starts_with(char::is_lowercase) && n.contains(char::is_uppercase)
        });
        let camel = camel.copied().unwrap_or(snake);
        assert!(rust.contains(&format!("fn {snake}(")), "rust {snake}");
        assert!(python.contains(&format!("def {snake}(")), "python {snake}");
        assert!(ts.contains(&format!("{camel}(")), "ts {camel}");
    }
}
