//! `publish --dry-run --json` is one JSON document. It was three things: the
//! `check` document, `verify`'s prose for each bundle beside the plugin, and
//! `publish`'s own.

use std::process::Command;

#[test]
fn a_dry_run_in_json_mode_prints_one_document() {
    let dir = std::env::temp_dir().join(format!("astra-publish-json-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        "[plugin]\nid = \"chess\"\nname = \"Chess\"\nversion = \"0.1.0\"\n\
         description = \"Plays chess against a local bot\"\n\n\
         [entry]\ncommand = \"./chess\"\n\n[capabilities]\ntools = true\n",
    )
    .unwrap();
    std::fs::write(dir.join("chess"), "#!/bin/sh\n").unwrap();
    let astra_plugin = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_astra-plugin"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
    };
    // A bundle beside the plugin, so the dry run verifies one.
    let built = astra_plugin(&["build", ".", "--no-sign", "--target", "noarch"]);
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));

    let out = astra_plugin(&["publish", ".", "--dry-run", "--json"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let doc: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not one document ({e}):\n{stdout}"));
    assert_eq!(doc["command"], "publish");
    let _ = std::fs::remove_dir_all(&dir);
}
