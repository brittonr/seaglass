# Review evidence omission prevention

## Scope

The public source checkout does not distribute private lifecycle packages, review-metrics histories, or final evidence bundles. Lifecycle policy checks apply only to operator-supplied packages; they are not product setup requirements or public CI authority. Passing them cannot promote public-production, SLA, customer release, connector production, or browser/device support.

## Reviewable evidence contracts

For separately supplied lifecycle work, keep these obligations explicit:

- Tasks preserve requirement references, concrete source/test trace links, and reviewable verification obligations.
- Verification names the command, scenario, or artifact that actually exercises the requirement; vague validation language is insufficient.
- Completed tasks cite current evidence for the exact target revision, rather than copied reports or unchecked success claims.
- Designs specify coverage for each relevant behavior and fail-closed boundary before implementation.
- Final handoff records the revision, validation scope, remaining blockers, and evidence location. Artifact locations are operator-owned inputs, not files distributed by this checkout.

Keep package validation separate from product runtime proof. A metadata or lifecycle pass does not establish that a browser, connector, deployment, or recovery scenario ran.

## Optional lifecycle rail

`scripts/check-cairn-omission-prevention.sh` is the retained repo-local lifecycle checker. Its native `.cairn/changes/` layout and evidence-location requirements describe separately supplied operator workspaces, not a historical collaboration process shipped here. Missing lifecycle inputs must not be represented as completed verification. Use the pinned Cairn compatibility route described in [Cairn policy CLI compatibility](cairn-policy-cli-compatibility.md) when those inputs exist.

## Redaction

Do not copy raw review payloads, private artifacts, secrets, credentials, tokens, endpoints, customer rows, or unrelated review text into public handoffs. Preserve only the requirement, source trace, bounded result, and relevant diagnostic needed to reproduce an observed failure.
