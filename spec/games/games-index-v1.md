<!--
SPDX-License-Identifier: GPL-3.0-or-later
Copyright (C) 2026 Minice — https://minice.ai
-->

# `astra.games.index/1`

**Normative.** Source: `game-integrations-marketplace-plan.md` §5.3 (the base
shape) as amended by `dev/game-integrations-plan-merged.md` §2.2 (the deltas)
and §1 rows R9, R10, R13, R19, R23, R33, R43. Signed and served exactly like
every other trust-envelope document (`astra-core/src/trust_envelope.rs`), tag
`astra.games.index/1`. Withdrawals are **not** in this document — see
[`games-withdrawn-v1.md`](games-withdrawn-v1.md) — because an over-cap index
is refused whole and the previous verified copy kept
(`plugins/registry_client.rs::read_capped`, verified by the earlier plan),
and a takedown must still reach a client whose index just failed its size
check (R23).

## 1. Envelope and freshness

One JCS document, detached Ed25519 signatures, in the plugin envelope.

| field | meaning |
|---|---|
| `serial` | `= issued_at`, Unix seconds |
| `issued_at` | Unix seconds |
| `expires_at` | Unix seconds. `expires_at − issued_at ≤ 8 days`, 7-day target |
| `key_id` | the signing key's **role**, `"games-current"` or `"games-next"` — never a real key id (§3) |

- A client refuses a document whose `issued_at` is more than 1 day ahead of
  its own clock.
- Re-signed daily and on every change; a client refreshes hourly.
- **New installs and version updates need an unexpired copy.** Detection,
  display, Play and repair of an already-installed version run on the last
  verified copy regardless of its age (merged plan R24) — only *new* code
  needs a fresh signature.
- **Where it is served.** A client reads this document at `games/index.json`
  and the withdrawn list at `games/withdrawn.json`, both beside the plugin
  registry's `index.json` (`<registry base>/games/…`; `document_url` in
  Astra's `astra-daemon/src/catalogue/hosts.rs`), and verifies both against
  the one `trust.json` of that base (§3).

## 2. Body

```jsonc
{
  "schema": "astra.games.index/1",
  "serial": 1798675200,
  "issued_at": 1798675200,
  "expires_at": 1799280000,
  "key_id": "games-current",
  "entries": [ /* Entry, §2.1 */ ],
  "games": [ /* GameRow, §2.2 */ ],
  "anticheat": [ /* AnticheatMarker, §2.3 */ ],
  "loaders": [ /* LoaderAllow, §2.4 */ ],
  "wikis": [ /* WikiRow, §2.6 */ ],
  "publishers": { "someone": { "display_name": "Someone", "tier": "verified", "verified_at": "2026-12-01", "github_id": 100000001 } },
  "engine_codes": { "source2": { "account": "someone", "repo_id": 123456789 } }
}
```

`engine_codes` is new in the merged plan (§2.1): it is how a client and
`gi-probe` both answer "who owns this code" without scanning every entry —
ingest refuses a second publisher's claim to an owned code with
`engine-code-taken`, and a moderator act may reassign the row here.

### 2.1 Entry

