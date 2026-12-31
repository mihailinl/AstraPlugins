#!/usr/bin/env bash
# show-drift.sh <our file> <Astra's file> — how far the two are apart, for whoever may see it.
#
# Astra is a private repository and this one's CI logs are public. A difference to Astra's main names what the next
# version brings, so on GitHub this says how many lines differ and nothing else. On a machine with an Astra checkout
# it shows the first 60 lines of the difference.
set -euo pipefail
[ $# -eq 2 ] && [ -f "$1" ] && [ -f "$2" ] || { echo "usage: tools/show-drift.sh <our file> <Astra's file>" >&2; exit 2; }
if [ -n "${GITHUB_ACTIONS:-}" ]; then
  n=$( { diff -- "$1" "$2" || true; } | grep -c '^[<>]' || true)
  echo "$n line(s) differ. This log is public, so they are not shown: run tools/resync-astra.sh --astra-dir <path-to-Astra> and read its git diff."
else
  { diff -u -- "$1" "$2" || true; } | head -60
fi
