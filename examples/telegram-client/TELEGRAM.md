# Telegram files and developer controls

## Photos and documents (opt-in)

Turn on **Photos and documents** in Telegram Bot settings for private
administrator chats. Guests and groups cannot use this transfer path.
Incoming photos (largest available size) and documents up to 20 MB stay
in `~/Astra-Telegram-Inbox` until you delete them. The plugin gives Astra
the local path and caption as text. Opening the file requires a local
file tool. Albums arrive one item at a time.

Keep only files you intend to share in `~/Pictures/Astra`,
`~/Documents/Astra-Telegram` or the equivalents under `~/Изображения`
and `~/Документы`. Use unique names. The assistant can send files from
these folders through `telegram_send_file` or a file reply. With a numeric
administrator ID, a tool call from the linked Astra conversation on the
desktop can send to Telegram too. A username grants that route only
during a private administrator turn. Keep the setting off if you do not
want model-driven uploads.

Use `/file filename.ext` for the original (up to 48 MB). Automatic replies
send JPEG and PNG files under 10 MB as photos. A temporary ellipsis
indicates that an attachment request is being processed.

## Developer controls

In a private administrator chat, use `/dev` for the inline menu. Each
confirmation is tied to one user, topic and message and expires after 90
seconds. Answer with the buttons. Other requests in that chat wait for
the current operation. Other chats continue independently.

Project jobs are disabled until you set a numeric administrator ID and an
absolute directory for a **trusted** Rust project on Linux. Only that ID
can request these jobs. No chat argument becomes a command or a path.

- `/tests` and `/build` run Cargo with a locked dependency graph and offline
  resolution. They execute project code with your account's permissions.
  Offline resolution does not sandbox tests or build scripts.
- `/diff` compares tracked files against HEAD. Untracked files are excluded.
- Jobs use Git, Cargo and GNU timeout under /usr/bin. The limit is 15
  minutes. Results include a short status, error tail on failure and
  output as a document up to 4 MB. Logs and diffs may contain secrets.
- With file transfers enabled, long assistant answers and diffs are sent
  as documents with a preview. The assistant stream exposes text, not
  independent job exit codes.
- A keyword check asks before forwarding likely delete, overwrite or push
  requests. This can miss requests or flag harmless ones. Keep Astra's own
  approvals enabled. Plugins cannot answer those approval dialogs.
