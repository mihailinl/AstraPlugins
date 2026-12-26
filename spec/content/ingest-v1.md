<!--
SPDX-License-Identifier: GPL-3.0-or-later
Copyright (C) 2026 Minice — https://minice.ai
-->

# Content ingest — what the server refuses, and in which order (v1)

**Normative.** Source: design note §3.3 (validation), §11a.8 (zip cloaking),
§11a.10 (models and animsets), §10 "Hostile goldens". Every refusal is HTTP 422
with the token named here, never 401 or 403 (§3.1); the full list is
[`reason-codes.yaml`](reason-codes.yaml). The door shapes (`begin`, chunks,
`finalize`) are §3.1–§3.2 of the note and frozen there; their own tokens
(`chunk_out_of_range`, `chunk_conflict`, the eligibility refusals) belong to the
door table, not to this page.

**The refusal body.** Every content door answers a refusal as the
`astra.plugins.error/1` schema: `{"schema": "astra.plugins.error/1", "error":
<token>, "message": <compiled sentence>}`, plus an integer `retry_after`
(seconds) when and only when the token is `rate_limited`. The status is
**422 for every content refusal**, including `rate_limited` and
`unavailable` — the content doors do not follow the general service table's
409/410/429/503 split (`plugins-core::refusal`); they always answer 422. A
`Retry-After` HEADER is set only alongside `rate_limited`'s `retry_after`
field; `unavailable` carries neither the field nor the header at a content
door. `message` is one of the compiled sentences in
`plugins-api/src/guest/reason_codes/content.rs` (§1 above), never built from
request data.

`tools/check-content-goldens.py` `ingest_bundle` / `ingest_command` is a stdlib
reading of this page over `testdata/content/archives/` and
`testdata/content/commands/`. The real ingest is Rust (lane L1, `plugins-ingest`);
it MUST give the same first code for every golden.

## 1. Before any byte

**Publishing is CLOSED until CSAM hash matching is configured** (design note
§8a, `arch/after-m1` `2fcd18d49`; the owner made it a gate, 2026-11-01). The
knob `content.csam.scanners` compiles to `[]`, and with no scanner configured
the `begin` door refuses **every** content kind with
**`E_CONTENT_PUBLISHING_CLOSED`**, before any other check. A client renders it
as a closed state ("publishing is not open yet"), never as an error, and does
not retry it as one. RU stays closed the same way until Stage 2.

**Publishing is closed by REGION where the operator has not opened it**
(design note §7a, `arch/after-m1` `c791fe7d9`; the owner, 2026-11-01: EU and
EEA closed at launch, browsing and downloads open everywhere). The knob
`content.publish_regions = {mode: allow|deny, regions: [ISO 3166-1 alpha-2]}`
compiles to `{mode: allow, regions: []}`, which lets nobody publish. The region
is the account's country claim if minice-id ever carries one, and otherwise the
country the edge derives from the request (a trusted header). **An unknown
country is closed.** Nothing about it is stored. `begin` refuses with
**`E_PUBLISH_REGION_CLOSED`**, and a client renders it as a closed state
(«Публикация в вашем регионе пока недоступна»), never as an error.

**Publishing requires a PUBLIC NAME (handle)** (architect minice-b9,
2026-11-03; Astra `e506c8d12`, Terms 2.4, Privacy INTL 12.5 / RU 8.9.5, G49). A
person must choose a public name in minice-id before publishing Workshop
content: the handle comes from the minice-id claims `minice:handle` and
`minice:display_name`, which minice-id mints only once the person has set
one, and both claims are public. `begin` refuses with
**`E_CONTENT_HANDLE_REQUIRED`**, and a client renders it as "choose a public
name first", at `/profile#public-name`.

**The order of the `begin` checks:**
1. `E_CONTENT_PUBLISHING_CLOSED`;
2. the publish permission;
3. `E_PUBLISH_REGION_CLOSED`;
4. the sanction check;
5. `E_CONTENT_HANDLE_REQUIRED`;
6. everything below.

**The eligibility read.** `GET content/publish/eligibility?kind=<kind>` answers
`{allowed: bool, reason: null | "publishing_closed" | "not_owner" |
"region_closed" | "suspended" | "handle_required"}` from the SAME function as
`begin`'s first three checks, the sanction check and the handle check, so a
client can show the state before the person starts and the two answers can
never disagree.

At `begin`, against the DECLARED values: the size caps (§2), the author's
quota (`E_CONTENT_QUOTA`), the per-author caps of design §3.1, the declared
bundle sha256 against the blocklist (`E_CONTENT_BLOCKED`), and **every
`BeginRequest.parts[].licence` / `DeclaredPart.licence`** (common-v1.md
§3.1.1):

- **absent, or `null`, means no declaration** — not a check failure, simply
  nothing to validate for that part;
