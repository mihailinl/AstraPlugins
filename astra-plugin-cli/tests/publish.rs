//! `publish` as a process: what `--json` prints, and the ways of asking that
//! must leave the repository and `origin` as they were.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A committed, pushed plugin with a release workflow, not tagged, whose
/// `origin` is a bare repository beside it.
fn plugin(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("astra-publish-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(dir.join(".github/workflows")).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        "[plugin]\nid = \"chess\"\nname = \"Chess\"\nversion = \"0.1.0\"\n\
         description = \"Plays chess against a local bot\"\n\n\
         [entry]\ncommand = \"./chess\"\n\n[capabilities]\ntools = true\n",
    )
    .unwrap();
    std::fs::write(dir.join("chess"), "#!/bin/sh\n").unwrap();
    std::fs::write(
        dir.join(".github/workflows/release.yml"),
        "on:\n  push:\n    tags: [\"v*\"]\n",
    )
    .unwrap();
    let origin = base.join("origin.git");
    git(&base, &["init", "-q", "--bare", origin.to_str().unwrap()]);
    git(&dir, &["init", "-q"]);
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&dir, &["config", k, v]);
    }
    git(&dir, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "plugin"]);
    git(&dir, &["push", "-q", "-u", "origin", "HEAD"]);
    dir
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn astra_plugin(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_astra-plugin"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn assert_nothing_tagged(dir: &Path) {
    assert_eq!(git(dir, &["tag", "--list"]), "");
    assert_eq!(git(dir, &["ls-remote", "--tags", "origin"]), "");
}

fn remove(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

#[test]
fn a_dry_run_in_json_mode_prints_one_document() {
    let dir = plugin("json");
    // A bundle beside the plugin, so the dry run verifies one.
    let built = astra_plugin(&dir, &["build", ".", "--no-sign", "--target", "noarch"]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let out = astra_plugin(&dir, &["publish", ".", "--dry-run", "--json"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let doc: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not one document ({e}):\n{stdout}"));
    assert_eq!(doc["command"], "publish");
    assert_nothing_tagged(&dir);
    remove(&dir);
}

#[test]
fn print_url_and_notify_tag_and_push_nothing() {
    let dir = plugin("page-only");
    for flag in ["--print-url", "--notify"] {
        // `--notify` opens a browser unless told only to print.
        let mut args = vec!["publish", ".", "--repo", "you/chess", "--print-url"];
        if flag != "--print-url" {
            args.push(flag);
        }
        let out = astra_plugin(&dir, &args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("repo=you/chess&tag=v0.1.0"));
    }
    assert_nothing_tagged(&dir);
    remove(&dir);
}

#[test]
fn a_local_check_that_fails_stops_before_any_tag() {
    let dir = plugin("broken");
    let manifest = std::fs::read_to_string(dir.join("plugin.toml")).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        manifest.replace("\"chess\"", "\"official\""),
    )
    .unwrap();
    git(&dir, &["commit", "-q", "-a", "-m", "broken"]);
    git(&dir, &["push", "-q"]);
    let out = astra_plugin(
        &dir,
        &[
            "publish",
            ".",
            "--repo",
            "you/chess",
            "--yes",
            "--tag",
            "v0.1.0",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_nothing_tagged(&dir);
    remove(&dir);
}

#[test]
fn a_repo_other_than_origin_is_not_tagged_into() {
    let dir = plugin("mismatch");
    git(
        &dir,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/you/chess.git",
        ],
    );
    let out = astra_plugin(&dir, &["publish", ".", "--repo", "other/chess", "--yes"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("`origin` is you/chess"), "{err}");
    assert_eq!(git(&dir, &["tag", "--list"]), "");
    remove(&dir);
}

/// Before the tag exists the same warning still stops, because the version is
/// not spent yet.
#[test]
fn a_warning_stops_a_release_that_is_not_out_yet() {
    let dir = plugin("warned-new");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"chess\"\nversion = \"9.9.9\"\n",
    )
    .unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "drift"]);
    git(&dir, &["push", "-q"]);
    let out = astra_plugin(&dir, &["publish", ".", "--repo", "you/chess", "--yes"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_nothing_tagged(&dir);
    remove(&dir);
}
