#!/usr/bin/env bash
set -euo pipefail
unset CDPATH

readonly MISSING_TOOL_EXIT_CODE=127
readonly REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
readonly REPO_FLAKE="git+file://$REPO_ROOT"
readonly -a OCTET_CARGO_ARGS=(
  run
  --quiet
  -p
  seaglass-script-tools
  --bin
  octet-check
  --
)

cd "$REPO_ROOT"

if command -v cargo >/dev/null 2>&1; then
  exec cargo "${OCTET_CARGO_ARGS[@]}" "$@"
fi

if command -v nix >/dev/null 2>&1; then
  exec nix develop "$REPO_FLAKE" -c cargo "${OCTET_CARGO_ARGS[@]}" "$@"
fi

printf '%s\n' \
  'error: Octet requires Cargo or Nix; enter `nix develop` or install Nix so the repository can provide Cargo.' \
  >&2
exit "$MISSING_TOOL_EXIT_CODE"
