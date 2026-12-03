#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
#
# resync-astra.sh — the whole upstream resync, one command.
#
#   tools/resync-astra.sh --astra-dir ../Astra
#   tools/resync-astra.sh --astra-dir ../Astra --no-commit
#   tools/resync-astra.sh --astra-dir ../Astra --skip-ui-kit --skip-docgen-check
#   tools/resync-astra.sh --astra-dir ../Astra \
#       --trailer 'Co-Authored-By: Name <mail>' --trailer 'Claude-Session: https://...'
#   RESYNC_COMMIT_TRAILERS=$'Co-Authored-By: Name <mail>\nClaude-Session: ...' tools/resync-astra.sh ...
#
# Commit trailers come from the caller, never from this file: a repeatable
# --trailer 'Key: value', and/or RESYNC_COMMIT_TRAILERS (newline-separated).
# With neither, the commits carry no trailer. (This script used to hardcode one
# agent's attribution and a long-dead session id, so every agent had to rewrite
# the trailers and a human got an agent's name on their commit.)
#
# Astra main moves the plugin proto slice and the UI Kit out from under this
# repository with no warning: nothing here subscribes to Astra's commits. The
# first sign USED TO BE `proto (upstream drift)` or `proto (vendored copies)`
# turning red in a pull request that touched neither file — any open PR, the
# moment an unrelated Astra commit landed, because ci.yml's proto-upstream job
# compared an ordinary pull_request/push against Astra's LIVE main. On
# 2026-11-05 that happened three times in one day, and each time a human
# re-typed the same eight-step recipe by hand from tools/sync-proto.sh's
# comments, gen-proto-lock.sh's comments and CONTRIBUTING.md's generated-files
# table — which is also why `proto/ASTRA_PROTO.lock` now pins an ordinary
# pull_request/push to the Astra commit this script last resynced against
# (see gen-proto-lock.sh's `astra_commit` comment and ci.yml's "decide which
# Astra ref..." step). The first sign today is the daily schedule run or
# release-sdks.yml's own live gate going red — a run this script's caller did
# not necessarily trigger, but one that is always about THIS repository being
# behind, never about an unrelated PR.
# The docs digest swap (step 7 below) was forgotten once, which is how a proto
# resync turned the `mirror` job red too — a second CI failure with no
# connection to the first one a reader could see without already knowing this
# script's step 7 exists.
#
# This runs the whole recipe end to end and stops being able to forget a step.
# It is read-only about *whether* the protocol or the UI Kit actually moved:
# `tools/gen-proto-lock.sh` already proves that byte-for-byte, so this trusts
# it rather than re-deciding it. If nothing moved, this makes no commit — the
# steps below ran, found no diff, and said so.
#
# WHAT THIS DOES NOT DO: decide that a protocol or UI Kit change is SAFE. It
# regenerates what the generators say to regenerate and runs the checks CI
# runs. A change that is syntactically consistent but semantically wrong is a
# human's to catch in the PR this script opens.
#
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

astra_dir=""
no_commit=0
skip_ui_kit=0
skip_docgen_check=0
# Caller-supplied trailers: the env var's lines first, then each --trailer.
trailers=()
while IFS= read -r _t; do [ -n "$_t" ] && trailers+=("$_t"); done <<<"${RESYNC_COMMIT_TRAILERS:-}"

