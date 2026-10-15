#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
compatibility="$repo_root/seaglass-viewmodel/src/document_state_access.rs"
adapter="$repo_root/seaglass-document-state-adapter/src/adapter/mod.rs"
contract="$repo_root/seaglass-command-model/src/model/gateway.rs"

if rg -n 'seaglass_document::|ProjectDocument|tracing::|automerge' "$compatibility"; then
  echo "viewmodel compatibility path owns document adapter behavior" >&2
  exit 1
fi

rg -q 'pub use seaglass_document_state_adapter' "$compatibility"
rg -q 'pub struct DocumentStateAccess' "$adapter"
rg -q 'pub enum DocumentStateAccessError' "$adapter"
rg -q 'fn checkpoint.*Result' "$contract"
rg -q 'fn undo.*Result' "$contract"
rg -q 'fn redo.*Result' "$contract"

echo "viewmodel document adapter boundary: PASS"