```jsonc
{
  "id": "someone/peak-astra",
  "kind": "integration",                    // "foundation" | "integration"
  "publisher": { "account": "someone", "repo_id": 987654321, "repo_owner_id": 111 },
  "source": {
    "host": "github.com", "repo": "someone/peak-astra",
    "repo_id": 987654321, "repo_owner_id": 111,
    "release_tag": "v1.2.0", "asset": "astra-gi.zip",
    "sha256": "…", "size": 2048576,
    "commit": "…", "workflow_path": ".github/workflows/gi-release.yml",
    "event": "push"
  },
  "version": "1.2.0", "schema": 1, "min_astra": "0.2.8",
  "target": { "store": "steam", "id": 3527290, "exe": "PEAK.exe" },
  "descriptor": null, "descriptor_sha256": null,
  "sdk": null,
  "foundation": { "id": "astra.unity", "version": "0.8.1", "engine": "unity-mono" },
  "built_on": { "entry": "mihailinl/astra-unity", "version": "0.8.1", "verified": true },
  "engine_versions": null,
  "link": { "context": true, "shares_other_players": false, "skill_digest": "…", "digest": "…" },
  "schema_digests": { "tools/drop_item.json": "…" },
  "capabilities": ["companion.presentation"],
  "shares_other_players": false,
  "changes": {
    "profile_files": true,
    "game_files": [ { "path": "winhttp.dll", "sha256": "…", "loader": "allowlisted" } ],
    "launch": true, "config_writes": true
  },
  "code_changed": false,
  "licence": "MIT",
  "review": "unchecked",
  "supersedes": [],
  "flags": [],
  "notes": { "en": "First release.", "ru": "Первый релиз." },
  "description": { "en": "Climb ledges together; she calls out the next hold.", "ru": "Лазайте вместе; она подсказывает следующую зацепку." },
  "content": [
    { "path": "animations/climb.fbx", "kind": "animations", "title": "Climb cycle",
      "credit": "someone", "licence": "CC-BY-4.0", "licence_source": "declared", "sha256": "…" }
  ],
  "content_confirmed": { "market.rights.animations": 1 }
}
```