usage() {
    cat <<'USAGE'
usage: tools/resync-astra.sh --astra-dir <path> [OPTIONS]

  --astra-dir <path>     a checkout of the Astra repository, at the commit to
                         follow. The top of a flat checkout (since Astra
                         c703cabb6, 2026-10-23) or a checkout with astra-rs/
                         at its top (v0.2.7 or earlier) — this script tells
                         the two apart the same way CI's proto-upstream job
                         does, and resolves every path under whichever root
                         actually carries tools/proto-slice.
  --no-commit            run every generation step and stage the result, but
                         stop before the first commit this script would make.
                         Nothing after that commit point runs (the UI Kit
                         check and the final checks both need a clean,
                         committed tree at a known SHA).
  --skip-ui-kit          skip the UI Kit resync (step 8). The final checks
                         still run against whatever UI Kit state is already
                         committed.
  --skip-docgen-check    skip `tools/docgen/gen.py --check` in the final
                         checks, and with it the `cargo build --release`
                         of astra-plugin-cli that check needs. Everything
                         else in the final checks still runs.
  --trailer 'K: v'       a trailer for every commit this script makes; repeat it
                         for several. Added to any in $RESYNC_COMMIT_TRAILERS
                         (newline-separated). Neither given: no trailer.
  -h, --help             this text
USAGE
}

while [ $# -gt 0 ]; do
    case "$1" in
        --astra-dir) astra_dir="${2:-}"; shift 2 ;;
        --no-commit) no_commit=1; shift ;;
        --skip-ui-kit) skip_ui_kit=1; shift ;;
        --skip-docgen-check) skip_docgen_check=1; shift ;;
        --trailer) [ -n "${2:-}" ] || { printf 'resync-astra: --trailer needs a value.\n' >&2; exit 2; }
                   trailers+=("$2"); shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) printf 'resync-astra: unknown argument %s\n\n' "$1" >&2; usage >&2; exit 2 ;;
    esac
done

log()  { printf 'resync-astra: %s\n' "$1"; }
die()  { printf 'resync-astra: FAIL %s\n' "$1" >&2; exit 1; }

# commit_with_trailers <message>: commit the index with the caller's trailers
# (git interpret-trailers keeps them in one block under the body, de-duplicated).
commit_with_trailers() {
    local args=() t
    for t in "${trailers[@]}"; do args+=(--trailer "$t"); done
    if [ "${#args[@]}" -gt 0 ]; then
        printf '%s\n' "$1" | git interpret-trailers "${args[@]}" | git commit --quiet -F -
    else
        printf '%s\n' "$1" | git commit --quiet -F -
    fi
}

[ -n "$astra_dir" ] || { printf 'resync-astra: --astra-dir is required.\n\n' >&2; usage >&2; exit 2; }
[ -d "$astra_dir" ] || die "$astra_dir is not a directory."
ASTRA_DIR="$(cd -- "$astra_dir" && pwd)"

# Same two shapes gen-proto-lock.sh's usage text documents, resolved the way
# ci.yml's "locate the daemon's tree in that checkout" step resolves them —
# the caller hands us a checkout, this script does not ask it which shape it
# is, it looks.
if [ -f "$ASTRA_DIR/tools/proto-slice/Cargo.toml" ]; then
    ASTRA_ROOT="$ASTRA_DIR"
elif [ -f "$ASTRA_DIR/astra-rs/tools/proto-slice/Cargo.toml" ]; then
    ASTRA_ROOT="$ASTRA_DIR/astra-rs"
else
    die "$ASTRA_DIR carries tools/proto-slice/Cargo.toml at neither its top nor astra-rs/. Not an Astra checkout with the slicer on it."
fi

# ── disk placement: dedicated build dirs, never the repos themselves ───────
: "${TMPDIR:=/tmp}"
mkdir -p "$TMPDIR"
: "${CARGO_TARGET_DIR:=$TMPDIR/resync-astra-cargo-target}"
mkdir -p "$CARGO_TARGET_DIR"
export TMPDIR CARGO_TARGET_DIR

# ---- 1. refuse a dirty tree, on both sides ---------------------------------
[ -z "$(git -C "$REPO_ROOT" status --porcelain)" ] || die "this checkout ($REPO_ROOT) is dirty. Commit or stash before resyncing."
[ -z "$(git -C "$ASTRA_DIR" status --porcelain)" ] || die "the Astra checkout ($ASTRA_DIR) is dirty. resync-astra writes into it (step 2 regenerates the committed slice in place); it must start clean."
log "both checkouts are clean"

