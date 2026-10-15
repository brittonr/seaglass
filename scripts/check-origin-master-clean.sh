#!/usr/bin/env bash
set -euo pipefail

REMOTE_NAME="origin"
BRANCH_NAME="master"
EXPECTED_STATUS="## ${BRANCH_NAME}...${REMOTE_NAME}/${BRANCH_NAME}"
REMOTE_REF="refs/heads/${BRANCH_NAME}"

repo_root=$(git rev-parse --show-toplevel)
cd "$repo_root"

git fetch "$REMOTE_NAME" "$BRANCH_NAME" --quiet

status_short_branch=$(git status --short --branch)
status_porcelain=$(git status --porcelain)
head_commit=$(git rev-parse HEAD)
origin_commit=$(git rev-parse "${REMOTE_NAME}/${BRANCH_NAME}")
remote_commit=$(git ls-remote "$REMOTE_NAME" "$REMOTE_REF" | cut -f1)

printf '$ git status --short --branch\n%s\n' "$status_short_branch"
printf '$ git status --porcelain\n%s\n' "$status_porcelain"
printf '$ git rev-parse HEAD\n%s\n' "$head_commit"
printf '$ git rev-parse %s/%s\n%s\n' "$REMOTE_NAME" "$BRANCH_NAME" "$origin_commit"
printf '$ git ls-remote %s %s\n%s\t%s\n' "$REMOTE_NAME" "$REMOTE_REF" "$remote_commit" "$REMOTE_REF"

if [[ "$status_short_branch" != "$EXPECTED_STATUS" ]]; then
    printf 'expected clean tracking status %q, got %q\n' "$EXPECTED_STATUS" "$status_short_branch" >&2
    exit 1
fi

if [[ -n "$status_porcelain" ]]; then
    printf 'working tree has uncommitted changes\n' >&2
    exit 1
fi

if [[ "$head_commit" != "$origin_commit" ]]; then
    printf 'HEAD %s differs from %s/%s %s\n' "$head_commit" "$REMOTE_NAME" "$BRANCH_NAME" "$origin_commit" >&2
    exit 1
fi

if [[ "$head_commit" != "$remote_commit" ]]; then
    printf 'HEAD %s differs from remote %s %s\n' "$head_commit" "$REMOTE_REF" "$remote_commit" >&2
    exit 1
fi