| field | note |
|---|---|
| `publisher` | the **bound** identity (`{account, repo_id, repo_owner_id}`), set at the first ingest and unchanged by later releases; compared against `source` on every update to detect `changed_hands` (R20, A§4.1) |
| `source` | **this release's** provenance, re-verified every ingest; identical shape to `publisher`'s two ids so the comparison is a plain equality check |
| `target` | present for a game-specific entry (`store`, `id`, `exe`) or a foundation/runner (`exe = "*"`, no `store`/`id`); a **non-owning** foundation sharing an already-claimed engine code sets `target.engine = "<code>"` here, mirroring its manifest's `[target].engine` (manifest.md §2.1, "Many foundations, one owner") |
| `descriptor` / `descriptor_sha256` | present **only** on the entry that owns an engine code: the inline `astra.engine/1` JCS object and its digest (engine-descriptor-v1.md §1) |
| `foundation` | the mirrored `[integration.foundation]` claim (manifest.md §2.4); `offers.rs` also reads `foundation.engine` to match an exe-less game-specific GI to its engine, generalising the pre-Workshop `pins.rs:571-578` check |
| `built_on` | computed by ingest from digests, never trusted from the manifest's claim alone; `verified` is true only on a full file-set match |
| `engine_versions` | a **foundation's own** declared support range (e.g. `"<6000.3"`), replacing the earlier plan's `versions` on the descriptor itself (R8) — detection and support are different owners |
| `capabilities` | replaces the earlier `uses_avatar` boolean; `v1`'s only value is `"companion.presentation"` |
| `changes` | what installing the release changes, for the install sheet: `profile_files`, `launch`, `config_writes`, and `game_files`, one row per `[[game_files]]` rule in manifest order. A row carries the sha256 ingest hashed for the file the rule places, and `loader`, the class gi-probe `check` gave that file: `none` when its name is neither one mod loaders are hijack-loaded by nor a proxy the manifest's `[integration.loader]` declares (manifest.md §2.2); `allowlisted` when it is such a file and its digest is in `loaders[]` with `default_enabled = false` (§2.4); `other` for any other such file. `path` is the rule's destination: below `${game}`, the program's folder, without the placeholder (`winhttp.dll`); below `${game_root}`, the game's install folder (launcher 0.9.0), with it (`${game_root}/<rel>`). That is the name the launcher itself gives such a file when it has no game folder at hand (astra-game-launcher v0.9.1 `src/package.rs` `PackFile::named`), so the sheet shows the name the launcher shows. An entry signed before `${game_root}` existed has only the first form. Ingest does not list a release with a game file below neither folder, or one whose game files gi-probe and ingest read differently |
| `review` | `"unchecked"` \| `"source_reviewed"`. The client derives the UI tier and Provenance badge from this plus first-party-list membership; this document states only the fact, never the wording (R19) |
| `notes` | per-locale release notes, replacing free-text "what's new"; a locale a client does not have falls back to `en` |
| `description` | per-locale plain text (no Markdown, no HTML) saying what the integration gives **in this game**, copied by ingest from the manifest's `[integration.description]` (manifest.md §2.10). Locale keys follow the `notes` rule (`^[a-z]{2}(-[A-Z]{2})?$`); a locale a client does not have falls back to `en`; at most 32 locales; each text is at most 600 code points, newlines allowed, and no other C0 control character, DEL or bidi override/isolate (U+202A–U+202E, U+2066–U+2069), three paragraphs at most as a guideline. `{}` when the manifest has none; an entry signed before this member existed lacks it, read as `{}`. Not `notes`: `notes` says what changed in this release, `description` says what the integration is |
| `content` | this release's `[[integration.content]]` parts (manifest.md §2.7), each carrying the sha256 ingest hashed, `licence_source` (`"vrm"` when a readable VRM licence decided it, `"declared"` when the manifest's own `licence` string is the whole licence — manifest.md §2.7.3) and, for a `.vrm` part (or a readable `.astrachar`'s body) with readable meta, the `vrm_licence` the HARD VRM gate read, including the VRM usage flags (legal `DRAFT-v3.md` Part 6 G5). Absent or `[]` for a GI with no non-built-in assets. At most 1024 (contract 6.13.0 §4.6; the manifest's own `maxItems` bounds it first, manifest.md §2.7) |
| `content_confirmed` | `{text_id: version}` — which confirmation text version each declared part was last confirmed under (manifest.md §2.7.4). A `text_id` is dot-separated lowercase segments, each `[a-z][a-z0-9_-]*` (`market.rights.animations`); the version is an integer ≥ 1. **Never an account**: who confirmed, and when, is the plugins service's own record, not this document's |
| `link` | `null` when the manifest has no `[integration.link]`; else `context` (true when the table names a `context` schema), `shares_other_players`, `skill_digest` (SHA-256 of the skill file, or `null`) and `digest`, the link table's consent digest exactly as manifest.md §2.6.1 defines it (JCS of the table as parsed, no defaults added). The bytes of each named schema, the `context` and `result` schemas among them, are in `schema_digests`. Four more members, so a consent sheet can say them before anything is installed: `talk`, the table's own `talk` (the GI may open the user's voice input on a press); `speaks`, true when any event declares `speaks = true` (it may start a turn of its own, link-v1.md §5); `low_tools`, how many tools declare `danger = "low"` (they run without an approval card); and `game_tools`, how many declare `danger = "game"` (she may act in the player's own game when asked, without an approval card, link-v1.md §5 "Actions in the game"). Ingest writes all four, and refuses an entry whose `low_tools` or `game_tools` disagrees with its link table; an entry without them reads `false`, `false`, `0`, `0`. They are for the consent sheet only: the daemon counts and classes tools from the signed link table it extracted, never from these numbers. Two more for the game agent's knowledge base (link-v1.md §5 "Knowledge"): `knowledge_digest`, the knowledge folder's part digest (`spec/content/part-digest-v1.md`), and `knowledge_licence`, the table's own; both `null` when the GI has none |

**Dropped from the earlier plan's shape:** the flat `engine?`/`engine_ref?`
convenience fields (superseded by `target.engine` and `foundation.engine`
above) and `publisher_confirmed_at` (R20 — "publisher confirms a release"
is removed as an auto-update path entirely).

### 2.2 `games[]` — moderator rows

