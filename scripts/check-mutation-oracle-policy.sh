#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="${ROOT:-$(git -C "$(dirname "$0")/.." rev-parse --show-toplevel)}"
SOURCE="$REPO_ROOT/docs/mutation-oracle-policy.ncl"
GENERATED="$REPO_ROOT/docs/generated/mutation-oracle-policy.json"
TEMP="$(mktemp)"
trap 'rm -f "$TEMP"' EXIT

export_policy() {
  nickel export "$SOURCE" --format json | sed -n '/^{/,$p'
}

if command -v nickel >/dev/null 2>&1; then
  export_policy >"$TEMP"
else
  nix develop "$REPO_ROOT" -c sh -c \
    'nickel export "$1" --format json | sed -n '\''/^{/,$p'\''' sh "$SOURCE" >"$TEMP"
fi

if ! cmp -s "$TEMP" "$GENERATED"; then
  echo "mutation oracle policy drift: regenerate docs/generated/mutation-oracle-policy.json" >&2
  diff -u "$GENERATED" "$TEMP" >&2 || true
  exit 1
fi

echo "mutation oracle policy generated artifact valid"