- a PRESENT value must be one of the closed SPDX ids or a well-formed
  `custom:<URL>` (common-v1.md §3.1.1's exact grammar), or the whole `begin`
  is refused with **`E_CONTENT_LICENCE_DECLARATION_INVALID`** — a bundle with
  nine declared parts and one malformed entry refuses all nine, not eight.
  The refusal BODY carries only the token and the compiled message (see
  "The refusal body" above); it does not name the part digest. A client
  validates its own declarations locally against the bundle it is sending,
  so it already knows which part failed. The digest is only in the
  server's refusal detail and its log, for an operator reading afterwards.
  An EMPTY string or a whitespace-only one is PRESENT and malformed, never
  treated as absent;
- **two declared parts sharing a part digest must declare the SAME
  licence** — a `begin` naming one digest twice with two different
  declarations is refused the same way; the same digest with the same
  declaration twice is fine.

Also at `begin`: **the item's own licence, `BeginRequest.licence`**
(common-v1.md §3.1.2) — one string of the same grammar, the licence the
entry of a `command` or a `character` carries:

- for a `command` and a `character` it is REQUIRED: absent or `null` is
  **`E_CONTENT_LICENCE_UNDECLARED`**, before any byte is uploaded;
- a present value that fails the grammar is
  `E_CONTENT_LICENCE_DECLARATION_INVALID`, for every kind — a `model` or an
  `animset` does not need one (their entry's licence is their one part's),
  and a present one is validated and then ignored.

It is the item's licence only. It declares nothing for any part, so it never
stands in for a missing `parts[].licence`.

At `finalize`: the assembled file's sha256 and size equal what `begin`
declared (`E_CONTENT_DIGEST_MISMATCH`).

**The scan itself** (§8a) runs on the images the extraction reads, including
textures embedded in a VRM, GLB or glTF (through a `bufferView`, a `data:` URI or
a relative file). No automatic check finds everything: this one looks only for
material that is already known, and it does not read every kind of file. A
scanner **error or timeout**, or an image the extraction cannot decode,
**holds** the version with **`F_CONTENT_CSAM_UNSCANNED`**: it is never published
unscanned, whatever the §8 policy says. What a MATCH does (hide,
sanction, quarantine, report) is §8a's and has no code here.

## 2. Size caps (knobs; compiled to these values, every kind compiled CLOSED)

| | cap | code |
|---|---|---|
| a character / model / animset bundle | 64 MiB (`bundle_max_bytes`) | `E_CONTENT_TOO_LARGE` |
| the VRM body entry | 50 MiB (`vrm_max_bytes`) | `E_CONTENT_TOO_LARGE` |
| a command artefact | 1 MiB (`command_max_bytes`) | `E_CONTENT_TOO_LARGE` |
| one author's live objects plus every upload session whose staging bytes still exist, at its declared size | 1 GiB | `E_CONTENT_QUOTA` |
| an image | ≤ 8192 px per side and ≤ 64 Mpx | `E_CONTENT_IMAGE_DIMENSIONS` |
| an audio file | a type on the audio allowlist | `E_CONTENT_MEDIA_TYPE` |
| one `animpack.toml` | 256 KiB | `E_BUNDLE_MANIFEST` |
| the settings file plus each PACK-ROOT `animpack.toml` (`animpack.toml` at the zip root of a `.astrapack`, or `animpacks/<id>/animpack.toml` in a `.astrachar` — never a deeper `clips/animpack.toml`, which is an ordinary file), together | 2 MiB | `E_BUNDLE_MANIFEST` |

Both TOML caps are mirrored in the engine (astra-companion-4e), so the two
disagree only if one side's compiled default drifts from the other — the same
risk the per-config-struct defaults elsewhere in this estate exist to avoid.

## 3. A bundle: the order of the checks

A character, model or animset bundle is a zip whose **last** entry is
`astrachar.json` (astra-companion `docs/character-files.md` §1–2,
`src/config/bundle/manifest.rs` `BundleManifest`). The archive rules are the
companion importer's, copied under `plugins/COPIED.md`. **The order is part of the contract**, so a multi-fault
archive has ONE defined first code:

1. The steps run in the table's order, and each step runs over **all** entries
   before the next step begins.
2. **Step 3 begins with a zip64 pre-pass over ALL directory entries**, then runs
   its remaining checks entry by entry. So a zip64 marker on any entry
   (`E_ZIP_END_RECORD`) wins over, say, an earlier entry's encryption (golden
   `order-zip64-before-encrypted`).
3. **The 32 MiB glTF JSON budget is step 5**: it reads headers and each entry's
   first 16 bytes, before step 6 and before any entry is inflated whole.