```jsonc
{ "store": "steam", "id": 3527290, "engine": "unity-mono",
  "prefer": ["mihailinl/astra-unity"], "deny": [], "refuse": null,
  "allow_foundations": false, "note": "" }
```

`deny`, `refuse{reason}` and `prefer` apply to **any** game. `engine` applies
**only** where Pass A gave `unknown` with no evidence, or Pass B gave
`engine-ambiguous` — never to override a game Pass A already placed
confidently (merged §2.1; this is the same narrow-only rule
`engine-descriptor-v1.md` §0 states for descriptors themselves, applied to
moderator data instead of code). `allow_foundations` lifts only the
online-game rule (§2.2 below); it can never lift an anti-cheat or VAC
refusal (§2.3).

### 2.3 `anticheat[]` — additive markers only

```jsonc
{ "name": "Easy Anti-Cheat (extended)", "kind": "folder-marker", "value": "EasyAntiCheat" }
```

Composes with, and never removes, the base-walk markers compiled into the
launcher and the other automatic signals (§2.5 below). A row here can only
make detection **stricter**.

### 2.4 `loaders[]` — the off-by-default allowlist

```jsonc
{ "name": "doorstop-winhttp", "sha256": "…", "default_enabled": false }
```

A digest allowlist of known loader builds that ship off by default and are
turned on only by Astra's own launch arguments (the `astra-peak` Doorstop
pattern: `winhttp.dll` with `doorstop_config.ini enabled=false` plus
`--doorstop-enabled true`). This labels; it never grants — a manifest's own
`[integration.loader]` table (manifest.md §2.2) is what the launcher
actually plans from.

### 2.5 Anti-cheat signals (the full list, for the client and the UI)

No foundation is offered when **any** of these fires:

1. Pass A's base-walk markers (compiled into the launcher);
2. the extended folder signatures (EA Javelin, ACE, GameGuard, XIGNCODE,
   Equ8, Denuvo Anti-Cheat);
3. this document's `anticheat[]`;
4. a system-installed kernel anti-cheat service;
5. Steam's own disclosure in `appinfo.vdf`;
6. VAC;
7. for a Pass B claim specifically, `anti-cheat-unknown` when the walk hit
   its cap or the folder ships a `*.sys` file.

This check runs **before** the no-integration decision (today `Unknown`
stops at `not-supported` first — merged §2.4 fixes the order). There is no
per-appid "no anti-cheat" override record; the only lever is adding a row to
`anticheat[]` above (merged §2.4, "No per-game record" — dropping the
earlier plan's per-appid moderator exemption, which was itself a moderator
gate on every unchecked foundation and so worked against auto-publish).

Online PvP, PvP and MMO games get no engine-wide foundation offer unless
`games[].allow_foundations` is set (§2.2); a game-specific entry for such a
game is still allowed, just never "Recommended".

### 2.6 `wikis[]` — a game's wiki

```jsonc
{ "store": "steam", "id": 892970, "api": "https://valheim.fandom.com/api.php",
  "name": "Valheim Wiki", "licence": "CC-BY-SA-3.0" }
```

Moderator data, like `games[]`: which public MediaWiki the game agent may
look things up in for a game whose GI ships no knowledge base (`link-v1.md`
§5 "Wiki on demand"). `api` is the wiki's API endpoint: `https`, no user
info, query or fragment, its path ending in `/api.php`. `name` (at most 64
characters) is what the consent question and every passage's attribution show
beside the host. `licence` is an SPDX id or text (at most 128 characters).
At most one row per game (`store` + `id`): a document with two is invalid
(semantic rule `wiki-row-duplicate`). It is a separate array, not a field
of `games[]`, so a client older than it ignores it whole rather than
skipping a `games[]` row whose shape it does not know (§4).

### 2.7 `publishers` — who stands behind an account

