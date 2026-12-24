use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::types::{Allowlist, ChatKey, Entry};

/// Persistent state — who the bot belongs to, and which Astra conversation each
/// Telegram chat is talking into.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotState {
    /// The Telegram user this bot answers, as a version before 0.6.4 learned it, and consulted
    /// **only while *Allowed users* is empty**. Filling that field in forgets it
    /// ([`BotState::owned_by_the_settings`]); no message ever sets it.
    ///
    /// It is what keeps "the bot serves every chat you write in" from also
    /// meaning "the bot serves every stranger who finds it". Version 0.2 bound
    /// itself to one CHAT for the same reason; binding to the person instead is
    /// what lets that person have as many chats as they like without opening the
    /// bridge to anybody else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_user_id: Option<u64>,

    /// The single chat version 0.2 bound itself to.
    ///
    /// A private chat has its person's own id, which is how that person is known as the owner; a
    /// group's names nobody. Never written again, except to forget it with the owner.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub chat_id: i64,

    /// Version 0.2's single conversation, drained into `conversations` by
    /// [`BotState::load`] and never written again — see the migration there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    conversation_id: Option<String>,

    /// The Astra conversation each Telegram chat is writing into, as the daemon
    /// resolved it — learned from the reply stream, not chosen here. A chat with
    /// no row opens a fresh conversation on its next message (a first message,
    /// or `/new`).
    ///
    /// Keyed by [`ChatKey`]'s string form, because JSON object keys are strings.
    /// A key this build cannot read is kept and ignored rather than dropped: it
    /// costs nothing, and rewriting somebody's file to remove a row it did not
    /// understand is how a state file loses data.
    #[serde(default)]
    pub conversations: BTreeMap<String, String>,

    /// Chats whose next message should also **name** the Telegram topic it is
    /// written in.
    ///
    /// Set by `/new` (on the topic it just opened, which Telegram made it name
    /// before there was anything to name it after) and by `/clear` (on the topic
    /// it was typed in, whose conversation starts over and whose name should say
    /// so). Nothing else puts a chat in here, which is what keeps the bridge from
    /// renaming a topic somebody made and named themselves.
    ///
    /// Persisted because the two halves are separate events: a restart between
    /// the command and the message that answers it would otherwise leave the
    /// topic called "New chat" for good.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub awaiting_title: BTreeSet<String>,

    /// People a manager let in from Telegram with `/allow`: **guests**. A guest may talk to
    /// Astra in any chat, like an entry in *Allowed users*, and may not manage the list or take
    /// `/screenshot` ([`crate::bot`]'s `may_manage`).
    ///
    /// Each guest remembers who let them in, and counts only while that person can still
    /// manage: take somebody out of *Allowed users* and the guests they added go with them.
    ///
    /// Kept here, beside the owner, and not in the plugin's settings, because a plugin can read
    /// its settings and cannot write them (`PluginHostService` has `GetPluginSelfConfig` and no
    /// setter). `/who` is where they are seen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    guests: Vec<Guest>,

    /// The state file could not be read, so who owned this bot is unknown. Nobody
    /// is answered until *Allowed users* is set. Kept so that the log can say why.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owner_lost: bool,
}

/// One person let in with `/allow`, and who let them in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Guest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// Lowercase, without `@`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// The manager's Telegram user id.
    pub added_by: u64,
    /// The manager's username then, for a manager *Allowed users* names by username.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_by_name: Option<String>,
}

impl Guest {
    pub fn new(entry: Entry, added_by: u64, added_by_name: Option<&str>) -> Self {
        let (id, username) = match entry {
            Entry::Id(id) => (Some(id), None),
            Entry::Username(name) => (None, Some(name)),
        };
        Self {
            id,
            username,
            added_by,
            added_by_name: added_by_name.map(str::to_lowercase),
        }
    }

    fn entry(&self) -> Option<Entry> {
        self.id
            .map(Entry::Id)
            .or_else(|| self.username.clone().map(Entry::Username))
    }
}