# ---- 1b. refuse an Astra checkout that is not actually on main -------------
#
# This script's whole output is a pin: proto/ASTRA_PROTO.lock's astra_commit
# becomes the commit ci.yml's proto-upstream job compares an ordinary
# pull_request/push against instead of Astra's live main (see
# gen-proto-lock.sh's astra_commit comment). That guarantee is worth exactly
# as much as "this commit is really Astra history" — a detached commit, a
# stale fork, or a branch that will never reach main would pin just as
# green as a real resync, and look identical in every file this script
# writes. Fetching main fresh (rather than trusting whatever `origin/main`
# this checkout already has) catches a checkout whose remote has since
# moved past a commit it once called main, too.
git -C "$ASTRA_DIR" fetch -q origin main
if ! git -C "$ASTRA_DIR" merge-base --is-ancestor HEAD origin/main; then
    die "$ASTRA_DIR's HEAD ($(git -C "$ASTRA_DIR" rev-parse --short HEAD)) is not an ancestor of its origin/main. Resync against a checkout that is actually on Astra's main — not a feature branch, a detached commit, or a stale fork — or the pin this writes would mean nothing."
fi
log "$ASTRA_DIR's HEAD is on Astra's origin/main"

astra_sha="$(git -C "$ASTRA_DIR" rev-parse HEAD)"
log "following Astra@${astra_sha:0:12}… ($ASTRA_DIR, root $ASTRA_ROOT)"

# ---- 2. slice: regenerate Astra's own committed slice, in place -----------
#
# The slicer bakes CARGO_MANIFEST_DIR in at compile time (its own, not ours),
# so where WE run it from never matters to what it reads or writes — only
# --manifest-path does. What matters is CARGO_TARGET_DIR: proto-slice is its
# own workspace root (see its Cargo.toml's `[workspace]` comment), so without
# an override it would write a `target/` into the Astra checkout. Running
# with --check here would only prove Astra's astra.proto and Astra's own
# committed slice agree — a fact Astra's own CI already owns — so this runs
# it in WRITE mode and then asks git whether anything moved: that is the
# proof that the committed slice (what step 3 is about to copy) is in fact
# current. If the slicer is stale, this says so and stops; fixing it is a
# commit in Astra, not here.
log "slicing: cargo run --manifest-path tools/proto-slice/Cargo.toml (in $ASTRA_ROOT)"
(
    cd "$ASTRA_ROOT"
    CARGO_TARGET_DIR="$CARGO_TARGET_DIR/proto-slice-astra" \
        cargo run --quiet --manifest-path tools/proto-slice/Cargo.toml
)
if ! git -C "$ASTRA_ROOT" diff --quiet --exit-code -- astra-proto/generated/plugin.proto; then
    printf 'resync-astra: FAIL Astra'"'"'s committed astra-proto/generated/plugin.proto was stale —\n' >&2
    printf '                    regenerating it from astra.proto changed it. That is a bug in\n' >&2
    printf '                    Astra (its own CI should have caught this), not in this repo.\n' >&2
    printf '                    Left the regenerated bytes in place at %s for inspection:\n\n' "$ASTRA_ROOT" >&2
    git -C "$ASTRA_ROOT" diff -- astra-proto/generated/plugin.proto | head -60 >&2
    exit 1
fi
log "Astra's committed slice is current — nothing moved when regenerated"

# ---- 3. copy the canonical slice in, and fan it out to the vendored copies -
cp -- "$ASTRA_ROOT/astra-proto/generated/plugin.proto" "$REPO_ROOT/proto/plugin.proto"
bash tools/sync-proto.sh

# ---- 4. python stubs: protoc + the documented sed, with the toolchain the --
#         committed stubs themselves record -------------------------------
PY_PROTO_DIR="astra-plugin-sdk-python/astra_plugin_sdk/proto"
grpc_ver="$(sed -n "s/^GRPC_GENERATED_VERSION = '\(.*\)'\$/\1/p" "$PY_PROTO_DIR/plugin_pb2_grpc.py" | head -n1)"
[ -n "$grpc_ver" ] || die "$PY_PROTO_DIR/plugin_pb2_grpc.py has no GRPC_GENERATED_VERSION to pin to."
venv_dir="$TMPDIR/grpc-$grpc_ver"
if [ ! -x "$venv_dir/bin/python" ]; then
    log "creating venv for grpcio-tools==$grpc_ver at $venv_dir"
    uv venv --python 3.12 "$venv_dir" >/dev/null
