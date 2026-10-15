# Graph refactor session records

Seaglass graph refactors that can affect downstream references should produce a structured session record. The record is durable evidence of what the refactor attempted, what it migrated, and what still needs operator/UI attention.

The record type lives in `seaglass-types::pipeline::refactor_session` and is intentionally pure data. Shells own IDs, timestamps, file I/O, and UI state; the session record only describes graph semantics.

## Supported refactor kinds

The first contract covers these behavior-affecting edits:

- `rename_column` — renames a produced column and migrates compatible transformation, validation, join, and SQL references.
- `replace_transformation` — replaces one transformation implementation while recording affected config/output/validation references.
- `split_node` — splits one node into replacement nodes and records redirected downstream references.
- `validation_rule_migration` — moves or rewrites a validation rule and records references to the migrated rule.

## Required record fields

A `RefactorSessionRecord` includes:

- `session_id` — stable caller-owned ID; never minted by the pure record module.
- `schema_version` — currently `1`.
- `kind` — one of the supported refactor kinds.
- `scope` — affected node IDs plus reference families inspected for migration.
- `operations` — structured graph edits applied during the session.
- `migrated_references` — references rewritten by metadata-aware migration.
- `unresolved_references` — references that could not be safely migrated automatically.
- `compatibility_notes` — UI/operator notes, including whether unaffected subgraphs may still run.

## Unresolved references

Unresolved references are explicit, structured records rather than silent partial mutation. Reasons include:

- `ambiguous_reference`
- `unsupported_reference_syntax`
- `missing_target`
- `behavior_change_risk`

Validation and UI surfaces can derive display-ready diagnostics from the record with `RefactorSessionRecord::diagnostics()`. Unresolved references produce `refactor.unresolved_reference` diagnostics with:

- `severity = error`
- the owning `node_id`
- the durable `reference_path`
- a stable snake_case reason code such as `ambiguous_reference` or `unsupported_reference_syntax`
- operator guidance copied from the unresolved reference
- `execution_disposition = blocked_by_unresolved_reference`

This gives runners and UI panels a stable pre-execution guard: the node that owns the unresolved reference is blocked before it runs, but the project is not treated as wholly corrupted.

## Runnable unaffected subgraphs

`RefactorSessionRecord::node_execution_disposition(node_id)` classifies each node as:

- `blocked_by_unresolved_reference` — the node owns an unresolved reference and should not execute until fixed.
- `runnable_with_refactor_diagnostics` — the node was in the refactor scope but has no unresolved reference blocking it.
- `runnable_unaffected` — the node is outside the affected refactor scope.

`RefactorSessionRecord::runnable_unaffected_node_ids(candidate_node_ids)` returns a sorted list of candidate nodes that are neither affected nor blocked. Execution shells still own graph-topology semantics, but they can use this pure classification to keep unrelated subgraphs inspectable and runnable while showing the unresolved diagnostics.

## Deterministic output

`RefactorSessionRecord::affected_node_ids()` returns sorted node IDs so receipts, tests, and UI lists do not depend on hash-map or traversal order. Diagnostic and runnable-node helpers also sort their output for stable UI snapshots and regression fixtures.

`RefactorSessionRecord::validate()` rejects underspecified records such as missing session IDs, empty scope, empty reference paths, no-op renames/replacements, and split-node sessions without replacement nodes.