An object keyed by GitHub login, present only for accounts that an entry's
`publisher.account` names, and inside the signed body, so the signature covers
it. Each value has exactly the shape of the plugin registry index's
`signed.publishers` (`display_name`, `tier` of `astra_team` or `verified`,
`verified_at`, optional `description` and `last_confirmed_at`), with one
difference: `github_id` is **required** here. It is a signed claim that the
record is for the account whose numeric GitHub id is that number.

The signer builds the object from the registry's reviewed `publishers/*.json`
records, the same ones plugins use, matched by their `owner_ids`, and never from
a manifest, so an author cannot grant themselves a tier.

A client shows a publisher badge on an entry only when **all** hold:

1. `publishers[entry.publisher.account]` exists;
2. its `github_id` equals `entry.publisher.repo_owner_id`;
3. its `tier` is exactly `astra_team` or `verified`.

The badge says the tier, the same way the plugin catalogue's does: `astra_team` is «Команда Астры» (Astra's own team), `verified` is a verified third party and never reads as Astra's team.

A login alone is never enough: a login can be renamed and registered by
somebody else, and a repository can be transferred; the numeric id is never
reissued. An absent `publishers` means no badges.

## 3. Keys

**Not a compiled client key any more.** Games documents are authorised only
by the two entries of kind `"games"` in the root-signed `trust.json`'s
`kind_keys` member (minice `docs/architecture/2026-11-01-content-catalogue.md`
§5; the astra-games-catalogue's `lib/trust.mjs`, agreed with minice-01 on
2026-11-01). Each entry:

```jsonc
{ "kind": "games", "role": "current" | "next", "key_id": "astra-games-2026a",
  "alg": "ed25519", "public_key": "<base64, 32 bytes>", "not_before": "<RFC 3339>" }
```

**Validity window, stated explicitly.** A `kind_keys` entry for `"games"`
counts toward verifying a document when `window_now ≥ not_before`, with
`window_now = max(local, server Date)` — the verifier's clock, never the
document's own `issued_at` (`spec/content/trust-kind-keys-v1.md` §3;
`docs/en/spec/registry-index.md` §4.3). A document issued before `next`'s
`not_before` still verifies under `next` once the verifier's clock reaches
it — the same bytes, checked later (the content goldens'
`next-before-not-before` refuses that check now, `next-before-not-before-later`
accepts it once `not_before` has passed) — so games does not add an
`issued_at` bound of its own; one rule for the key window across every
Workshop kind beats a stricter games-only reading that would drift from it.
Independent of the key, the document itself is valid only while
`now < expires_at`,
**exclusive**: at `now = expires_at` it has already expired (§1), never at
the instant after.

`trust.json` carries **exactly two** entries for kind `"games"` — one
`role: "current"`, one `role: "next"` — both already authorised the moment
the root signature that covers `trust.json` itself verifies. Adding a games
key, or replacing one outright, is a root ceremony (the owner's passphrase,
CLAUDE.md §3); *using* the `next` one routinely is not. A kind key never
appears in `trust.json`'s `index_keys` (the plugin registry's own key list)
and a kind key for `"games"` is never shared with any other kind.

**A `trust.json` that breaks either separation, or carries a malformed
`"games"` row, costs only the `"games"` kind its keys — fail closed per
kind, never the whole document** (`spec/content/trust-kind-keys-v1.md` §4:
not exactly one `current` and one `next` row, a bad `role`/`alg`/
`public_key`, an unparseable `not_before`, `next.not_before` not strictly
later than `current.not_before`, `current` equal to `next`, or a `"games"`
public key shared with `index_keys` or another kind — a shared key costs
every kind it appears under). With no keys, `"games"` cannot verify
`astra.games.index/1` or `astra.games.withdrawn/1`: installs and updates of
games content stop and the client keeps the last verified copy of each
(`kind-keys-unusable`), while `index_keys` and every other content kind
keep verifying off the same `trust.json`. One bad `"games"` row must not
take every Workshop kind offline.