/// Whether this account manages the bot: the people *Allowed users* names when it is set, the
/// owner when it is empty. The one rule, for a message's sender and for a guest's sponsor alike.
pub fn manages(settings: &Allowlist, owner: Option<u64>, id: u64, username: Option<&str>) -> bool {
    if settings.is_empty() {
        owner == Some(id)
    } else {
        settings.admits(id, username)
    }
}

/// What a change to the guest list came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Done,
    Unchanged,
    /// Changed for now, and not written to disk: it will not survive a restart.
    NotSaved,
}

fn is_zero(id: &i64) -> bool {
    *id == 0
}

/// Where the version before this one kept `path`: the same place in `<plugin folder>.old`.
fn previous_version_of(path: &Path) -> Option<PathBuf> {
    let bin = path.parent()?;
    let install = bin.parent()?;
    let mut old = install.file_name()?.to_os_string();
    old.push(".old");
    Some(
        install
            .with_file_name(old)
            .join(bin.file_name()?)
            .join(path.file_name()?),
    )
}

/// Take the previous version's state over, unless this version already has its own.
///
/// A file that is there and cannot be taken over is marked as such (`owner_lost`): there WAS an
/// owner, and nobody knows who.
fn carry_over(previous: &Path, path: &Path) {
    if path.symlink_metadata().is_ok() || previous.symlink_metadata().is_err() {
        return;
    }
    let next = path.with_extension("json.carried");
    let taken = std::fs::copy(previous, &next).and_then(|_| std::fs::rename(&next, path));
    if let Err(e) = taken {
        warn!(
            "Could not take over the previous version's state ({e}); nobody is answered until Allowed users is set"
        );
        let _ = std::fs::remove_file(&next);
        BotState {
            owner_lost: true,
            ..BotState::default()
        }
        .save(path);
    }
}

impl BotState {
    /// Path to the state file (next to the executable).
    pub fn state_file_path() -> PathBuf {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        exe_dir.join("state.json")
    }

    /// The state this plugin starts with, the previous version's included.
    ///
    /// **An update replaces the plugin's folder, and this file is in it.** Astra carries over only
    /// its own `config.json` and `state.json` from the top of the folder, so up to 0.6.3 every
    /// update forgot the owner, the guests and the chats. While the new
    /// version starts, Astra still holds the old folder beside it as `<id>.old` (it is what a failed
    /// start goes back to) and deletes it once the plugin has registered. So this runs before that.
    pub fn at_start(path: &Path) -> Self {
        if let Some(previous) = previous_version_of(path) {
            carry_over(&previous, path);
        }
        Self::load(path)
    }

    /// The settings name who may use the bot, so what an earlier version learned about its owner
    /// is over for good: it may have been a stranger, and emptying the field again must not hand
    /// them the bot back.
    pub fn owned_by_the_settings(&mut self, path: &Path) {
        if self.owner_user_id.is_none() && self.chat_id == 0 && !self.owner_lost {
            return;
        }
        info!("Allowed users is set: the owner learned earlier is forgotten");
        self.owner_user_id = None;
        self.chat_id = 0;
        self.owner_lost = false;
        self.save(path);
    }