fi
uv pip install --python "$venv_dir/bin/python" --quiet "grpcio-tools==$grpc_ver"
log "regenerating Python stubs with grpcio-tools==$grpc_ver"
(
    cd astra-plugin-sdk-python
    "$venv_dir/bin/python" -m grpc_tools.protoc \
        -I astra_plugin_sdk/proto \
        --python_out=astra_plugin_sdk/proto \
        --grpc_python_out=astra_plugin_sdk/proto \
        astra_plugin_sdk/proto/plugin.proto
    sed -i 's|^import plugin_pb2 as plugin__pb2$|from . import plugin_pb2 as plugin__pb2|' \
        astra_plugin_sdk/proto/plugin_pb2_grpc.py
)
"$venv_dir/bin/python" tools/check-python-stubs.py

# ---- 5. TypeScript descriptor ----------------------------------------------
log "regenerating the TypeScript descriptor"
(cd astra-plugin-sdk-ts && bun install --frozen-lockfile >/dev/null && bun run generate)

# ---- 6. the upstream lock ---------------------------------------------------
bash tools/gen-proto-lock.sh --astra-dir "$ASTRA_ROOT"

# ---- 7. docs: the protocol reference page, then the digest prefixes that ---
#         mirror.py pins in every translation --------------------------------
PROTOCOL_EN="docs/en/reference/protocol.md"
extract_surface() { grep -oE 'surface-sha256: [0-9a-f]{16}' "$1" | head -n1 | sed 's/^surface-sha256: //'; }
extract_plugin()  { grep -oE '(^|[^-a-z])sha256:[0-9a-f]{16}' "$1" | head -n1 | sed 's/^.*sha256://'; }

old_surface="$(extract_surface "$PROTOCOL_EN")"
old_plugin="$(extract_plugin "$PROTOCOL_EN")"
[ -n "$old_surface" ] && [ -n "$old_plugin" ] || die "$PROTOCOL_EN carries no surface-sha256/sha256 prefix to track before regenerating — docgen's protocol.py must have changed shape."

python3 tools/docgen/gen.py --only protocol

new_surface="$(extract_surface "$PROTOCOL_EN")"
new_plugin="$(extract_plugin "$PROTOCOL_EN")"
[ -n "$new_surface" ] && [ -n "$new_plugin" ] || die "$PROTOCOL_EN carries no surface-sha256/sha256 prefix after regenerating."