**No per-key lifetime.** A `kind_keys` entry is authorised from its
`not_before` onward and stays authorised until a root ceremony says
otherwise — there is no `not_after` on the key itself. What is short-lived is
each *signed document*: `expires_at − issued_at ≤ 8 days` (§1) plus a
**serial floor per document schema** — this index has its own, the withdrawn
list has its own (`games-withdrawn-v1.md`) — that a routine role swap never
resets.

**Routine rotation is the signer moving from `current` to `next`** — no
client release, no ceremony, the same ratchet as before but now a
day-to-day operation rather than something a new client build has to compile.

**The switch is one-way, and it retires `current` per DOCUMENT SCHEMA, not
per kind** (minice `docs/architecture/2026-11-01-content-catalogue.md`
§11a.9, decided 2026-11-02; the same rule as
`spec/content/trust-kind-keys-v1.md` §6):

- **The signer** never signs a document of a schema with `current` alone
  once it has served a `next`-signed document *of that schema*. It may still
  sign `astra.games.withdrawn/1` with `current` after `astra.games.index/1`
  has moved to `next`, and the reverse.
- **The client:** the first `astra.games.index/1` it verifies that **moves
  the rotation** retires `"current"` **for `astra.games.index/1` only**, on
  that client, **permanently**. A document moves the rotation when its body
  `key_id` is `"games-next"` **or** the `next` key is among the keys that
  verified it, whatever its body names (the union below). From then on it
  refuses a later index that only `current` signed, so a forged `serial`
  replayed under a since-retired role cannot hold back the one that took
  over. That index retires nothing for `astra.games.withdrawn/1`: a
  withdrawn list signed by `current` still verifies until a withdrawn list
  that moves the rotation has itself been verified
  (`games-withdrawn-v1.md`).
- **What the client stores:** one high-water "seen `next`" mark **per
  schema** — one for `astra.games.index/1`, one for
  `astra.games.withdrawn/1`, never one for the kind `"games"`. The mark is the
  `kind_keys.key_id` that held the `current` role when that schema's first
  document that moves the rotation arrived, i.e. the key id retired for that
  schema.
  It only moves forward: no later document clears it. Because it records a
  key id rather than a role, the ceremony that promotes `next` to `current`
  (same key id) and adds a fresh `next` un-retires nothing and retires
  nothing new.
- **Why per schema:** the index and the withdrawn list are signed and served
  on separate schedules — separate fetches, separate size caps, separate
  serial floors (`games-withdrawn-v1.md` §1). Under per-kind retirement, a
  still-valid `current`-signed withdrawn list fetched in the middle of a
  rotation would be refused because the index had reached `next` first, and
  withdrawals are the safety path that must never go dark. The cost is
  small: each schema retires `current` on its own first `next` document, and
  each schema's serial floor still stops the replay of an older one.

A later rotation needs a root ceremony to install a fresh `"next"` only once
both roles have been spent for a schema, or on a suspected compromise — not
on every rotation, the way a compiled key id used to force a client release.

**A ceremony that promotes `next` to `current` is bridged by a
co-signature, and the order is fixed** (astra-a3, 2026-11-07). The body
names a ROLE, and a promotion changes the role of the key that is signing.
Say trust.json N lists `current` A and `next` B, the signer has moved to B,
and every served document of a schema reads `"games-next"`. Trust.json N+1
lists `current` B and a fresh `next` C. Under N+1, B verifies those same
bytes as `current`, the body still claims `"games-next"`, and the rule above
("the claimed role must be among the keys that verified") refuses them. A
client that takes N+1 then discards its stored copies, and a newer trust.json
that would cure it does not exist. Re-signing first with B alone and the
body `"games-current"` does not help: under N, B is still `next`, so the same
rule refuses that document. One document has to verify under both N and N+1.
So:

