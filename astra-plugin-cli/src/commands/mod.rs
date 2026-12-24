pub mod author_warnings;
pub mod build;
pub mod create;
pub mod dev;
pub mod doctor;
pub mod fix;
pub mod init_ci;
pub mod keygen;
pub mod locale;
pub mod logs;
pub mod publish;
pub mod release;
pub mod sign;
pub mod test;
pub mod validate;
pub mod verify;
pub mod version;

/// Which permission a capability cannot work without: declaring the capability does not grant it.
/// `doctor` asks for it, `check --fix` adds it, the scaffold writes it, and `check` never calls it
/// unused while the capability is declared.
pub(crate) const CAPABILITY_NEEDS: &[(&str, &str)] = &[
    ("triggers", "fire_trigger"),
    ("event_handlers", "subscribe_events"),
    ("client", "send_chat_message"),
    ("ui_contributions", "push_to_ui"),
];
