#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
#
# resync-pr.sh — follow Astra's main into ONE standing sync pull request.
#
#   tools/resync-pr.sh                       # Astra checkout found beside this repository
#   tools/resync-pr.sh --astra-repo ../Astra
#   tools/resync-pr.sh --no-push             # do everything locally, keep the worktrees
#   tools/resync-pr.sh -- --skip-ui-kit      # anything after `--` goes to resync-astra.sh
#
# Why this exists: from 2026-11-24 to 2026-12-01 the plugin proto was resynced
# by hand eleven times, each as its own branch, its own pull request and its
# own gate, one per Astra merge that moved the slice, the command schema or
# the UI Kit. tools/resync-astra.sh already does the recipe; what cost the time
# was everything around it. This does the rest:
#
#   1. a throwaway, detached worktree of Astra's freshly fetched origin/main
#      (resync-astra.sh writes into the Astra checkout it is given and refuses
#      a dirty one or one off main, so a desk's own checkout is never touched);
#   2. the ONE open `sync/astra-*` pull request here, if there is one: its
#      branch is checked out and the new resync lands on top of it, with
#      origin/master merged in first when the branch is behind. Only when no
#      such pull request is open does a new branch start from origin/master;
#   3. tools/resync-astra.sh, whose final checks are the gate (check-proto,
#      the lock, the C39 counts, docgen, mirror, the content goldens, and the
#      SDK and example crates COMPILED — see its step 9);
#   4. a plain push (never a force push: the branch only ever moves forward),
#      and a pull request opened only when none was open; an open one gets the
#      new Astra commit in its title.
#
# So however many Astra merges move the protocol between two merges here,
# there is one pull request, and whoever merges it merges all of them at once.
# A plugin change that NEEDS the new protocol does not wait for it: run
# tools/resync-astra.sh on that change's own branch, as its first commits.
#
# Nothing moved → no commit, no push, no pull request; it says so and exits 0.
#
# Build output goes under $TMPDIR (resync-astra.sh's rule too). On a desk where
# /tmp is memory, point TMPDIR at a build disk first.
#
# Commit trailers: RESYNC_COMMIT_TRAILERS and `-- --trailer 'K: v'` reach
# resync-astra.sh unchanged; this script adds none of its own.
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
BRANCH_PREFIX="sync/astra-"

astra_repo=""
no_push=0
resync_args=()

usage() {
    cat <<'USAGE'
usage: tools/resync-pr.sh [--astra-repo <path>] [--no-push] [-- <resync-astra.sh options>]

  --astra-repo <path>  any checkout of the Astra repository; only its git
                       objects and its `origin` are used (a detached worktree
                       of origin/main is made from it and removed afterwards).
                       Default: the `Astra` checkout beside this repository's
                       main checkout, else $ASTRA_REPO.
  --no-push            run the resync and its checks, then stop: nothing is
                       pushed, no pull request is touched, and both worktrees
                       are kept so the result can be read.
  -h, --help           this text
USAGE
}

while [ $# -gt 0 ]; do
    case "$1" in
        --astra-repo) astra_repo="${2:-}"; shift 2 ;;
        --no-push) no_push=1; shift ;;
        -h|--help) usage; exit 0 ;;
        --) shift; resync_args=("$@"); break ;;
        *) printf 'resync-pr: unknown argument %s\n\n' "$1" >&2; usage >&2; exit 2 ;;
    esac
done

log() { printf 'resync-pr: %s\n' "$1"; }
die() { printf 'resync-pr: FAIL %s\n' "$1" >&2; exit 1; }

for tool in git gh; do
    command -v "$tool" >/dev/null || die "$tool is not on PATH."
done

# ---- where Astra is -----------------------------------------------------------
if [ -z "$astra_repo" ]; then
    # The main checkout of this repository (not a worktree's own directory),
    # then its sibling, as CLAUDE.md / AGENTS.md lay the repositories out.
    common_dir="$(git -C "$REPO_ROOT" rev-parse --path-format=absolute --git-common-dir)"
    beside="$(dirname -- "$(dirname -- "$common_dir")")/Astra"
    if [ -d "$beside/.git" ] || [ -f "$beside/.git" ]; then
        astra_repo="$beside"
    else
        astra_repo="${ASTRA_REPO:-}"
    fi
fi
[ -n "$astra_repo" ] && git -C "$astra_repo" rev-parse --git-dir >/dev/null 2>&1 \
    || die "no Astra checkout found (beside this repository, or \$ASTRA_REPO). Pass --astra-repo <path>."
astra_repo="$(cd -- "$astra_repo" && pwd)"

: "${TMPDIR:=/tmp}"
work="$TMPDIR/resync-pr"
mkdir -p "$work"
export TMPDIR

astra_wt="$work/astra"
plugins_wt="$work/plugins"
local_branch=""