    /// Load state from disk, or return default.
    ///
    /// **Version 0.2's one conversation becomes version 0.3's row for the chat
    /// it belonged to.** Nothing is lost in an update: the chat the bridge was
    /// bound to carries on in the same Astra conversation, with the same memory,
    /// and the user sees no break. (Version 0.1's `topic_map` was dropped on the
    /// way to 0.2 — the ids in it were never real, because the calls that minted
    /// them were refused — and serde ignores the field this build no longer
    /// knows.)
    pub fn load(path: &Path) -> Self {
        let mut state = match std::fs::read_to_string(path) {
            Ok(data) => match serde_json::from_str::<BotState>(&data) {
                Ok(state) => state,
                Err(e) => {
                    // Kept for whoever looks, and never read again; the bot answers nobody
                    // until it is told who may use it (`owner_lost`).
                    let broken = path.with_extension("json.broken");
                    warn!(
                        "Failed to parse state file ({e}); kept it as {} — nobody is \
                         answered until Allowed users is set",
                        broken.display()
                    );
                    let _ = std::fs::rename(path, &broken);
                    let state = BotState {
                        owner_lost: true,
                        ..BotState::default()
                    };
                    state.save(path);
                    state
                }
            },
            Err(_) => {
                info!("No state file found, starting fresh");
                BotState::default()
            }
        };

        if let Some(conversation) = state.conversation_id.take() {
            if state.chat_id != 0 {
                let key = ChatKey::new(state.chat_id, None).to_string();
                info!("Carrying the 0.2 conversation {conversation} over as chat {key}'s");
                state.conversations.entry(key).or_insert(conversation);
            }
            // Written back so the migration happens once, and so the drained
            // field leaves the file rather than sitting there reading like state.
            state.save(path);
        }

        state
    }

    /// Save state to disk.
    ///
    /// Written beside the file and renamed over it, so a full disk or a crash mid-write leaves
    /// the last good file rather than an empty one — an empty file is a bot that has forgotten
    /// its owner. `false` when nothing was written.
    pub fn save(&self, path: &Path) -> bool {
        let data = serde_json::to_string_pretty(self).unwrap_or_default();
        // A name of its own per write: two saves at once (the tests run in parallel) must not
        // rename each other's half-written file.
        static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let next = path.with_extension(format!("json.{}.{n}.next", std::process::id()));
        let written = std::fs::write(&next, data).and_then(|()| std::fs::rename(&next, path));
        if let Err(e) = written {
            warn!("Failed to save state: {e}");
            let _ = std::fs::remove_file(&next);
            return false;
        }
        true
    }

    /// The Astra conversation this chat is talking into, if it has one.
    pub fn conversation_of(&self, chat: ChatKey) -> Option<String> {
        self.conversations.get(&chat.to_string()).cloned()
    }

    /// Remember (or forget) the conversation one chat writes into, and persist
    /// it. A no-op when nothing changed, so the common case — every reply chunk
    /// carrying the id this chat already holds — costs no disk write.
    pub fn set_conversation(&mut self, chat: ChatKey, conversation_id: Option<String>) {
        let key = chat.to_string();
        let changed = match &conversation_id {
            Some(id) => self.conversations.insert(key, id.clone()).as_deref() != Some(id.as_str()),
            None => self.conversations.remove(&key).is_some(),
        };
        if changed {
            self.save(&Self::state_file_path());
        }
    }

    /// Should this chat's next message name the topic it is in?
    pub fn awaits_title(&self, chat: ChatKey) -> bool {
        self.awaiting_title.contains(&chat.to_string())
    }

    /// Mark (or unmark) this chat as waiting for its topic's name, and persist
    /// it. A no-op when nothing changed, like [`Self::set_conversation`].
    pub fn set_awaiting_title(&mut self, chat: ChatKey, awaiting: bool) {
        let key = chat.to_string();
        let changed = if awaiting {
            self.awaiting_title.insert(key)
        } else {
            self.awaiting_title.remove(&key)
        };
        if changed {
            self.save(&Self::state_file_path());
        }
    }

    /// The guests that count now: those whose sponsor still manages the bot.
    pub fn guests(&self, settings: &Allowlist) -> Allowlist {
        let mut list = Allowlist::default();
        for guest in &self.guests {
            let sponsor = guest.added_by_name.as_deref();
            if manages(settings, self.owner_user_id, guest.added_by, sponsor)
                && let Some(entry) = guest.entry()
            {
                list.insert(entry);
            }
        }
        list
    }

    /// Forget the guests whose sponsor no longer manages the bot, and persist it.
    pub fn prune_guests(&mut self, settings: &Allowlist) {
        let owner = self.owner_user_id;
        let before = self.guests.len();
        self.guests
            .retain(|g| manages(settings, owner, g.added_by, g.added_by_name.as_deref()));
        if self.guests.len() != before {
            self.save(&Self::state_file_path());
        }
    }