1. **Bridge first.** Before N+1 is published, the signer signs each schema
   with **both** of N's games keys, the spent `current` A and the active
   `next` B, under body `key_id: "games-current"`. Under N both roles verify,
   the claim is among them, and the union moves only a ratchet that B has
   already moved. Under N+1, A is no longer listed, so only B verifies, now as
   `current`, which is what the claim names. A retirement mark records a key
   id (above), so a client that retired A for this schema still accepts the
   document, because B verified it. The mark refuses a document that only A
   verified, and that is the only document it refuses. Co-signing with a
   spent key never signs with it **alone**, so the signer rule above still
   holds. It also gives nobody a new capability: a client accepts only what B
   verified.
2. **Publish N+1 only when every served document of both schemas is a
   bridged one,** so the origin and the CDN hold no B-only `"games-next"`
   document. The order is per schema, as everything else here is. The index
   and the withdrawn list each need their own bridged document before N+1.
3. **Keep co-signing with A until the next ceremony replaces it.** A B-only
   `"games-current"` document is refused under N, and nothing tells the
   signer that the last client still holding N has re-read trust.json. So
   the bridge is never timed out: A keeps co-signing under N+1, where no
   client can verify it and it changes nothing. A leaves at the next
   routine rotation, B to C. The signing environment holds two seeds, and
   once the signer moves to C those two are B and C. A client still on N
   then refuses the first C-signed document with a claimed-role error
   (under N, C is unknown and B is only `next`). That refusal forces one
   trust.json re-read, and the client accepts the document under N+1. A
   third seed would keep such a client on N a little longer and buy nothing
   else. From that rotation on, the signer co-signs with B and C, which is
   the bridge the next promotion (current C, a fresh next D) needs, built
   the same way.

A signer may bridge **always**: whenever it holds the seeds of both
trust.json roles, it signs with both under body `"games-current"`. Under
the trust.json that lists both keys, that document has the same effect as a
`next`-only one: the `next` key is among its verifiers, so it moves the
rotation (the union above). And every served document is then ready for a
promotion at any moment, so a ceremony has no "bridge first" step to forget.
The games catalogue's signer works this way (`astra-games-catalogue` #15).
Its `bin/ceremony-ready.mjs` is step 2's check: it refuses unless every
document served on both hosts verifies under N and under N+1, and unless a
key other than N's `current` verifies it.

A ceremony that only adds a fresh `next` and keeps `current` (a compromise
of the unused `next`, for example) changes no role of a signing key, so it
needs no bridge. Verifiers need no rule of their own for any of this. The
bridge is a signer obligation, written here so that the client, the
service's verifier and the catalogue's signer all test the same two-trust
case: a document co-signed by A and B with body `"games-current"`, accepted
under N and under N+1, including by a client whose mark already retired A
for that schema.

**The document body names the key's ROLE, never its real id.** The signed
body's `key_id` (§1, §2) is always the literal string `"games-current"` or
`"games-next"` — a reference to a `kind_keys` **role** for kind `"games"`,
exactly as `games-index-v1.schema.json`'s enum already states it, never a
`kind_keys.key_id` value. The **signature envelope**'s own `key_id` (the
plugin envelope's `signatures[].key_id`, a hint for logging and key
selection — astra-registry `bot/lib/sign.mjs` — never trusted for which key
actually signed) carries the real `kind_keys.key_id` that did the signing
(e.g. `"astra-games-2026a"`). A client verifies a games document only against
the two `kind_keys` public keys of kind `"games"` — never an `index_keys` key
and never another kind's `kind_keys` key, whatever either `key_id` claims —
and never uses the body's role string to pick which public key to try.

**The ratchet moves on the UNION** (minice RG delta re-check, 2026-11-05):
a document retires `current` for its schema when **its body names
`"games-next"`, or the `next` public key is among the keys that verified
it**. Either one is enough. A document signed by BOTH keys whose body says
`"games-current"` therefore retires `current`, just as
`spec/content/trust-kind-keys-v1.md` §6 ("verifies under K's next key")
requires. Under the body role alone it would retire nothing, and a §6
client and a games client would disagree on the same bytes. The union is
the refusing reading: it satisfies this section and §6 at once, and a
later `current`-only document is refused under either. A verifier takes
the next state from the verification itself (the role set it collected),
never from re-reading the body.

