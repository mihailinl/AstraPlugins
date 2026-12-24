# Telegram Bot

Talk to Astra from Telegram. What you send goes into an Astra conversation as
if you had typed it in the app, and the reply appears in Telegram as it is
written.

**Every chat has its own conversation.** Your private chat with the bot, a group
you added it to, and each topic of a forum group are separate conversations in
Astra's sidebar, each with its own memory — and each answered at the same time
as the others, so a long reply in one chat does not keep another waiting.

**And a new conversation can have a new place to live.** Telegram's own **New
chat** button opens one and takes you straight to it; `/new` opens one by
command; `/clear` starts over where you already are. **However it was opened,
the first message written in it becomes its name** — the same name the
conversation gets in Astra.

## If you ever passed on this plugin's log

Fixed since 0.6.2.

- **English.** After a network error, versions 0.2.0 to 0.6.1 could write the bot's token into the plugin's log. Since 0.6.0 this could also happen to a proxy password that was typed into the address field. Both are fixed. If you gave such a log to somebody or attached it to a report, make a new token with [@BotFather](https://t.me/BotFather) and change that password. If your logs never left your computer, there is nothing to do.
- **Русский.** После сбоя сети версии с 0.2.0 по 0.6.1 могли записать ключ бота в журнал плагина. С версии 0.6.0 туда мог попасть и пароль прокси, если его вписали в поле адреса. Это исправлено. Если вы кому-то передавали такой журнал или прикладывали его к сообщению об ошибке, получите новый ключ у [@BotFather](https://t.me/BotFather) и смените этот пароль. Если журналы не покидали ваш компьютер, делать ничего не нужно.
- **Українська.** Після збою мережі версії з 0.2.0 до 0.6.1 могли записати ключ бота в журнал плагіна. З версії 0.6.0 туди міг потрапити й пароль проксі, якщо його вписали в поле адреси. Це виправлено. Якщо ви комусь передавали такий журнал або додавали його до повідомлення про помилку, отримайте новий ключ у [@BotFather](https://t.me/BotFather) і змініть цей пароль. Якщо журнали не залишали ваш комп'ютер, нічого робити не потрібно.

## What it does

- **Any message** you send the bot goes to Astra, and the answer streams back
  as it is written — through `sendMessageDraft`, the method Telegram added for
  exactly this, so the text animates in the way its own AI assistant does
  rather than jumping once a second. Telegram's "Thinking…" covers the wait
  before the first word, including the wait while Astra finishes a turn it was
  already running in that conversation. Drafts are a **private-chat** method; in
  a group the bot falls back to posting one message and rewriting it about once
  a second, which is what every Telegram client has always supported.

  A draft is a preview, not a message — Telegram calls it a thirty-second
  preview and expires it on its own. What stays in the chat is the finished
  answer, sent normally once the stream is done.
- **`/new`** opens a new conversation **in a chat of its own**. That is what "a
  new chat" means in an app showing one chat at a time: not only a conversation
  with no memory, but a place to hold it, so two of them sit side by side in
  Telegram the way they do in Astra's sidebar. The chat the command was typed in
  is left exactly as it was.

  **Where that is possible is Telegram's answer, not a guess.** `createForumTopic`
  is no longer only a group method: a bot with **topic mode** on has topics in its
  *private* chats too, and each is a chat of its own in the Telegram client. So
  `/new` asks, and uses what comes back — a topic in your private chat with the
  bot, a topic in a forum group, or a plain refusal. Reading `chat.is_forum`
  first would have been wrong in exactly the case this is for: `getChat` on a
  private chat with topic mode answers **no** `is_forum` at all.

  The new topic is born named "New chat", because Telegram wants a name before
  there is a message to take one from, and **the first message written in it
  renames it** — by the same rule Astra titles a conversation by, so the topic
  list and the sidebar read alike.

  A refusal is answered by what can be done about it: in a **private chat** topic
  mode is a setting of the bot itself, so nothing here can help and `/new` starts
  this chat over instead and says so; in a **group** either Topics are off or the
  bot is not an administrator with *Manage topics*, both of which the group's
  owner can change, so that is reported rather than quietly turned into a
  `/clear`.

  **`/new` cannot take you to the chat it opened, and nothing can.** The Bot API
  has no method that moves a client's view, and there is no `t.me` link form for a
  topic of a private chat — Telegram's deep-link reference has one for a group's
  topics and none for a bot's. So the reply says where the new chat is (with a
  link, where a link exists) and you open it. Telegram's own **New chat** button
  is the one path that opens a chat *and* takes you there, which is why it is not
  a worse way to do this: a chat opened that way gets its name from its first
  message exactly as `/new`'s does, because Telegram marks the name it gave as a
  placeholder and the bridge reads that mark.
- **`/clear`** starts **this** chat's conversation over, where it is: its next
  message begins with no memory of what came before, and **every other chat is
  left exactly where it was**. In a topic, that message renames the topic too —
  the name in the list is the name of the conversation in it, and that is now a
  different conversation. The old conversation stays in Astra's sidebar — the
  plugin never deletes anything.

  One caveat worth stating rather than discovering: Telegram lets a bot rename a
  topic it **created** (so `/new`'s always), and for one a person created itself
  the rule is the chat's own — if it refuses, the conversation still starts over
  and only the name stays as it was, which the plugin log says in as many words.
- **Stopping a reply.** A streaming draft carries Telegram's own **Stop**
  button, and `/stop` does the same for a chat that has no draft to put one on.
  Whatever had arrived by then is delivered as a message, marked stopped. A stop
  reaches the reply in the chat it was pressed in and no other.

  What stopping means here is worth being exact about: the bridge lets go of the
  reply stream. It cannot tell Astra to abandon the turn — `StopGeneration` is
  on `ChatService`, refused to a plugin like the rest of it — so whether the
  daemon drops the work or finishes it unheard is the daemon's call about a
  cancelled stream.
- **`/screenshot`** sends a picture of this machine's screen into the chat.
  **Windows only**, and **off until you switch it on** — see below for both.
- **`/help`** repeats the short version of this page inside the chat.
- A long answer is **split** across as many messages as it takes, at a line
  break where there is one.

The interface is translated — English and Russian ship with it, following
Astra's language setting.

## Good to know

- **It works one way.** What you type in Astra does not appear in Telegram; what
  you send in Telegram is in Astra's sidebar like any other conversation.
- **If you delete a conversation in Astra**, the chat that used it opens a new
  one on its next message.
- **Tool calls are not shown** in Telegram, only that something is happening.

Why that is so, how the reply is streamed, and how to build the plugin yourself:
[the details](https://github.com/mihailinl/AstraPlugins/blob/master/examples/telegram-client/DETAILS.md).

## What it needs

1. **A Telegram bot token.** Talk to [@BotFather](https://t.me/BotFather),
   create a bot, copy the token into the plugin's settings.
2. **Outbound network access** to `api.telegram.org`.
3. **For `/new` to open a chat of its own**, one of two things:
   - **in your private chat with the bot** — *topic mode* on for the bot, which
     is the bot's own setting (@BotFather) and shows up as
     `has_topics_enabled` on `getMe`. Nothing else; the bot creates and names the
     topics it opens.
   - **in a group** — Topics turned on for the group, the bot an administrator
     in it with **Manage topics**, and privacy mode off (`/setprivacy` →
     Disable in @BotFather), because a bot in a group otherwise sees only
     commands and replies.

   Without either, `/new` starts the conversation over where it was typed and
   says that is what it did.

## Who can talk to it

The bot answers in as many chats as it is written in, so *which chat* can no
longer be what keeps strangers out. Exactly one of two gates is in force:

- **Allowed users, when you set it.** A comma-separated list of Telegram
  usernames and numeric Telegram user ids, mixed as you like — an entry that is
  all digits is an id, because a username has to start with a letter. Anybody on
  it can use the bot, in any chat, including a group they add it to. An id is
  the steadier choice: it stays with the account when the username changes or is
  dropped (and then taken by somebody else); bots like @userinfobot show yours. A
  group's id (negative, `-100…`) is not a user and matches nobody. This is the setting to use if more than one person should reach
  your Astra, or if you want to be explicit about who does.
- **The person who first talked to the bot, when you leave it empty.** One
  Telegram account, learned from the first message and remembered in
  `state.json`; every other account is ignored wherever it writes. Version 0.2
  bound itself to the first *chat* for the same reason — this keeps that
  protection while letting you have as many chats as you like.

**Letting people in from Telegram.** Whoever manages the bot — the owner it bound
itself to, or, when *Allowed users* is set, the people it names — can change who
else may talk to it without opening Astra:

- `/allow 12345`, `/allow @name`, or `/allow` sent as a reply to somebody's
  message in a group (which takes their id, so nobody has to look it up);
- `/deny` the same way, to take it back;
- `/who` — the owner, the people from the settings, and everyone let in here.

The people let in this way are **guests**. A guest's messages reach Astra the way
yours do — with your Astra's tools and your approval settings — so whatever Astra
may do for you without asking (read files, run commands, look at the screen), it
may do for them; let in only people you would hand your keyboard to. What a guest
cannot do is manage: `/allow`, `/deny`, `/who` and the direct `/screenshot`
answer them "only the bot's owner can do that". A guest counts only while whoever
let them in can still manage, so taking somebody out of *Allowed users* takes
their guests out too. Guests are kept in the plugin's `state.json` beside the
owner (a plugin cannot write its own settings), so the settings page does not
list them; `/who` does, in a private chat with the bot (it names people by id).
Somebody in *Allowed users* is changed only there, and `/deny` says so. On an
Astra too old to open a conversation for the plugin, guests are refused rather
than put into the plugin's one shared thread, which is the owner's.

If `state.json` ever cannot be read, it is kept as `state.json.broken` and the bot
stops learning an owner: it answers only *Allowed users* until you set it (or
delete the file on purpose to let the next person who writes become the owner
again). It is written beside itself and renamed into place, so a full disk or a
crash leaves the last good file.

So installing this version cannot widen who can reach your Astra, and updating
from 0.2 does not either: an install that was bound to one chat keeps that chat
as the gate until it has learned whose it is.

A message with no sender (a service message) names no account to compare, and
is ignored. Without an allowlist, a message Telegram sends in somebody's stead —
an anonymous group admin, a post on behalf of a channel, any bot — is ignored
too: it names a shared service account, not a person, so the bot never takes
one as its owner.

## What it asks for, and why

| | What it means | Why this plugin asks |
|---|---|---|
| `client` (capability + permission) | The plugin is a chat front-end | `spec/hooks.yaml` files `SendChatMessage` under this capability |
| `send_chat_message` (permission) | Drive an AI turn as if the user had spoken | That *is* the feature |

`send_chat_message` is high-risk and Astra will say so before installing, with
its own checkbox. Be concrete about what installing this means: **what Astra
replies is relayed to Telegram**, therefore to Telegram's servers, therefore to
anyone with access to that chat. That is the intended behaviour and it is not
reversible for messages already sent.

The bot token is stored in the plugin's configuration. The account it answers
and the conversation each chat is talking into are written to a `state.json`
beside the plugin binary in Astra's plugin directory.

## Configuration

| Setting | Required | Meaning |
|---|---|---|
| Bot Token | yes | The token from @BotFather |
| Allowed users | no — read *Who can talk to it* above | Comma-separated Telegram usernames and/or numeric user ids permitted to use the bot, in any chat. Empty means the one account that first talked to it |
| Allow `/screenshot` | no, **off by default** | Whether `/screenshot` works at all. Windows only. Read the section below before turning it on |
| Proxy | no (under *Advanced*) | Reach Telegram through a proxy where it is blocked or slow: `socks5h://host:port` (the proxy also resolves `api.telegram.org`), `socks5://`, `http://` or `https://`. Empty = direct |
| Proxy username / password | no | Only when the proxy asks for a login. They sit beside the address, never inside it, so the password is masked like the token |

**Every request goes through the proxy** — the long poll, every message, the screenshot upload: one HTTP client serves them all. **A proxy that cannot be read stops the bot** instead of connecting directly, and the plugin's log says why; whoever set a proxy did so because the direct route fails or must not be used. **MTProto proxies cannot be used**: they carry the Telegram apps' own protocol, and a bot talks to Telegram over HTTPS (the Bot API), which an MTProto proxy does not carry. An `mtproto://` or `tg://proxy` link is refused with that sentence.

## `/screenshot`, why it is off, and why it is Windows only

Everything else this bridge does is a conversation with an AI. This is a live
picture of the desktop — whatever is on screen at the moment the command
arrives, sent to Telegram's servers and to everyone who can see that chat.
Anyone who may talk to the bot may run it, except guests let in with `/allow`, so fill in **Allowed users**
first, or know that the one account the bot bound itself to is the whole of the
protection; the two settings are meant to be read together.

The plugin is a native process running as you, with no sandbox (Astra's
[security page](../../docs/en/1-orientation/security.md) says so under *what is
not defended against*), so the switch here is the whole of the protection. That
is why it defaults to off.

Only the primary monitor is captured. The file is written to the system
temporary directory and deleted once Telegram has it, whether the upload
succeeded or not.

**Windows only, for now.** On Linux the command answers that it is unavailable
and nothing else about the bridge changes.