cleanup() {
    local rc=$?
    if [ "$no_push" = 1 ]; then
        log "--no-push: kept $plugins_wt and $astra_wt"
        exit "$rc"
    fi
    # Both worktrees are this script's own, made below from nothing; --force
    # because resync-astra.sh leaves ignored build output (astra-ui/node_modules).
    [ -d "$astra_wt" ] && git -C "$astra_repo" worktree remove --force "$astra_wt" 2>/dev/null || true
    [ -d "$plugins_wt" ] && git -C "$REPO_ROOT" worktree remove --force "$plugins_wt" 2>/dev/null || true
    # The local branch only: it was pushed, or it carries nothing.
    [ -n "$local_branch" ] && git -C "$REPO_ROOT" branch -D "$local_branch" >/dev/null 2>&1 || true
    exit "$rc"
}
trap cleanup EXIT

for wt in "$astra_wt" "$plugins_wt"; do
    [ -e "$wt" ] && die "$wt already exists — a previous run kept it (--no-push) or is still running. Remove it with \`git worktree remove\` first."
done

# ---- 1. Astra: a detached worktree at a freshly fetched origin/main -----------
git -C "$astra_repo" fetch --quiet origin main
git -C "$astra_repo" worktree add --quiet --detach "$astra_wt" origin/main
astra_sha="$(git -C "$astra_wt" rev-parse HEAD)"
log "Astra origin/main is ${astra_sha:0:12}"

# ---- 2. here: the open sync pull request's branch, or a new one ---------------
git -C "$REPO_ROOT" fetch --quiet origin
open_prs="$(cd "$REPO_ROOT" && gh pr list --state open --base master --limit 100 \
    --json number,headRefName \
    --jq ".[] | select(.headRefName | startswith(\"$BRANCH_PREFIX\")) | \"\(.number) \(.headRefName)\"")"
[ "$(printf '%s' "$open_prs" | grep -c .)" -le 1 ] \
    || die "more than one open ${BRANCH_PREFIX}* pull request: $(echo $open_prs). Merge or close all but one first."

pr_number=""
if [ -n "$open_prs" ]; then
    read -r pr_number branch <<<"$open_prs"
    local_branch="resync-pr/$branch"
    git -C "$REPO_ROOT" worktree add --quiet -b "$local_branch" "$plugins_wt" "origin/$branch"
    log "continuing pull request #$pr_number ($branch)"
    if ! git -C "$plugins_wt" merge-base --is-ancestor origin/master HEAD; then
        git -C "$plugins_wt" merge --quiet --no-edit origin/master \
            || { git -C "$plugins_wt" merge --abort; die "origin/master does not merge cleanly into $branch. Merge #$pr_number as it is (or close it), then run this again."; }
        log "merged origin/master into $branch"
    fi
else
    branch="${BRANCH_PREFIX}${astra_sha:0:12}"
    local_branch="resync-pr/$branch"
    git -C "$REPO_ROOT" worktree add --quiet -b "$local_branch" "$plugins_wt" origin/master
    log "no open sync pull request; starting $branch from origin/master"
fi
start="$(git -C "$plugins_wt" rev-parse HEAD)"
remote_head="$(git -C "$plugins_wt" rev-parse --verify --quiet "origin/$branch" || true)"

# ---- 3. the resync itself, gated by its own final checks ----------------------
(cd "$plugins_wt" && bash tools/resync-astra.sh --astra-dir "$astra_wt" "${resync_args[@]}")

if [ "$(git -C "$plugins_wt" rev-parse HEAD)" = "$start" ]; then
    log "nothing moved since the last resync — no commit, nothing pushed."
    [ -n "$pr_number" ] && log "pull request #$pr_number stays as it was."
    exit 0
fi
commits="$(git -C "$plugins_wt" log --format='- %s' "${remote_head:-origin/master}..HEAD" --no-merges)"

if [ "$no_push" = 1 ]; then
    log "--no-push: these commits are ready in $plugins_wt:"
    printf '%s\n' "$commits"
    exit 0
fi

# ---- 4. push forward, open or retitle the one pull request ---------------------
git -C "$plugins_wt" push --quiet origin "HEAD:refs/heads/$branch"
title="proto: resync against Astra@${astra_sha:0:12}"
if [ -n "$pr_number" ]; then
    (cd "$plugins_wt" && gh pr edit "$pr_number" --title "$title" >/dev/null)
    log "pushed to $branch; pull request #$pr_number now follows Astra@${astra_sha:0:12}"
else
    body="$(cat <<EOF
Generated by \`tools/resync-pr.sh\`: \`tools/resync-astra.sh\` against Astra@${astra_sha:0:12}, and its final checks passed (check-proto, the lock, the C39 counts, docgen, mirror, the content goldens, and the SDK and example crates compiled).

Later runs push onto this branch instead of opening another pull request, so merging this merges every resync it has collected.

Commits:
$commits
EOF
)"
    url="$(cd "$plugins_wt" && gh pr create --base master --head "$branch" --title "$title" --body "$body")"
    log "opened $url"
fi