if [ "$old_surface" != "$new_surface" ] || [ "$old_plugin" != "$new_plugin" ]; then
    log "digest moved: surface ${old_surface}… -> ${new_surface}…, plugin ${old_plugin}… -> ${new_plugin}…"
    # The locale set, derived the way docs/tools/mirror.py derives it (from
    # the tree, not a list hand-copied into this script): every translation
    # that carries a protocol.md beside English's.
    for f in docs/*/reference/protocol.md; do
        loc="$(basename "$(dirname "$(dirname "$f")")")"
        [ "$loc" = en ] && continue
        sed -i \
            -e "s/surface-sha256: ${old_surface}/surface-sha256: ${new_surface}/g" \
            -e "s/sha256:${old_plugin}/sha256:${new_plugin}/g" \
            "$f"
        log "  updated $f"
    done
else
    log "digest unchanged (${new_surface}…) — no translation to touch"
fi

python3 docs/tools/mirror.py >/dev/null
log "mirror.py: all locales still agree with English"

# ---- 8. commit proto + docs, then the UI Kit (which needs a clean tree) ---
#
# Committing first rather than through a temporary commit: sync-ui-kit.mjs's
# cross-repository mode takes an explicit --plugins-ref and refuses to run
# against a tree that is dirty OR at any SHA other than that ref (its whole
# point is pinning the comparison to two named commits, not "whatever is
# checked out"). A temporary commit would need to be either kept (indistinguishable
# from just committing) or undone with a reset (which, after a real commit
# already landed on this branch, risks exactly the branch-state confusion
# `git reset --hard` warnings exist for). Committing for real is the simpler
# of the two and leaves nothing to clean up.
proto_paths=(
    proto/plugin.proto proto/PROTO_VERSION proto/ASTRA_PROTO.lock
    astra-plugin-sdk/proto/plugin.proto
    astra-plugin-sdk-python/astra_plugin_sdk/proto/plugin.proto
    astra-plugin-sdk-python/astra_plugin_sdk/proto/plugin_pb2.py
    astra-plugin-sdk-python/astra_plugin_sdk/proto/plugin_pb2_grpc.py
    astra-plugin-sdk-ts/src/generated
    docs
    astra-plugin-sdk/CHANGELOG.md astra-plugin-sdk-python/CHANGELOG.md astra-plugin-sdk-ts/CHANGELOG.md
)
git add -- "${proto_paths[@]}"
proto_commit=""
if [ -n "$(git status --porcelain -- "${proto_paths[@]}")" ]; then
    # The protocol moved, so every sentence C39 compares with it is now stale
    # (each unreleased CHANGELOG's "gained F fields on M messages ..." and the
    # count in docs/*/versioning.md). Rewrite them from C39's own counter, and
    # refuse to commit if C39 still disagrees (a sentence it could not read).
    python3 tools/check-protocol-counts.py --rewrite --astra-sha "${astra_sha:0:9}"
    changelog_paths=(astra-plugin-sdk/CHANGELOG.md astra-plugin-sdk-python/CHANGELOG.md astra-plugin-sdk-ts/CHANGELOG.md)
    git add -- "${changelog_paths[@]}" docs
    if ! python3 tools/check-protocol-counts.py >"$TMPDIR/c39.out" 2>&1; then
        grep -E '^(FAIL|       )' "$TMPDIR/c39.out" >&2 || true
        die "C39 still disagrees after the rewrite, so this would commit a red tree. The FAIL lines above carry the numbers it expects (also: python3 tools/check-protocol-counts.py --count sdk-vX.Y.Z); fix the CHANGELOG sentence by hand, then re-run."
    fi
    log "C39: CHANGELOG and versioning.md counts rewritten from the proto and agree with it"
    if [ "$no_commit" = 1 ]; then
        log "--no-commit: proto/docs changes staged for review. Stopping before the commit."
        git status --short -- "${proto_paths[@]}"
        exit 0
    fi
    commit_with_trailers "$(cat <<EOF
proto: resync against Astra@${astra_sha:0:12}