4. Within a step, entries are taken in directory order (which step 3 makes the
   file's order), and one entry's checks in the order the row lists them.

**The first step that fails decides the code.** A server may report more, but
the first is the answer, and the one every golden pins.

| step | rule | code |
|---|---|---|
| 1 | **the end record.** The LAST end-record signature in the file's final 65,557 bytes must end the file exactly (`offset + 22 + comment_length = file length`); one disk; both counts equal; its directory must END where the record begins and START with a directory header, and walking exactly the counted number of directory entries must consume exactly `cd_size` bytes — an entry past the count is seen by a reader that walks the directory and not by one that trusts the count (`E_ZIP_HEADERS_INCONSISTENT`; golden `count-short-of-directory`). **No zip64 in v1, in any spelling**: an entry count of `0xFFFF`, a `cd_size` or directory offset of `0xFFFFFFFF`, any directory entry whose compressed size, uncompressed size or local-header offset is `0xFFFFFFFF`, and any `0x0001` extra field in a central or local header are all `E_ZIP_END_RECORD` (goldens `zip64-*`; OPEN.md O-7). (`config/archive/end_record.rs`: the crate searches backwards and skips a record that fails its checks, so a decoy record once let it index millions of entries behind a count of one) | `E_ZIP_END_RECORD` |
| 2 | **the entry count**, read from that record BEFORE any index is built: ≤ 4,096 | `E_ARCHIVE_TOO_MANY_ENTRIES` |
| 3 | **first, a zip64 pre-pass over ALL entries** (the zip64 refusals of step 1: a `0xFFFFFFFF` size or offset, a `0x0001` extra field in a central or local header); **then** per directory entry: not encrypted (flag bit 0); method Stored (0) or Deflate (8) only; not a link: **whenever the made-by host is not DOS (0) and the external attributes' high 16 bits are non-zero**, those bits are a unix mode and must be a regular file or a directory — zip 9.2.0's `get_unix_mode` reads them for ANY non-DOS host, so a host-19 or host-10 symlink is a symlink (goldens `symlink-host-19`, `symlink-host-10`); no Unicode Path extra field (`0x7075`) on any entry, **in its central OR its local header** (the crate refuses it in either, `read/mod.rs:446`; golden `upath-local-only`); the local header names the same bytes, the same method, the same encryption bit and **the same bit 3**; **bit 3 on a Stored entry is refused outright**; the local CRC and sizes equal the central ones, or — with bit 3 — are all zero; with bit 3 the data descriptor sits exactly at the data's end (its `PK\x07\x08` signature optional, no zip64 form) and its CRC and sizes equal the central record's, Deflate included; a directory entry carries no data; and **the entries tile the file**: the first local header at offset 0, each entry's data (and descriptor) followed at once by the next local header, the last one ending exactly where the directory starts — no gap (where a cloaked entry hides), no overlap (a second reading of the same bytes), no prepended data (OPEN.md O-21); and **the directory lists the entries in ascending local-offset order** (golden `manifest-first-by-offset`) | `E_ARCHIVE_ENCRYPTED`, `E_ARCHIVE_METHOD`, `E_ARCHIVE_LINK`, `E_ZIP_HEADERS_INCONSISTENT` |
| 4 | every name: valid UTF-8; the part-digest path rules ([`part-digest-v1.md`](part-digest-v1.md) §2); `archive::safe_rel` (no `.` segment, no `:`, no NUL, no Windows device name — `con` `prn` `aux` `nul`, `com` and `lpt` followed by a digit **or a superscript `¹` `²` `³`**, **`conin$`, `conout$`**, case-insensitively, with or without an extension — no surrounding whitespace or trailing dot); ≤ 240 bytes; ≤ 16 segments; unique under **the fold key `lower(upper(lower(upper(NFC(name)))))` — the round trip applied TWICE — with the full, locale-independent Unicode case mappings** (once leaves `ß` → `ss` and `ẞ` U+1E9E → `ß` apart, which APFS folds together; twice is a fixed point on every pair below; N8, golden `name-fold-capital-sharp-s`) — `to_lowercase()` alone keeps ſ/s, µ/μ, ς/σ and ı/i apart while NTFS and APFS merge them, and ß/ss collide (`ß` → `SS` → `ss`, the refusing direction); goldens `name-fold-long-s`, `-micro`, `-final-sigma`, `-dotless-i`, `-sharp-s`, and `-kelvin` (K U+212A, which the NFC rule already refuses); **and no path both a file and the directory of another entry** (`a.png` beside `a.png/b.png`, compared under the same fold key) (goldens `name-device-superscript`, `name-device-conin`, `file-and-directory`) | `E_ARCHIVE_NAME_UNSAFE` |
| 5 | ≤ 128 MiB uncompressed in total; ≤ 100 : 1 per deflated entry; **and at most 32 MiB of glTF JSON in the whole archive** — the sum of every GLB's declared first-chunk length and every `.gltf`'s size, read from headers before any is parsed (B1: a server held 1.9 GB of memory on seven 16 MiB `.gltf` in a 30 MiB archive; a client must not build an archive the server refuses; golden `gltf-total-over-32mib`, built in memory; the 128 MiB case is L1's, at test time, since a committed fixture would be over 1.3 MiB). Decompression is streamed against a byte budget and NEVER trusts a declared size | `E_ARCHIVE_TOO_LARGE`, `E_ARCHIVE_RATIO` |
| 6 | `.vrm .glb .png .jpg .webp .ktx2` are Stored | `E_ARCHIVE_MUST_BE_STORED` |
| 7 | **the raw read** (§11a.8): every Deflated entry, bit 3 or not, is inflated from its raw bytes and the deflate stream must end EXACTLY at the central directory's `compressed_size`, with the inflated length and CRC equal to the declared ones (drain the inflater before judging the end); the bit-3 descriptor rule itself is checked at step 3 | `E_ZIP_HEADERS_INCONSISTENT` |
| 8 | **the manifest**: `astrachar.json` is the last entry — by directory order, which step 3 made the same as position in the file — ≤ 1 MiB, parses as a JSON **object** (games round 3, astra-plugins-ops-42: a manifest of `[]` or any other non-object JSON is refused here, not left to crash the next line's `.get` — golden `manifest-not-object`), with no duplicate member name, `format` ∈ {`astra.character`, `astra.animpack`}, a supported `format_version` (1) and `schema` (5). Every other file is listed in its `files` with an equal `sha256:` digest and size, and every listed file exists. The verified list becomes the `content_file` rows. **An animation pack's kind, read from its own `animpack.toml` (part-digest-v1.md §1), must agree with whatever kind the bundle's manifest also declares for it** — the `.astrachar` `packs[]` entry for that pack's id, or a `.astrapack` manifest's own top-level `kind` — the same name-agrees-with-content rule as the GLB magic; `animpack.toml` must be TOML 1.0, UTF-8 without a byte-order mark (part-digest-v1.md §1, the same grammar games manifest.md §2.6.1 pins for `astra-gi.toml`), with its `[animpack]`, when present, a table; a file that does not parse, a BOM, TOML 1.1-only syntax, an `[animpack]` not a table, or a `[animpack] kind` present but not a string, is refused the same way, never defaulted (goldens `pack-kind-manifest-disagrees`, `astrapack-kind-disagrees`, `pack-toml-unparsable`, `pack-kind-not-string`, `pack-animpack-not-table`, `pack-toml-bom`, `pack-toml-1-1-syntax`). **Both §2 TOML size caps are checked HERE too, in this order, before step 10's format and before the settings file's own TOML-parses check (which stays after step 10): the 2 MiB total first (pure byte-counting, nothing to parse), then each pack-root `animpack.toml`'s own 256 KiB cap** (goldens `pack-toml-oversized`, `pack-toml-total-oversized`, `pack-toml-nine-small-packs`, `pack-toml-at-cap`, `pack-toml-total-at-cap`, `pack-toml-deep-not-counted`; `pack-toml-total-oversized-plus-utf16` pins the order against a settings file that would otherwise fail its own check first) | `E_BUNDLE_MANIFEST`, `E_BUNDLE_FILE_UNLISTED`, `E_BUNDLE_FILE_DIGEST` |
| 9 | **the blocklist**: no FILE has a `file_sha256` in `content_blocked_file`, and the bundle is not an object deleted for `rights` or `security`. An object deleted as `refused` or `unreferenced` blocks nothing | `E_CONTENT_BLOCKED` |
| 10 | **the format**: **a GLB or `.gltf` is READABLE, whole, in every part** — unreadable is refused, never treated as "plain" (which an animset part does not judge): a GLB whose first chunk is not JSON, a JSON chunk over 16 MiB, a `.gltf` over 16 MiB (both sizes checked before anything is parsed), JSON that does not parse or is not an object, a duplicate member (below), and nesting deeper than 128 (the top-level object is depth 1) are all `E_CONTENT_FORMAT` (goldens `glb-json-over-16mib` and `gltf-over-16mib`, built in memory and pinned by sha256; `glb-invalid-json`, `gltf-invalid-json`, `gltf-too-deep`; `animset-gltf-depth-128` is accepted); **a GLB is whole** — its header's total length equals the file's size and its first chunk ends inside it, so a JSON chunk declared past EOF is not read as the bytes that happen to be there (golden `vrm-chunk-past-eof`); **no external reference** — `images` and `buffers`, when present, must be JSON arrays, and every element an object (games round 3: `"images": 5` once crashed the reader with TypeError, and `"images": {"0": {"uri": "https://…"}}` — which a JS loader still reads by the key `"0"` — passed an element-only check silently, so the external uri inside was never looked at; both are now refused by their SHAPE alone, before any `uri` inside is read; goldens `gltf-images-not-array`, `gltf-images-object`); in a GLB every `images[].uri` and `buffers[].uri` is a `data:` URI; in a `.gltf` each is percent-decoded EXACTLY ONCE and the DECODED path judged: a raw `?`, `#` or `\` is refused outright (a loader strips/splits on these before it even looks at `%`); a `%` not followed by two hex digits, bytes that are not valid UTF-8 once decoded, a control character, or a decoded string that still contains `%` (double-encoded — decoding `%252e%252e` AGAIN, instead of refusing the leftover `%` after one pass, would reach `..`) are all refused; the decoded path then has no scheme, no `..`, no leading `/`, no `\` and resolves inside the same part to a file present in the archive — so `Base%20Color.png` (legitimate glTF escaping for a space, goldens `animset-gltf-percent-space`) is accepted while `..%2f..%2fetc%2fpasswd` is still refused, now because the DECODED `../../etc/passwd` fails the `..` test rather than because `%` itself was forbidden (N2; golden `pct`; `gltf-uri-escape`; `gltf-percent-double-encoded`, `gltf-percent-malformed`; `animset-gltf-relative-uri` is accepted); **no nested bundle** — any entry whose bytes begin with a zip signature (`PK\x03\x04`, `PK\x05\x06`, `PK\x07\x08`), whatever its name or extension, is refused: pack members are catalogue REFERENCES (`packs-index-v1.md`), so a content upload never needs a bundle nested inside a bundle, and no allowed part type's own magic collides with one of these three (a GLB starts `glTF`; PNG, JPEG, WebP/WAV, KTX2, OGG, FLAC and FBX each have their own; TOML/JSON settings are UTF-8 text) — games judges an embedded bundle recursively, by its own choice (`spec/games/`), but that is a different format and this rule is content-only (goldens `nested-astrachar-in-astrapack`, `nested-astrachar-renamed-dat`); **a name and its content agree** — an entry that begins with the GLB magic `glTF` is named `.vrm`, `.glb` or `.vrma`, and an entry so named begins with it; **byte-order marks** (N1, revised with astra-companion-5f): **TEXT kinds** — `.gltf`, `.json`, `.toml` — must be UTF-8: one that begins with a UTF-16 or UTF-32 BOM (`FF FE`, `FE FF`, `00 00 FE FF`, `FF FE 00 00`) is refused, and a `.gltf` that begins with a UTF-8 BOM is refused too (glTF 2.0 requires UTF-8 JSON without one; elsewhere the sniff skips it). **Every other entry is binary as far as a BOM goes** — a glTF `.bin` buffer of floats can begin `FF FE` — so it is refused only if, after a UTF-16/32 BOM, the following code units decoded in that encoding are optional JSON whitespace, then `{`, then a top-level `asset` key under the same tolerant sniff; otherwise it is accepted. A random binary would need a BOM, then `{` in that encoding, then a top-level `asset` key, so a false refusal is negligible (goldens `animset-gltf-bin-bom` accepted; `gltf-json-utf16` — `clips/avatar.json` — `gltf-utf16-dat`, `toml-utf16`, `gltf-with-bom` refused); **and a text glTF is named `.gltf`**: an entry NOT so named whose bytes are a JSON object with a top-level `asset` member (sniffed: a leading UTF-8 BOM is skipped — three.js's `TextDecoder` strips it, so such a file loads as glTF after a rename; golden `gltf-json-utf8-bom` — then the first non-whitespace byte is `{`, and only the top-level KEYS are read: the sniff decides on a top-level `asset` key alone, **whether or not the rest of the file parses** — golden `gltf-sniff-garbage`, `{"asset":1,<garbage>`) is refused, so a glTF cannot escape the verdict as `clips/avatar.json` or `accessories/x/model.json` (S5; goldens `gltf-named-json-in-animset`, `gltf-named-json-accessory`); `body.file` ends in `.vrm` and is glTF binary carrying the `VRM` (0.x) or `VRMC_vrm` (1.0) extension (goldens `body-renamed-bin`, `accessory-glb-renamed`); **no GLB or `.gltf` — the body, an accessory, an animset clip, in any part and of any class — has a duplicate member name in its glTF JSON** (one reader's `allowRedistribution: false` is another's `true`; a JSON that does not parse must never fall through to "plain", which an animset part does not judge — goldens `vrm-duplicate-key`, `accessory-duplicate-key`, `animset-glb-duplicate-key`); images and audio as §2; **and, last, an animset holds a clip** — a `.astrapack` with no clip file under `clips/` (animsets-index-v1.md §2.1: `.fbx`, `.glb`, `.gltf`, `.vrma`, and for a 2D pack `.png`, `.webp`) is refused, because its index entry's `clips` could never be at least 1 (golden `animset-no-clips`). **Exempt:** a pack embedded in a game-integration release whose `animpack.toml` has at least one `[[clips]]` row and every row's `file` starts `builtin:` (a clip compiled into the engine: no bytes), because a GI-embedded pack never enters the animsets index; a mixed pack, a pack with no `[[clips]]` row and any standalone `.astrapack` stay refused (goldens `animset-builtin-only-in-gi`, `animset-builtin-and-missing-file-in-gi`, `animset-no-clip-rows-in-gi`, `animset-builtin-only-standalone`) | `E_CONTENT_FORMAT` |
| 11 | **the licence verdict** on every entry that begins with the GLB magic and on every `.gltf` (§4) — chosen by CONTENT, never by extension. **An avatar-classified entry (a 0.x `VRM` or 1.0 `VRMC_vrm` extension, §4) outside a character's or model's own part — in an animations or art pack part — is refused whatever its verdict: Allowed, Unknown and Prohibited all refuse** (§4.3; a pack part's own GLBs/`.gltf` never reach the verdict at all otherwise) | `E_CONTENT_LICENCE_CONFLICT`, `E_CONTENT_LICENCE_REFUSED`, `E_CONTENT_AVATAR_IN_PACK`, `E_CONTENT_LICENCE_UNDECLARED`; flag `F_CONTENT_VRM_META_UNKNOWN` |
| 12 | every listed file is in exactly one part (§5) or is the character's settings; the derived parts equal the declared ones (§6) | `E_CONTENT_FILE_OUTSIDE_PARTS`, `E_CONTENT_PARTS_MISMATCH` |

Rust `zip` ≥ 9.0.5 with `ZipArchive::validate_header_consistency`, plus the two
extra checks of step 7, is the server's implementation (§11a.8); the crate
version is pinned in both repositories as the extractor is. Python's `zipfile`
is fooled by a hidden-entry cloak — the stdlib checker here reads raw headers
for that reason.

### 3.1 The cloaking probes (referenced, not copied)

AstraPlugins PR #122 commits these; each MUST be refused with
`E_ZIP_HEADERS_INCONSISTENT`, and the ingest test pins them by sha256 until the
PR merges:

| file | commit | sha256 |
|---|---|---|
| `testdata/zip-cloaking/slack.zip` | `daa9f05` | `71511e42a17bb35af2db71c72f2a45fe95754ce73ddfcda417968a77a92fe6f3` |
| `testdata/zip-cloaking/upath.zip` | `daa9f05` | `4649643cdf69d4e2f650209d73b49c190ea8d9a7d80888d5c1c174af093fc59f` |
| `testdata/zip-cloaking/stored-dd.zip` | `62e8106` | `3841c473f7ade57d1efca72aa33847d9508773df2147797a8bdb873828f691fb` |

## 4. The VRM licence verdict

ONE function, copied from astra-companion `src/vrm/meta.rs` `read_licence`, run
on **every entry whose bytes begin with the GLB magic `glTF`** (whatever it is
called — step 10 then refuses a GLB under a non-GLB name) **and on every
`.gltf` text file** (its whole content is the glTF JSON), not only the body. The rule is this
page's §4.2, aligned with astra-ce's legal G4/G5; the games gate applies the same
rule since AstraPlugins #123 (`516ba38`, `spec/games/manifest.md` §2.7.3 as that
PR amends it), which superseded #120 (`d1da665`).

**A GLB is classified by its glTF JSON extensions, never by its name**
(coordinator, 2026-11-01). One declaring `VRMC_vrm_animation` (in `extensions`
or `extensionsUsed`) and **no** avatar extension — neither 0.x `VRM` nor 1.0
`VRMC_vrm` — is an ANIMATION: its part needs the `animations` rights
confirmation, not the avatar verdict below, so it is not held for missing
licence meta (golden `animset-vrma`). One carrying an avatar extension anywhere
is an AVATAR and gets the verdict whatever it is called, so a renamed avatar
cannot pass as an animation (golden `vrma-avatar-prohibited`). A PLAIN one — no
avatar extension and no `VRMC_vrm_animation` — gets the verdict **only in a
character or model part** (the body, an accessory); in an animset part, or any
part that is not a character's or model's, it takes that part's rights
confirmation and is never held as Unknown (goldens `animset-plain-glb`, accepted,
and `character-plain-glb-accessory`, held). This is the games gate's rule too
(AstraPlugins #123), so the two agree file for file.

### 4.1 Three outcomes, handled separately

- **`Allowed`** passes.
- **`Unknown`** — no VRM licence meta at all, or meta that cannot be read — is
  **held** for a moderator with `F_CONTENT_VRM_META_UNKNOWN`, whatever §8's
  policy says. Never published without a moderator, never a refusal.
- **`Prohibited`** is refused, `E_CONTENT_LICENCE_REFUSED`.

### 4.2 The rule

- **meta present, a field absent** → the field takes its SPEC DEFAULT
  (astra-companion `src/vrm/meta.rs:80-100`): 1.0 `allowRedistribution → false`,
  `avatarPermission → onlyAuthor`; 0.x `licenseName` absent → prohibited,
  `allowedUserName → OnlyAuthor`. So an absent field REFUSES.
- Each meta gives two readings, exactly as astra-companion `src/vrm/meta.rs`
  reads them (`licence_of`, `redistribution_of`, at astra-companion
  `origin/main` `045b0bf`), plus the design's permission rule:

  | | value | reading |
  |---|---|---|
  | 1.0 `allowRedistribution` | `true` | allowed |
  | | `false`, absent, or not a bool (`"true"` is a string) | prohibited |
  | 0.x `licenseName` | `CC0`, or any token beginning `CC_` | allowed |
  | | `Redistribution_Prohibited`, absent, or not a string | prohibited |
  | | `Other`, or **any other token** | **unknown** (the terms are elsewhere) |
  | 1.0 `avatarPermission` / 0.x `allowedUserName` | `everyone` / `Everyone` | allowed |
  | | `onlyAuthor`, `onlySeparatelyLicensedPerson` / `OnlyAuthor`, `ExplicitlyLicensedPerson`, absent (the spec default `onlyAuthor` / `OnlyAuthor`), or not a string | prohibited — named-person licences are refused (open question 8; astra-ce's G5) |
  | | **any other token** | **unknown** |

- The meta's verdict: `Prohibited` if either reading is prohibited; else
  `Unknown` if either is unknown; else `Allowed`. **An unrecognised token is
  never Allowed**: "anything else → Allowed" in the design note covers the
  RECOGNISED permissive values only (coordinator, 2026-11-01). `Unknown` holds
  the version for a moderator (§4.1). Goldens `vrm0-licence-other`,
  `vrm0-user-unrecognised`, `vrm1-avatar-unrecognised` (held),
  `vrm1-redistribution-string` (refused), `model-vrm0-cc-by-nc` (accepted).
- The usage flags go to the index's `licence.usage`.
- **A file carrying BOTH metas is judged on both** (the engine reads 1.0 first
  for display; the verdict here reads both). If their verdicts differ — an
  `Unknown` against an `Allowed` included →
  `E_CONTENT_LICENCE_CONFLICT`. (A reader that stops at the first meta it finds
  would pass `testdata/content/archives/hostile/vrm-metas-disagree.astrachar`,
  whose 0.x meta allows and whose 1.0 meta prohibits; the games gate did, until
#123 — OPEN.md O-2, closed.)

### 4.3 A part with no licence at all

A part with neither readable VRM meta nor a declared licence (`licence_source`
none) → `E_CONTENT_LICENCE_UNDECLARED`.

**An avatar file belongs to a character's or model's OWN part, never to a
pack (G5/W1, architect's decision after a review found a decoy avatar could
both lift a pack's hold and silently override the author's own declared
licence).** `glb_class` (§4) classifies a GLB or `.gltf` by its extensions
alone, never by its part — so an avatar extension can appear in an animations
or art pack exactly as easily as in a body. **Whenever it does, the entry is
refused with `E_CONTENT_AVATAR_IN_PACK`, whatever its verdict would have
been** — Allowed, Unknown and Prohibited all refuse (§3 step 11). An
`.vrma` (animation-only, no avatar extension) and a plain GLB are unaffected:
neither is ever classified `avatar`.

This makes a pack part's rights source exactly one of two things, never
both at once:

- **On a character's or model's own part (the body, an accessory): the meta
  wins, unchanged.** A part with a readable, Allowed VRM meta needs no
  declaration. Any declaration present is still VALIDATED at `begin` like
  any other present value (§1 above; common-v1.md §3.1.1) — a malformed
  string refuses the begin whether or not the part it names turns out to
  have VRM meta — but it is ignored AT INGEST: it is never mapped, never
  flagged, and plays no further part once the part has a verdict. A part
  whose only VRM file is `Unknown` is held (§4.1, `F_CONTENT_VRM_META_UNKNOWN`)
  and a declaration there is ignored the same way: the hold already stands,
  and the flag is `F_CONTENT_VRM_META_UNKNOWN` alone, never combined with
  `F_CONTENT_LICENCE_DECLARED`.
- **On every other part (animations, art, audio): the ONLY rights
  source is the declaration**, because `E_CONTENT_AVATAR_IN_PACK` has
  already refused any avatar file that would otherwise contend for the
  verdict. Undeclared → `E_CONTENT_LICENCE_UNDECLARED`, as above. A command
  is not a bundle (§5): its upload is one JSON artefact, which carries no
  media, only references, so its `command` part takes no PART declaration.
  The licence its entry carries is the item's own, `BeginRequest.licence`
  (§1; common-v1.md §3.1.2), which is not a part's rights source and is not
  what this section holds a version for: **`F_CONTENT_LICENCE_DECLARED` is
  raised by a part declaration, never by the item declaration alone**:
  a declaration outside the closed list is refused at `begin`, every object
  the list maps to passes `licence-allowed`, and review is a label, not a
  gate (OPEN.md O-26).

**The declared licence (G5/W1; agreed with the client, astra-d6, and the
architect, minice-b9).** `BeginRequest.parts[].licence` /
`DeclaredPart.licence`, validated at `begin`, before any byte of the bundle
is uploaded (§1 above; `E_CONTENT_LICENCE_DECLARATION_INVALID`).

- **A declared licence ALWAYS holds the version for a moderator**, with
  **`F_CONTENT_LICENCE_DECLARED`** — for an established author too, and even
  though the string itself was already validated at `begin`: the licence
  object is signed, but a human confirms the mapping was the right one for
  THIS content before it publishes. The flag is emitted ONCE per version,
  however many declared parts it has, never once per part.
- The server maps the declared string to the signed licence object
  (common-v1.md §3.1.1) from the pinned table there. The declaration itself
  carries no other field — no usage flags, no commercial detail — all of
  which the mapping fixes to `unknown` or `null`.
- `null` or an absent `licence` on a part means no declaration, exactly as
  today. An EMPTY string or a whitespace-only one is a malformed
  declaration, not "none" — `E_CONTENT_LICENCE_DECLARATION_INVALID`, same as
  any other malformed string (common-v1.md §3.1.1).
- **Two declared parts that are byte-for-byte the SAME part (an identical
  part digest) must declare the SAME licence.** A `begin` naming the same
  digest twice with two different declarations is refused
  (`E_CONTENT_LICENCE_DECLARATION_INVALID`); the same digest with the same
  declaration twice is fine — the same bytes under two ids is not a new
  question, and a server that let the answer change on a whim would be
  letting a second declaration retroactively launder the first.

### 4.4 The games gate's goldens (AstraPlugins #123)

AstraPlugins #123 (`spec/games-vrm-conflict-kindkeys`, commit `516ba38`) moved
the games gate onto this page's rules and replaced #120's goldens; its
`testdata/games/content/vrm/gen.py` regenerates every file below byte for byte
(checked 2026-11-01). The server's verdict runs these and requires identical
outcomes, pinned by sha256 (design §3.3). `tools/check-content-goldens.py` runs
every one of them, and §3.1's probes, whenever the file is present with the
pinned sha256 (`CONTENT_EXTERNAL_ROOT` points it at another checkout); with a
checkout of `516ba38`, all 22 externals gave the outcome below, and every one
equals #123's own recorded verdict.

| `testdata/games/content/vrm/` | sha256 | verdict |
|---|---|---|
| `allowed-vrm1.vrm` | `c57da68629797f068d4000f9bf23091c000eada6982ef138cbc7e112543abd1a` | Allowed |
| `allowed.vrm` | `73d0f78566d9e4be98c544482c038f88894fab213c04be4ce2286e000d053eea` | Allowed |
| `refused-vrm0-absent-fields.vrm` | `4e77fe322fbc305f8b6aa4687beea0ee4077bccfb024bc06d3d6399994ab310f` | Prohibited |
| `refused-vrm0-named-people.vrm` | `07541a94a5aab6829217da869e37d2ea55a6828e136ce907f54c13265280fd42` | Prohibited |
| `refused-vrm0-only-author.vrm` | `641a9506d0415428d4cdd70ad0ff386b7e049734f737ab15f35fc761bf5100ad` | Prohibited |
| `refused-vrm0-redistribution-prohibited.vrm` | `6b3be446a9f8978cfcf7d78529561f068e4ffb245ea66ca9b849d198c43bb113` | Prohibited |
| `refused-vrm1-absent-fields.vrm` | `c62fb976efa4bd2780612b69788aa884e30997e4d08d31e4b0366d0bb97b6e0a` | Prohibited |
| `refused-vrm1-named-people.vrm` | `2d05c4134c2c35a009687d9a786b7952271ba699c9a4dbb831ef99e941c04e6c` | Prohibited |
| `refused-vrm1-only-author.vrm` | `77f3ea67d6bdf8406986d6f96ffd4d047ef86444aa9d78395859662d3adddb56` | Prohibited |
| `refused-vrm1-redistribution-false.vrm` | `b9a924b811ce5cdc898533144d2dbd37bf50a95d065b8dafc2dc57ae573d9127` | Prohibited |
| `refused-vrm1-redistribution-string.vrm` | `5430e39773e48cfbf03668d38be3ab034f31415738b302b55a2f895b90ea5121` | Prohibited |
| `unknown-no-meta.vrm` | `ad4ad6ba48e49548eb373fda5a6c4d5d369022f3b4a9573869aab95b5f657c81` | Unknown |
| `unknown-vrm0-licence-other.vrm` | `be954a9422ee33471131a3d38353363e8bb8d4ea7e37c7f30e299fc7c0548c5d` | Unknown |
| `unknown-vrm0-licence-unrecognised.vrm` | `e5eaa822262e27f4ae90b6ef7a6e340c9bd6199237038335ae88978c8b1bfe97` | Unknown |
| `unknown-vrm0-user-unrecognised.vrm` | `a488f7305c523de80692b3ee686a275580caad9423d3ae56c7a11ff1877ffb2b` | Unknown |
| `unknown-vrm1-avatar-unrecognised.vrm` | `908ff51c96bb43254bc4d3a37c935f9d5226a6986d80df872d9dde3d4c100dba` | Unknown |
| `vrm-metas-agree.vrm` | `7e3659f5f24a4321f93f99dfcebab31a6c613d12263347eab32dad2213d4d7f5` | Allowed |
| `vrm-metas-disagree.vrm` | `7eec68abf107f779f1ab1a05a18ba20878b7356779441c91a103a5b0900f106e` | Conflict (`E_CONTENT_LICENCE_CONFLICT`) |
| `vrm-metas-unknown-vs-allowed.vrm` | `2f866f53ad2eb0b9e670c4f734599d29bee125e8016dc0bf2550ae1c55280e48` | Conflict (`E_CONTENT_LICENCE_CONFLICT`) |

As a content BODY, `unknown-no-meta.vrm` (a GLB with no VRM extension at all)
fails step 10 before the verdict runs; as an accessory `.glb` it is Unknown and
held, and in an animset it is not judged (§4 above). The verdict function's own
outcome is Unknown either way (OPEN.md O-6).

## 5. Parts

The server derives the parts from the verified file list (part-digest-v1.md
§1), each with its part root (§2: paths relative to it, `""` for a single-file
part): the body named by `astrachar.json` `body.file`; each `animpacks/<id>/` —
or, in a `.astrapack`, the whole zip as ONE pack at the zip root — **whose
kind (`animations` or `art`) is read from its OWN `animpack.toml`, never
assumed, and never read from the container alone** (part-digest-v1.md §1;
refusal on disagreement with a manifest-declared kind is step 8's);
each `accessories/<id>/` folder; each standalone image; each audio file. **Every other listed file is refused**
(`E_CONTENT_FILE_OUTSIDE_PARTS`, golden `file-outside-parts`) — a file in no part
would be published without any rights confirmation covering it — except the
character's SETTINGS: **exactly one file, at exactly `<character.dir>/character.toml`**
(astra-companion `docs/character-files.md`: `characters/<id>/character.toml`),
at most 256 KiB, that decodes as UTF-8 and parses as TOML (`E_CONTENT_FORMAT`
otherwise; golden `settings-mp3-bytes`). Any OTHER file named `.toml` is an
ordinary file and needs a part like any other (golden `settings-second-toml`). A
model has exactly one part (`character`), an animset exactly one (`animations`,
or `art` for 2D), and the index says so (models-index-v1.md, animsets-index-v1.md).

A character's root `thumb.png` is a standalone image like any other — an
`art` part, with its own declared licence, so it raises `F_CONTENT_LICENCE_DECLARED`
— and is ALSO the second source of her entry's `thumbnail`, which lists the
publisher's re-encoding of the source, never its bytes (common-v1.md §3.3 and
§3.3.1; goldens `character-thumb-credits`, `character-thumb-undeclared`).
**Astra's export does not put its card render into the bundle: it uploads it
as the preview, so a character publish raises no licence hold for the
picture.** **An uploaded preview is not a part** (common-v1.md §3.3.1): it is
one image the author uploads in the same session, outside the artefact of a
model or a character — declared by `BeginRequest.preview` (`{sha256, size}`,
kind `model` or `character` only, 1 byte to 1 MiB; on any other kind `begin`
answers 422 `invalid_body`) and sent by `PUT content/uploads/{upload_id}/preview`
(one body, matching that `sha256` and `size`, PNG, WebP or JPEG by its magic
bytes) — so it is not in the bundle, enters no part digest, and has no
declared licence or rights confirmation of its own; it passes the admission
hook (§1) as itself, the same bytes the author uploaded. It is the
publisher's door (the plugins service's content upload session). At
`finalize` a preview that is missing or cannot be decoded never refuses the
version: the answer carries `"preview": "missing"` or `"preview": "unreadable"`;
the hook's verdict on it is the version's, as its verdict on the bundle is
(§1), so a preview the hook holds holds the version. **An animset's part holds at least one clip
file** (animsets-index-v1.md §2.1), checked at step 10.

## 6. Declared versus derived

The server refuses parts that differ from what the client declared at `begin`
(`E_CONTENT_PARTS_MISMATCH`); a command's capabilities, danger, platforms and
requires per [`capabilities-v1.md`](capabilities-v1.md) (`E_COMMAND_FORMAT`,
`E_COMMAND_UNKNOWN_ACTION`, `E_COMMAND_UNKNOWN_TRIGGER`,
`E_COMMAND_PLUGIN_UNNAMED`, `E_COMMAND_CAPS_MISMATCH`,
`E_COMMAND_REQUIRES_MISMATCH`, `E_COMMAND_REQUIRES_UNLISTED`). The `declared`
values are kept for the mismatch record; the index carries only the derived.

The derivation above reads a command's SHAPE by hand; the authority for that
shape is [`schemas/portable-command-v1.schema.json`](schemas/portable-command-v1.schema.json)
— a byte-identical vendor of the client's own generated JSON Schema of the
type it actually parses a command into (Astra
`astra-core/schemas/portable-command.schema.json`), kept current by
`tools/resync-astra.sh` and drift-checked against Astra main in CI.
`tools/check-content-goldens.py` runs every command golden
(`testdata/content/commands/{valid,hostile}/`) through it. Two things it does
not express: (a) a graph node's `data` is a free object
(`additionalProperties: true`) — only the client's own node reader gives its
keys meaning, never this schema; the one key the ingest bounds there,
`retry_count` (at most 10, [`capabilities-v1.md`](capabilities-v1.md) §1), is
checked by the extractor; (b) a repeated JSON member name, caught
separately (`E_COMMAND_FORMAT`) by a raw-text scan that runs before any
parser — including this schema — ever sees the bytes. A
capability/danger/requires mismatch between a claim and the derived set is
never a shape question either way: both can be well-formed and still
disagree, which is this section's job, not the schema's.

## 7. References to other items, against the SERVED documents

Every check below reads the documents the registry SERVES (verified under
their kind keys, `E_SERVED_UNVERIFIED` when one does not verify), never the
service's own tables, so Almaty cannot vouch for what it cannot get signed
(design §4 F1).

| upload | rule | code |
|---|---|---|
| pack | ≤ 64 members (knob) | `E_PACK_TOO_MANY_MEMBERS` |
| pack | a member is never a pack | `E_PACK_NESTED` |
| pack | a `game-integration` member is refused until `astra.games.index/1` is served | `E_PACK_MEMBER_KIND_UNSERVED` |
| pack | each `{kind, id, version}` is a listed entry of its kind and no served withdrawn row covers it | `E_PACK_MEMBER_UNLISTED` |
| pack | `digest` equals that entry's `artefact.sha256` | `E_PACK_MEMBER_DIGEST` |
| character | each `requires {kind: model\|animset, id, version}` is listed and not withdrawn | `E_CHARACTER_REQUIRES_UNLISTED` |
| character | `digest` equals that entry's single part digest | `E_CHARACTER_REQUIRES_DIGEST` |
| command | each required plugin has a listed, unrevoked version matching `version_req` | `E_COMMAND_REQUIRES_UNLISTED` |
| any | the slug's reserved prefixes, as for plugins | `E_ID_RESERVED_PREFIX` |

The same checks run again on every later withdrawal, as the cascade of
common-v1.md §6.4.

## 8. Goldens

`testdata/content/archives/valid/` — a body-only model, the wave animset (whose
part is the ASCII part-digest golden), a settings-only character.
`testdata/content/archives/hostile/` — one per row of §3 and §4: a decoy end
record, trailing junk, 10,001 entries, `..`, a non-NFC name, a case collision,
a C1 control character, a symlink, an encrypted entry, a gap between entries,
overlapping entries, a directory entry carrying data, a ratio bomb, a deflated
VRM, a manifest with a duplicate key, a glTF JSON with a duplicate key, a local header naming another file, a Unicode Path extra field, the
manifest first, an unlisted file, a wrong digest, a prohibiting `.glb` beside
an allowed body, redistribution prohibited, a field absent, named people, the
two metas disagreeing, no meta (held), not a GLB, no VRM extension, the allowed
body under a new name against a blocklist, and an audio part with no licence.
Chunk-level refusals (a chunk number past the last, a last chunk too long) are
the door's and lane L1's test.
