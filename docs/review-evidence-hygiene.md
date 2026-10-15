# Review evidence hygiene

This document defines the local review contract for scoped Seaglass Cairn and verification work.

## Path classification

Every reviewed modified path should be classified before a clean-scope or commit claim:

- `in-scope`: owned by the active change.
- `related repo note`: repo-local guidance or napkin/agent note that directly explains this work.
- `unrelated-preserved`: user-owned or tool-owned state that should not be reverted by this change.
- `blocker`: dirty state that prevents a clean-scope claim.

An `unrelated-preserved` path requires an oracle checkpoint that records the question, inspected evidence, owner, decision, and next action. This avoids coupling a narrow change to unrelated staged work such as `autoresearch.jsonl`.

## Self-contained review evidence

Every final validation claim should be auditable from repo-local evidence. A `review-index.md` or checkpoint should include:

- command banner for each cited command;
- bounded output excerpt or path to the full saved log;
- `exit_code=0` for passing commands;
- task excerpt for task-status claims;
- blocker excerpt when work intentionally remains open.

Transcript-only validation claims are not sufficient review evidence.

## Saved rail evidence and reruns

Use `saved rail evidence` for output written to the repository. Do not call saved evidence `latest` when a manual rerun or the done-review hook may run again after the evidence is saved. Later independent run IDs are acceptable when the saved evidence is explicit and the later rail also passes.

## Repo-level completion rail

The Seaglass pipeline examples command is a required repo-level completion rail. It proves the repository completion rail passed; it does not close unrelated task-specific requirements unless that task directly names the same rail.

Task-specific behavior still needs task-specific evidence. A review index that includes the completion rail should state when implementation tasks remain open or blocked.

When a review index includes a checked-task excerpt, it should also include a `## Task proof map` section. Each checked requirement marker should map to non-rail evidence such as a unit-test log, checker log, verification summary, blocker record, or production-evidence record. The task proof map should explicitly state that the completion rail is repo-level only. A global completion rail must not be the sole proof for an unrelated task requirement.

## Connector hardening boundary

Connector hardening, support bundles, default-off smoke receipts, synthetic fixtures, and assembler outputs are non-promoting by default. Production support requires connector-specific promotion evidence accepted by the matching checker and a later support-label change.
