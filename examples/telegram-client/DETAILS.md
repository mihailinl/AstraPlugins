# Telegram Bot: the details

What the [plugin's page](README.md) leaves out. The catalogue keeps the first
16 KiB of `README.md`, so what a person needs before installing stands there and
the reasons and the code map stand here.

## A conversation per chat, and where the line is

Each Telegram chat asks Astra to open a conversation the first time it is
written in, remembers the id the reply comes back on, and uses it from then on
until `/new`. The conversation Astra opens is a normal one: it is in the
sidebar, you can open it, read it, and carry on typing in it from the desktop.

What that costs and what it does not:

- **The plugin still cannot list or pick conversations.**
  `PluginHostService.SendChatMessage` is the only way a plugin reaches one. The
  daemon registers every plugin as `ClientType::PluginClient` and its auth
  interceptor refuses that identity on any gRPC path outside
  `/astra.PluginHostService/`, so `ChatService.ListConversations` answers
  `permission_denied` whatever the manifest says. Version 0.1 of this plugin was
  built on those calls and could not send a single message. What makes a
  conversation per chat possible is not a new call: it is that `SendChatMessage`
  reads the nil UUID as *open a fresh conversation* and then names the one it
  opened on every chunk of the reply, so the bridge can mint one per chat and
  remember which is which.
- **What you type in Astra does not appear in Telegram.** A plugin cannot
  subscribe to conversation events either, so the bridge is one-way in that
  sense: Telegram in, replies back.
- **There is no "current conversation".** Astra has no notion of which chat you
  are looking at and no way to ask, which is why each Telegram chat keeps its
  own id rather than following you around the app.
- **Tool calls are invisible here.** `PluginChatChunk`, the only thing
  `SendChatMessage` streams back, carries text, `done` or an error and nothing
  else; the events that name a tool — `ToolCallStartEvt`, `ToolCallResultEvt` —
  are `ConversationEventMsg` variants on `ChatService`'s firehose, and
  `PluginHostService.SubscribeEvents` says so in the proto: *chat-log events
  travel through `ChatService.SubscribeEvents`, NOT through this stream*. So
  while Astra runs a tool the bridge can say that something is happening, and
  cannot say what: the streaming draft is held open through the silence rather
  than left to expire.
- **A chat is named by whoever did not choose its name.** A topic a person
  created and titled keeps that title, in a group or anywhere else: Telegram says
  which names were its own (`is_name_implicit` on the topic-created service
  message) and only those are replaced. The threads Telegram's client opens for a
  bot with topic mode are all of them, which is why the name it gives is worth
  replacing and a human's is not.
- **Astra names each conversation from the first message in it**, and so does
  this bridge name the topic: the daemon keeps the first 40 characters of that
  message (`conversation_cache::derive_conversation_title`) and the plugin
  applies the same rule to the topic name, so one conversation has one name in
  both lists. A plugin still cannot *title* an Astra conversation — there is no
  call for it — which is why the two agree by deriving the same thing rather than
  by one copying the other.
- **If you delete a conversation in Astra**, the chat that was using it opens a
  new one on its next message. The daemon refuses a deleted id rather than
  redirecting the message somewhere nobody asked for, and that refusal is what
  the bridge reads.

The bridge serves up to 256 chats at once, and holds up to 16 messages per chat
while a reply is being written. Both are ceilings rather than policies: reaching
either is logged.

## Streaming, and when it stops streaming

Two things decide whether a reply animates as it is written, and they are kept
apart on purpose, per chat:

- **What kind of chat it is.** `sendMessageDraft` takes "the target private
  chat", so a group, supergroup or channel is answered by posting a message and
  rewriting it instead. The bridge reads the chat's own type off the message
  rather than finding out by being refused.
- **What Telegram says when it refuses a draft.** A `400` about the chat is a
  settled answer and drafts stop being tried there; a `429` is a pace limit and
  pauses them for as long as Telegram asked; anything else — a dropped
  connection, a `502`, a body that did not parse — costs one frame of an
  animation and nothing more.

That split is what version 0.2 did not have: one flag for the whole bot, turned
off by the first refusal of any kind, which made a single timed-out request drop
a whole reply back to a rewritten message with no Stop button on it. From the
outside that was "sometimes the answer arrives in one piece and there is nothing
to press", intermittently.

Whether a reply animated or not, the finished answer is delivered the same way:
as ordinary messages. That delivery is the one call worth retrying, because what
the model wrote is in hand and nowhere else that lasts — so a refusal that
waiting could change is tried once more, after the delay Telegram asked for.

## `/screenshot`, and what stands behind it

The picture is taken by the plugin itself, not by Astra. Astra can do it —
`MediaService` carries *"Capture a PNG screenshot of the requested monitor"* —
but that is a daemon service, and a plugin's session token is refused outside
`PluginHostService`, the same wall as the chat firehose. What lets the plugin
do it anyway is that a sideloaded plugin is a native process running as you,
with no sandbox; Astra's [security page](../../docs/en/1-orientation/security.md)
says so in as many words, under *what is not defended against*. So the switch
here is the whole of the protection, which is why it defaults to off.

**Windows only, for now.** The capture library needs PipeWire and libxcb on
Linux, both as `-sys` crates, and a binary that links them does not start at
all where those shared objects are missing — so the Linux build would trade a
bridge that needs no display, and no system package, for one that cannot load
on a headless machine, in exchange for a command that ships switched off. On
Linux the command answers that it is unavailable and nothing else about the
bridge changes. Lifting this means capturing through X11 directly rather than
installing the packages, and that is a later version.

## Build it yourself

```bash
cd examples/telegram-client
cargo build --release
astra-plugin build
```

## Files

- `src/main.rs` — lifecycle, config, and starting/stopping the poll loop.
- `src/telegram.rs` — the Bot API client: send, draft, edit, long-poll, and what
  a refusal from Telegram means.
- `src/bot.rs` — routing each update to the chat it belongs to, a task per chat,
  the commands, naming a topic, and the reply stream.
- `src/screen.rs` — capturing the screen for `/screenshot`, and the platform line.
- `src/state.rs` — the account the bot answers, a conversation per chat, and
  which chats are waiting to be named, persisted.
- `src/types.rs` — config, what a chat is addressed by, and what the three
  shapes of `conversation_id` mean.
- `locales/` — English and Russian, and both planes in one plugin: the
  `$config.*` keys `plugin.toml` references, which the daemon resolves for
  the settings form, and the `bot.*` keys this process resolves itself with
  `I18n`. See [the localisation page](../../docs/en/3-reference/localisation.md).
- `icon.svg` — the store icon, hand-drawn SVG.

MIT licensed.

## `/new` and Telegram's topics

**Where that is possible is Telegram's answer, not a guess.** `createForumTopic`
is no longer only a group method: a bot with **topic mode** on has topics in its
*private* chats too, and each is a chat of its own in the Telegram client. So
`/new` asks, and uses what comes back — a topic in your private chat with the
bot, a topic in a forum group, or a plain refusal. Reading `chat.is_forum`
first would have been wrong in exactly the case this is for: `getChat` on a
private chat with topic mode answers **no** `is_forum` at all.

**`/new` cannot take you to the chat it opened, and nothing can.** The Bot API
has no method that moves a client's view, and there is no `t.me` link form for a
topic of a private chat — Telegram's deep-link reference has one for a group's
topics and none for a bot's. So the reply says where the new chat is (with a
link, where a link exists) and you open it. Telegram's own **New chat** button
is the one path that opens a chat *and* takes you there, which is why it is not
a worse way to do this: a chat opened that way gets its name from its first
message exactly as `/new`'s does, because Telegram marks the name it gave as a
placeholder and the bridge reads that mark.