tools/resync-astra.sh ran the full upstream recipe (slice, vendored
copies, PROTO_VERSION, the Python and TypeScript generated stubs,
ASTRA_PROTO.lock, and the protocol reference docs in every locale)
against this Astra commit. Without this, the vendored copies and the
docs digests drift from a moved protocol one step at a time, and each
drifted file is a separate, unrelated-looking CI failure — which is
how a single upstream resync turned both \`proto (vendored copies)\`
and \`mirror\` red on 2026-11-05 with no comment connecting the two.
EOF
)"
    proto_commit="$(git rev-parse HEAD)"
    log "committed proto+docs resync: ${proto_commit:0:12}"
else
    log "nothing to change: proto and docs already match Astra@${astra_sha:0:12}"
fi

# ---- 8b. command schema: vendor Astra's own generated JSON Schema ---------
#
# astra-core/schemas/portable-command.schema.json is schemars' own reading
# of the exact type the client parses a command into — the shape authority
# spec/content/ingest-v1.md §6 points readers at, and what
# tools/check-content-goldens.py's COMMAND_SCHEMA_TABLE checks every command
# golden against. Nothing on this side regenerates it, only copies it in, so
# without this step a schema that moved upstream would silently stop being
# the client's own types — the same kind of silent drift that let a command
# golden disagree with the real client twice before (AstraPlugins#154).
SCHEMA_SRC="$ASTRA_ROOT/astra-core/schemas/portable-command.schema.json"
SCHEMA_DEST="$REPO_ROOT/spec/content/schemas/portable-command-v1.schema.json"
SCHEMA_LOCK="$REPO_ROOT/spec/content/schemas/PORTABLE_COMMAND_SCHEMA.lock"
[ -f "$SCHEMA_SRC" ] || die "$SCHEMA_SRC not found in this Astra checkout — astra-core/schemas moved or was renamed."

schema_commit=""
cp -- "$SCHEMA_SRC" "$SCHEMA_DEST"
# A plain sha256sum(1)-checkable lock, so degraded-mode CI (a fork PR, no
# token, no Astra checkout to diff against) can still refuse a HAND edit to
# the vendored copy: `sha256sum -c` on this file, nothing bespoke to parse.
# Full-mode CI does the real thing instead — a byte-for-byte diff against a
# live Astra checkout — and this lock is rewritten every run so it always
# describes whatever is committed, never a stale prior resync.
(cd "$REPO_ROOT/spec/content/schemas" && sha256sum portable-command-v1.schema.json > "$SCHEMA_LOCK")
git add -- "$SCHEMA_DEST" "$SCHEMA_LOCK"
if [ -n "$(git status --porcelain -- "$SCHEMA_DEST" "$SCHEMA_LOCK")" ]; then
    if [ "$no_commit" = 1 ]; then
        log "--no-commit: the portable-command schema changed. Stopping before the commit."
        git status --short -- "$SCHEMA_DEST" "$SCHEMA_LOCK"
        exit 0
    fi
    commit_with_trailers "$(cat <<EOF
spec(content): resync the portable-command schema against Astra@${astra_sha:0:12}

astra-core/schemas/portable-command.schema.json moved upstream; nothing
here regenerates it, only tools/resync-astra.sh copies it in, so without
this commit tools/check-content-goldens.py's COMMAND_SCHEMA_TABLE would
go on checking every command golden against a schema that is no longer
the client's own types.
EOF
)"
    schema_commit="$(git rev-parse HEAD)"
    log "committed command schema resync: ${schema_commit:0:12}"
else
    log "nothing to change: the portable-command schema already matches Astra@${astra_sha:0:12}"
fi

ui_kit_commit=""
if [ "$skip_ui_kit" = 1 ]; then
    log "--skip-ui-kit: leaving the UI Kit as already committed"
else
    log "UI Kit: syncing against $ASTRA_ROOT/astra-ui"
    (cd "$ASTRA_ROOT/astra-ui" && bun install --frozen-lockfile >/dev/null)
    plugins_sha="$(git -C "$REPO_ROOT" rev-parse HEAD)"
    node tools/sync-ui-kit.mjs --astra-dir "$ASTRA_ROOT" --astra-ref "$astra_sha" --plugins-ref "$plugins_sha"
    # docs/*/4-sdk/ui-kit.md is generated from tools/ui-docs and the kit's
    # contract.json (its Astra floor, its components). A snapshot that moves
    # either one leaves those pages stale, and ci.yml's gen-ui-docs --check
    # goes red over files nobody here edited (#243, 2026-12-03).
    node tools/gen-ui-docs.mjs >/dev/null

    ui_paths=(astra-plugin-ui astra-plugin-cli/vendor/astra-plugin-ui astra-plugin-cli/src/templates/ui_assets.rs docs/*/4-sdk/ui-kit.md)
    git add -- "${ui_paths[@]}"
    if [ -n "$(git status --porcelain -- "${ui_paths[@]}")" ]; then
        if [ "$no_commit" = 1 ]; then
            log "--no-commit: UI Kit changes staged for review. Stopping before the commit."
            git status --short -- "${ui_paths[@]}"
            exit 0
        fi
        commit_with_trailers "$(cat <<EOF
ui-kit: resync the vendored snapshot against Astra@${astra_sha:0:12}

tools/sync-ui-kit.mjs --check is what the "UI Kit" CI job runs, and it
only ever reports drift — nothing regenerates the vendored snapshot or
the CLI's resource table automatically, so without this commit the next
CI run on this branch would go red over a file nobody here edited.
EOF
)"
        ui_kit_commit="$(git rev-parse HEAD)"
        log "committed UI Kit resync: ${ui_kit_commit:0:12}"
    else
        log "nothing to change: UI Kit already matches Astra@${astra_sha:0:12}"
    fi
fi

# ---- 9. final checks -------------------------------------------------------
log "final checks:"
bash tools/check-proto.sh
bash tools/gen-proto-lock.sh --astra-dir "$ASTRA_ROOT" --check
python3 tools/check-protocol-counts.py
if [ "$skip_docgen_check" = 1 ]; then
    log "--skip-docgen-check: not building astra-plugin-cli or running docgen --check"
else
    log "building astra-plugin-cli --release (docgen --check reads its clap definitions)"
    cargo build --quiet --release --manifest-path astra-plugin-cli/Cargo.toml
    ASTRA_PLUGIN_BIN="$CARGO_TARGET_DIR/release/astra-plugin" python3 tools/docgen/gen.py --check
fi
python3 docs/tools/mirror.py >/dev/null
log "mirror.py: ok (re-checked post-commit)"
node tools/gen-ui-docs.mjs --check >/dev/null
log "gen-ui-docs.mjs --check: ok (the UI Kit pages match the kit's contract)"
python3 tools/check-content-goldens.py >/dev/null
log "check-content-goldens.py: ok (every command golden still parses against the resynced schema)"
# Every check above compares proto TEXT and counts; none of them runs rustc.
# A new proto field breaks every Rust struct literal of its message (E0063),
# and on 2026-11-30 that is how a resync that passed all of the above left
# astra-plugin-sdk's own test fixture uncompilable — found only when the
# telegram-client 0.6.0 release built nothing on any platform. So compile what
# builds the generated types: the SDK with its tests, and every example that
# takes the SDK by path.
log "compiling astra-plugin-sdk (all features, tests included)"
cargo test --quiet --all-features --no-run --manifest-path astra-plugin-sdk/Cargo.toml
for manifest in examples/*/Cargo.toml; do
    grep -qE 'path *= *"[./]*astra-plugin-sdk"' "$manifest" || continue
    log "compiling $(dirname -- "$manifest") (all targets)"
    cargo check --quiet --locked --all-targets --manifest-path "$manifest"
done
log "the SDK and the examples that use it by path compile against the resynced proto"

# ---- 10. summary ------------------------------------------------------------
echo
echo "resync-astra: summary"
echo "  Astra followed:    ${astra_sha:0:12}"
echo "  surface-sha256:    ${old_surface}… -> ${new_surface}…"
echo "  plugin sha256:     ${old_plugin}… -> ${new_plugin}…"
if [ -n "$proto_commit" ]; then
    echo "  proto+docs commit: $proto_commit"
else
    echo "  proto+docs commit: none (no change)"
fi
if [ -n "$schema_commit" ]; then
    echo "  command schema commit: $schema_commit"
else
    echo "  command schema commit: none (no change)"
fi
if [ "$skip_ui_kit" = 1 ]; then
    echo "  UI Kit commit:     skipped (--skip-ui-kit)"
elif [ -n "$ui_kit_commit" ]; then
    echo "  UI Kit commit:     $ui_kit_commit"
else
    echo "  UI Kit commit:     none (no change)"
fi
if [ -z "$proto_commit" ] && [ -z "$schema_commit" ] && [ -z "$ui_kit_commit" ]; then
    echo "resync-astra: nothing to change."
fi