    /// Let one more person in, and persist it.
    pub fn allow(&mut self, guest: Guest) -> Change {
        if self.guests.iter().any(|g| g.entry() == guest.entry()) {
            return Change::Unchanged;
        }
        self.guests.push(guest);
        self.saved()
    }

    /// Take one person off the guest list, and persist it.
    pub fn deny(&mut self, entry: &Entry) -> Change {
        let before = self.guests.len();
        self.guests.retain(|g| g.entry().as_ref() != Some(entry));
        if self.guests.len() == before {
            return Change::Unchanged;
        }
        self.saved()
    }

    fn saved(&self) -> Change {
        if self.save(&Self::state_file_path()) {
            Change::Done
        } else {
            Change::NotSaved
        }
    }

    /// Remember the person this bot answers, and persist it.
    pub fn set_owner(&mut self, user_id: u64) {
        if self.owner_user_id == Some(user_id) {
            return;
        }
        self.owner_user_id = Some(user_id);
        self.save(&Self::state_file_path());
    }
}

/// A state fixture for the tests in this crate, which live in two modules: the
/// migration below, and [`crate::bot`]'s tests of who may talk to the bot. It is
/// here rather than there because `conversation_id` is private on purpose — it is
/// drained by `load` and read nowhere else — and a struct literal outside this
/// module cannot name it even to skip it.
#[cfg(test)]
impl BotState {
    pub(crate) fn bound(owner_user_id: Option<u64>, chat_id: i64) -> Self {
        Self {
            owner_user_id,
            chat_id,
            conversation_id: None,
            conversations: BTreeMap::new(),
            awaiting_title: BTreeSet::new(),
            guests: Vec::new(),
            owner_lost: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temp path nothing else in this test run is using.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "astra-telegram-state-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("a temp directory");
        dir.join("state.json")
    }

    /// An install folder and the one before it, as Astra lays them out during an update.
    fn update(name: &str, before: Option<&str>) -> (PathBuf, PathBuf) {
        let plugins = scratch(name).with_file_name("plugins");
        let _ = std::fs::remove_dir_all(&plugins);
        let path = plugins.join("telegram-client/bin/state.json");
        let previous = plugins.join("telegram-client.old/bin/state.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if let Some(text) = before {
            std::fs::create_dir_all(previous.parent().unwrap()).unwrap();
            std::fs::write(&previous, text).unwrap();
        }
        (path, previous)
    }

    /// Up to 0.6.3 the bot came up without an owner after every update.
    #[test]
    fn an_update_keeps_the_owner_the_guests_and_the_chats() {
        let mut before = BotState {
            owner_user_id: Some(42),
            chat_id: 42,
            ..BotState::default()
        };
        before
            .conversations
            .insert("42".into(), "a-conversation".into());
        before
            .guests
            .push(Guest::new(Entry::Id(7), 42, Some("Owner")));
        let (path, previous) = update("update", Some(&serde_json::to_string(&before).unwrap()));
        let after = BotState::at_start(&path);
        assert_eq!(after.owner_user_id, Some(42));
        assert_eq!(after.conversations, before.conversations);
        assert_eq!(after.guests.len(), 1);
        assert!(
            previous.exists(),
            "a failed start goes back to the old folder as it was"
        );
    }

    #[test]
    fn what_this_version_already_has_is_never_replaced() {
        let (path, _) = update("own", Some(r#"{"owner_user_id": 1}"#));
        std::fs::write(&path, r#"{"owner_user_id": 2}"#).unwrap();
        BotState::at_start(&path);
        assert_eq!(BotState::load(&path).owner_user_id, Some(2));
    }

    #[test]
    fn a_first_install_has_nothing_to_take_over() {
        let (path, _) = update("first", None);
        BotState::at_start(&path);
        assert!(!path.exists());
        assert!(!BotState::load(&path).owner_lost);
    }

    /// There was an owner and nobody can say who: nobody may become one by writing first.
    #[test]
    fn a_state_that_cannot_be_taken_over_closes_the_bot() {
        let (path, previous) = update("unreadable", None);
        std::fs::create_dir_all(&previous).unwrap(); // a folder where the file should be
        BotState::at_start(&path);
        assert!(BotState::load(&path).owner_lost);

        let (path, _) = update("broken", Some("{"));
        BotState::at_start(&path);
        assert!(BotState::load(&path).owner_lost);
    }

    /// An install that was bound to one chat keeps its conversation, and its
    /// memory, rather than starting over on the first message after an update.
    #[test]
    fn version_0_2_s_one_conversation_becomes_that_chat_s_row() {
        let path = scratch("migration");
        std::fs::write(
            &path,
            "{\"chat_id\":811091354,\
             \"conversation_id\":\"7fd22c5b-0000-0000-0000-000000000001\"}",
        )
        .expect("writing the fixture");

        let state = BotState::load(&path);
        assert_eq!(
            state
                .conversation_of(ChatKey::new(811091354, None))
                .as_deref(),
            Some("7fd22c5b-0000-0000-0000-000000000001"),
        );
        assert_eq!(state.chat_id, 811091354, "the old binding still gates");

        // And the migration is written back, so it happens once rather than on
        // every start — with the drained field gone from the file.
        let written = std::fs::read_to_string(&path).expect("the file was rewritten");
        assert!(!written.contains("conversation_id"), "{written}");
        assert!(written.contains("811091354"), "{written}");

        let _ = std::fs::remove_file(&path);
    }

    /// A forum topic is its own chat, and the group it is in is not the same row.
    #[test]
    fn a_chat_and_one_of_its_topics_are_different_rows() {
        let mut state = BotState::default();
        let group = ChatKey::new(-1001, None);
        let topic = ChatKey::new(-1001, Some(57));

        state.conversations.insert(group.to_string(), "a".into());
        state.conversations.insert(topic.to_string(), "b".into());

        assert_eq!(state.conversation_of(group).as_deref(), Some("a"));
        assert_eq!(state.conversation_of(topic).as_deref(), Some("b"));
        assert_eq!(topic.to_string(), "-1001:57");
        assert_eq!("-1001:57".parse::<ChatKey>(), Ok(topic));
        assert_eq!("-1001".parse::<ChatKey>(), Ok(group));
    }

    /// A topic marked for naming is still marked after a restart — the command
    /// and the message that names the topic are two separate events, and the one
    /// in between is what loses a flag that only lived in memory.
    #[test]
    fn a_topic_waiting_for_its_name_survives_a_restart() {
        let path = scratch("awaiting-title");
        let topic = ChatKey::new(-1001, Some(57));

        let mut state = BotState::default();
        state.awaiting_title.insert(topic.to_string());
        state.save(&path);

        let mut reloaded = BotState::load(&path);
        assert!(reloaded.awaits_title(topic));
        assert!(
            !reloaded.awaits_title(ChatKey::new(-1001, None)),
            "one topic, not the group it is in"
        );

        reloaded.awaiting_title.remove(&topic.to_string());
        reloaded.save(&path);
        let written = std::fs::read_to_string(&path).expect("the file is there");
        assert!(
            !written.contains("awaiting_title"),
            "an empty set leaves the file rather than sitting in it: {written}"
        );

        let _ = std::fs::remove_file(&path);
    }

    /// `/new` forgets one chat's conversation and leaves every other chat alone.
    /// The whole of `/new` is this line, so a bug here is `/new` clearing the
    /// wrong chat's memory.
    #[test]
    fn forgetting_one_chat_leaves_the_others() {
        let mut state = BotState::default();
        let mine = ChatKey::new(1, None);
        let theirs = ChatKey::new(2, None);
        state.conversations.insert(mine.to_string(), "a".into());
        state.conversations.insert(theirs.to_string(), "b".into());

        state.set_conversation(mine, None);

        assert_eq!(state.conversation_of(mine), None);
        assert_eq!(state.conversation_of(theirs).as_deref(), Some("b"));
    }
}