**The claimed role must be among the keys that verified.** The verifier
tries both of kind `"games"`'s public keys against every offered signature
and collects every role that verified — never stopping at the first
(`spec/content/trust-kind-keys-v1.md` §6). The body's `key_id` must name
one of the roles in that collected set: a document whose `key_id` is
`"games-current"` but that only the `"games-next"` key verifies — or the
reverse — is refused, never accepted on the strength of a role that turned
out not to have signed it. This is what keeps the ratchet above keyed to
what actually verified, rather than to a string the signer wrote. Read
this way, `games-index-v1.md` §3 and `spec/content/trust-kind-keys-v1.md`
§6 could be heard as two different rules — the content contract's "verifies
under K's next key" naming the key that checked out, this spec's own body
`key_id` naming only a claim. This paragraph settles that reading for
games in favour of the stricter one: a claim the signature itself does not
back is refused, not merely logged.

## 3a. References to a catalogue item (packs, `requires`)

A pack member, or a command's or pack's dependency, names a registry or catalogue item by **kind, id and version**. One rule for every kind, agreed 2026-11-01 by the client (astra-4c, astra-ce) and the registry (astra-plugins-ops):

| kind | `id` | version | the bytes the client installs |
|---|---|---|---|
| `games` | the **index entry id**, `entries[].id` (e.g. `someone/peak-astra`) — never the manifest's `[integration].id`, which stays internal to the package | `entries[].version` (semver) | the entry's zip `sha256`, from this signed document |
| `plugin` | the registry plugin id, `^[a-z0-9](?:[a-z0-9-]{0,62}[a-z0-9])$` | `releases[].version` (semver) of the signed `registry/v1/index.json` | the per-platform `releases[].artifacts.<platform>.sha256`, from that signed index |

- A **member** pins an exact version: `{kind, id, version}`. A **dependency** carries a range: `{kind, id, version_req}` (semver requirement).
- **The digest is never copied into the pack as the source of truth.** The client takes it from the signed document at install. A pack may carry a `digest` as a belt; a mismatch with the signed document refuses the install.
- **Why the entry id:** it is the key `games-withdrawn-v1` and the client's ledger use, and one repository can publish more than one entry (a runner's Mono and IL2CPP builds), so neither the repository nor the manifest id tells them apart.
- **Availability:** a published version's bytes never change. A version that is withdrawn (`games-withdrawn-v1`), revoked (`registry/v1/revocations.json`) or delisted refuses NEW installs through a reference; a revoked one is also disabled where installed; a yanked or deprecated one is not offered for new installs and stays where installed.

## 4. Client behaviour on an unknown value

- An entry of unknown `kind` is skipped — it affects only that entry.
- A descriptor with an unknown atom never matches (engine-descriptor-v1.md
  §0, rule 5) — it affects only that entry's offer, never the document.
- An unknown `games[]`/`anticheat[]`/`loaders[]`/`wikis[]` row shape is
  skipped with the same scoping.
- An unknown top-level array (`wikis[]`, to a client older than §2.6) is
  ignored.
- An unrecognised `tier` in `publishers` is not a badge (§2.7): render only on
  `astra_team` or `verified`, never on "some value".
- A `publishers` row whose `github_id` disagrees with the entry's
  `publisher.repo_owner_id` is ignored for that entry; it affects no other.

## 5. Schema

[`schemas/games-index-v1.schema.json`](schemas/games-index-v1.schema.json).
Signature verification, the freshness checks (§1) and the `engine_codes`
ownership rule are run-time facts a JSON Schema cannot express; they are
covered by `tools/check-games-goldens.py` and, on the client side, by D's own
fixtures (merged plan §3.2, lane D "Tests").
