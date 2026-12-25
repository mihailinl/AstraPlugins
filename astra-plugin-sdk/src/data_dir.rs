// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

//! The folder for what a plugin saves: [`PluginContext::data_dir`](crate::PluginContext::data_dir).
//!
//! An update replaces the plugin's own folder, which is also its working
//! directory, so a sign-in or a history written there is gone with the next
//! version. Astra names a folder that updates leave alone in
//! [`PLUGIN_DATA_DIR_ENV`]. An Astra that predates it names none, and then the
//! folder is `astra-plugin-data/<plugin id>` among the user's local data:
//!
//! | | |
//! |---|---|
//! | Windows | `%LOCALAPPDATA%\astra-plugin-data\<id>` |
//! | macOS | `~/Library/Application Support/astra-plugin-data/<id>` |
//! | Linux | `~/.local/share/astra-plugin-data/<id>` (Astra passes no `XDG_DATA_HOME` on) |
//!
//! What was saved in that place moves over on the first start under an Astra
//! that names a folder. All three SDKs do the same, with the same paths.

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Environment variable naming the folder Astra keeps for this plugin.
pub const PLUGIN_DATA_DIR_ENV: &str = "ASTRA_PLUGIN_DATA_DIR";

/// The folder, there and ready to be written to.
pub(crate) fn resolve(plugin_id: &str) -> io::Result<PathBuf> {
    settle(
        std::env::var_os(PLUGIN_DATA_DIR_ENV),
        local_data().and_then(|base| own_place(&base, plugin_id)),
    )
}

/// `given`: what Astra names. `own`: the place without it.
fn settle(given: Option<OsString>, own: io::Result<PathBuf>) -> io::Result<PathBuf> {
    match given.map(PathBuf::from).filter(|dir| dir.is_absolute()) {
        Some(given) => {
            make(&given)?;
            Ok(match own {
                Ok(own) if own != given => move_over(own, given),
                _ => given,
            })
        }
        None => {
            let own = own?;
            make(&own)?;
            Ok(own)
        }
    }
}

/// Bring what was saved in `own` to `given`, and say which of the two to use.
///
/// The whole folder in one rename, so there is never half of it in each. Only
/// into an empty one: files already in `given` are the newer ones. If it cannot
/// be moved (another disk, a file held open on Windows), the plugin goes on
/// with the folder that has its data, and the next start tries again.
fn move_over(own: PathBuf, given: PathBuf) -> PathBuf {
    if is_empty(&own) || !is_empty(&given) {
        return given;
    }
    if std::fs::remove_dir(&given).is_ok() && std::fs::rename(&own, &given).is_ok() {
        return given;
    }
    // The empty folder goes back: Astra made it.
    let _ = make(&given);
    own
}

/// Nothing in it, or not there.
fn is_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
}

/// Create `dir` if it is missing, for this user alone.
pub(crate) fn make(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    match builder.create(dir) {
        // Another thread, a moment ago.
        Err(e) if e.kind() == ErrorKind::AlreadyExists && dir.is_dir() => Ok(()),
        made => made,
    }
}

fn own_place(base: &Path, plugin_id: &str) -> io::Result<PathBuf> {
    if matches!(plugin_id, "" | "." | "..") || plugin_id.contains(['/', '\\', ':', '\0']) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("no folder can be named after the plugin id {plugin_id:?}"),
        ));
    }
    Ok(base.join("astra-plugin-data").join(plugin_id))
}

fn local_data() -> io::Result<PathBuf> {
    let named = std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows));
    if let Some(dir) = named.map(PathBuf::from).filter(|dir| dir.is_absolute()) {
        return Ok(dir);
    }
    let home = std::env::home_dir()
        .filter(|home| home.is_absolute())
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "this user has no home folder"))?;
    Ok(home.join(if cfg!(windows) {
        r"AppData\Local"
    } else if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".local/share"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("astra-data-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn own(&self) -> PathBuf {
            own_place(&self.0, "my-plugin").unwrap()
        }
        fn given(&self) -> PathBuf {
            self.0.join("plugin-data/my-plugin/files")
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn save(dir: &Path, text: &str) {
        make(dir).unwrap();
        std::fs::write(dir.join("state.json"), text).unwrap();
    }
    fn saved(dir: &Path) -> String {
        std::fs::read_to_string(dir.join("state.json")).unwrap_or_default()
    }

    #[test]
    fn an_astra_that_names_no_folder_leaves_the_one_among_the_users_data() {
        let tmp = Tmp::new("none");
        for given in [None, Some("".into()), Some("relative/dir".into())] {
            let dir = settle(given, Ok(tmp.own())).unwrap();
            assert_eq!(dir, tmp.0.join("astra-plugin-data/my-plugin"));
            assert!(dir.is_dir());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(tmp.own()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }

    #[test]
    fn what_was_saved_before_moves_to_the_folder_astra_names_once() {
        let tmp = Tmp::new("move");
        save(&tmp.own(), "chats");
        make(&tmp.given()).unwrap();
        let given = || Some(tmp.given().into_os_string());
        assert_eq!(settle(given(), Ok(tmp.own())).unwrap(), tmp.given());
        assert_eq!(saved(&tmp.given()), "chats");
        assert!(!tmp.own().exists());
        // The person went back to an older Astra and saved there: the named folder is the one in use.
        save(&tmp.own(), "older");
        assert_eq!(settle(given(), Ok(tmp.own())).unwrap(), tmp.given());
        assert_eq!(
            (saved(&tmp.given()), saved(&tmp.own())),
            ("chats".into(), "older".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn what_cannot_be_moved_stays_in_use_where_it_is() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Tmp::new("stuck");
        save(&tmp.own(), "chats");
        make(&tmp.given()).unwrap();
        let parent = tmp.own().parent().unwrap().to_path_buf();
        let lock = |mode| {
            std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(mode)).unwrap()
        };
        lock(0o500);
        if std::fs::write(parent.join("root"), "").is_ok() {
            return; // root ignores the mode
        }
        let dir = settle(Some(tmp.given().into_os_string()), Ok(tmp.own())).unwrap();
        lock(0o700);
        assert_eq!((dir, saved(&tmp.own())), (tmp.own(), "chats".into()));
        assert!(tmp.given().is_dir());
    }

    #[test]
    fn an_id_never_leads_out_of_the_folder() {
        for id in ["", ".", "..", "../x", "a/b", r"a\b", "C:"] {
            assert!(own_place(Path::new("/data"), id).is_err(), "{id}");
        }
        // Nor is it asked for when Astra names one.
        let tmp = Tmp::new("id");
        let bad = own_place(&tmp.0, "..");
        assert_eq!(
            settle(Some(tmp.given().into_os_string()), bad).unwrap(),
            tmp.given()
        );
    }
}
