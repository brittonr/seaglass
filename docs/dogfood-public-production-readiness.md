# Public production readiness boundary

Seaglass dogfood readiness answers whether a committed revision is suitable for **internal dogfood users**. It does **not** establish public production, SLA, or customer-release readiness.

Current status: **unsupported-fail-closed**.

This document is blocker evidence for the `public-production` readiness profile. It is intentionally **not** a passable production promotion gate. A future promotion would need a separate Cairn change, completed evidence, operator sign-off, and an explicit support policy.

Machine-readable checklist: [dogfood-public-production-readiness.json](dogfood-public-production-readiness.json).
Production receipt schema: [dogfood-public-production-receipt.schema.json](dogfood-public-production-receipt.schema.json).
Complete synthetic fixture: [fixtures/public-production/complete-receipts.json](fixtures/public-production/complete-receipts.json).
Release-facing connector scope: [release-connector-support-scope.md](release-connector-support-scope.md).
Public-production readiness plan: [public-production-readiness-plan.md](public-production-readiness-plan.md), [public-production-readiness-plan.ncl](public-production-readiness-plan.ncl).

## Required evidence families

Every family below is currently `not-ready` in this public checkout. Dogfood gates and optional expensive profiles cannot satisfy these by themselves. Artifact paths are unshipped, operator-supplied evidence conventions, not links to distributed files or claims that reviewed evidence exists. Collect fresh redacted evidence for the exact target revision before considering promotion.

| Evidence family | Current status | Owner | Environment | Artifact path root | Rollback context | Freshness policy | Required evidence before promotion |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sla support policy | not-ready | required-before-promotion:support-policy-owner | public-production | `evidence/public-production/sla-support-policy/support-policy.md`, `evidence/public-production/sla-support-policy/evidence.json` | Keep public-production unsupported-fail-closed until every public-production evidence family is ready for the target revision. | Support/SLA policy evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Published support/SLA policy, support hours, escalation ownership, customer release criteria, and customer-support handoff. |
| deployment topology | not-ready | required-before-promotion:deployment-topology-owner | public-production | `evidence/public-production/deployment-topology/topology.md`, `evidence/public-production/deployment-topology/evidence.json`, `evidence/public-production/deployment-topology/owner-intake.md`, `evidence/public-production/deployment-topology/owner-intake.ncl` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, and synthetic receipts do not substitute. | Deployment-topology evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Documented production deployment topology, domains, TLS/cert renewal, environment separation, and deployment ownership. |
| trust boundaries | not-ready | required-before-promotion:trust-boundaries-owner | public-production | `evidence/public-production/trust-boundaries/trust-boundaries.md`, `evidence/public-production/trust-boundaries/evidence.json`, `evidence/public-production/trust-boundaries/owner-intake.md`, `evidence/public-production/trust-boundaries/owner-intake.ncl` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging, and synthetic receipts do not substitute. | Trust-boundary evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Documented trust boundaries, data-flow boundaries, authority boundaries, identity/authorization responsibilities, and third-party service assumptions. |
| security privacy review | not-ready | required-before-promotion:security-privacy-owner | public-production | `evidence/public-production/security-privacy-review/security-privacy-review.md`, `evidence/public-production/security-privacy-review/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging, dependency scans, and synthetic receipts do not substitute. | Security/privacy review evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Threat model, secret handling, data retention/privacy review, dependency/advisory posture, and vulnerability response process. |
| observability | not-ready | required-before-promotion:observability-owner | public-production | `evidence/public-production/observability/observability.md`, `evidence/public-production/observability/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging monitoring notes, synthetic dashboards, and local logs do not substitute. | Observability evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Production logs/metrics/traces, alert thresholds, dashboard ownership, and customer-impact reporting. |
| incident ownership | not-ready | required-before-promotion:incident-ownership-owner | public-production | `evidence/public-production/incident-ownership/incident-ownership.md`, `evidence/public-production/incident-ownership/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging incident drills, synthetic response checklists, and local runbook notes do not substitute. | Incident ownership evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | On-call routing, incident playbooks, escalation ownership, severity definitions, and response drills. |
| backup restore disaster recovery | not-ready | required-before-promotion:backup-restore-dr-owner | public-production | `evidence/public-production/backup-restore-disaster-recovery/backup-restore-disaster-recovery.md`, `evidence/public-production/backup-restore-disaster-recovery/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging restore drills, synthetic backup fixtures, and local persistence tests do not substitute. | Backup/restore/DR evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Backup scope, restore drills, recovery-point/recovery-time objectives, and disaster recovery evidence. |
| rollback upgrade migrations | not-ready | required-before-promotion:rollback-upgrade-migrations-owner | public-production | `evidence/public-production/rollback-upgrade-migrations/rollback-upgrade-migrations.md`, `evidence/public-production/rollback-upgrade-migrations/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging upgrade rehearsals, synthetic migration fixtures, and local persistence tests do not substitute. | Rollback/upgrade/migration evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Rollback plans, upgrade/migration compatibility, migration rehearsal evidence, and failure-mode coverage. |
| capacity performance load | not-ready | required-before-promotion:capacity-performance-load-owner | public-production | `evidence/public-production/capacity-performance-load/capacity-performance-load.md`, `evidence/public-production/capacity-performance-load/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, optional-expensive, connector-production, staging load tests, synthetic performance fixtures, browser smoke timings, and local VM performance receipts do not substitute. | Capacity/performance/load evidence captured_at must be within the production promotion window and reviewed for the target revision; it is necessary but not sufficient for promotion. | Capacity model, load/performance targets, saturation behavior, and resource/cost limits. |
| release criteria | not-ready | required-before-promotion:release-criteria-owner | public-production | `evidence/public-production/release-criteria/release-criteria.md`, `evidence/public-production/release-criteria/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, default-local, optional-expensive, connector-production, and staging receipts do not substitute for explicit public-production go/no-go release criteria. | Receipt captured_at must be within the production promotion window and reviewed for the target revision before promotion. | Release checklist, go/no-go criteria, acceptance sign-off, and post-release monitoring window. |
| customer support handoff | not-ready | required-before-promotion:customer-support-handoff-owner | public-production | `evidence/public-production/customer-support-handoff/customer-support-handoff.md`, `evidence/public-production/customer-support-handoff/evidence.json` | Keep public-production unsupported-fail-closed unless every public-production evidence family is complete for the target revision; dogfood, support-bundle, connector-production, synthetic, local/container, and assembler-only artifacts do not substitute for customer-support handoff. | Receipt captured_at must be within the production promotion window and reviewed for the target revision before promotion. | Customer-facing known issues, support routing, escalation contacts, and handoff materials. |

Production evidence receipts must include `family_id`, `status`, `revision`, `environment`, `owner`, `artifact_paths`, `rollback_context`, and `captured_at` before any future promotion can pass. `docs/dogfood-public-production-readiness.json` is the machine-readable source for these required artifact fields, owner/environment expectations, artifact path roots, rollback-context requirements, and freshness policy.

## Support/SLA policy evidence

Operators must supply reviewed support/SLA policy evidence at the conventionally named paths above. It must cover support hours, escalation ownership, customer-release criteria, customer-support handoff, owner, target revision, public-production environment, rollback context, artifact paths, and captured-at freshness metadata. No support/SLA policy evidence is distributed here.

This family is **necessary but not sufficient**. `public-production` remains `unsupported-fail-closed` until every other evidence family in the table is ready for the same target revision and a future production-promotion OpenSpec explicitly changes the support claim.

## Deployment topology evidence

Deployment-topology evidence must record target revision, public-production environment, owner, artifact paths, rollback context, review status, reviewed artifact hashes, target-revision freshness, component anchors for topology/domains/TLS/environment/deployment/rollback sections, and captured-at freshness metadata. The paths above describe operator-supplied inputs, not existing drafts.

This family is **not-ready** without reviewed production domains, TLS ownership, deployment ownership, review sign-off, reviewed artifact hashes, target-revision freshness, and rollback authorities. Contract fixtures exercise complete synthetic deployment-topology inputs and reject missing fields, placeholder-bound review status, stale evidence, wrong environment scope, and dogfood substitution. Fixture coverage is necessary but not sufficient for promotion.

## Trust boundaries evidence

Trust-boundaries evidence must record target revision, environment, owner, artifact paths, owner intake, topology reference policy, rollback context, component anchors for data-flow and authority boundaries, identity/authorization responsibilities, third-party assumptions, redaction boundary, and freshness metadata. Operators must supply these artifacts; no reviewed production trust-boundary evidence is distributed.

This family is **not-ready** without reviewed production trust owners, identity/authorization authorities, and third-party dependency assumptions. Synthetic contract coverage and rejection of missing fields, stale inputs, wrong environments, or dogfood substitution do not make public production passable.

## Security/privacy review evidence

Security/privacy evidence must record target revision, environment, owner, artifact paths, rollback context, threat-model scope, secret handling, data retention/privacy review, dependency/advisory posture, vulnerability-response ownership, redaction boundary, and freshness metadata. These are operator-supplied requirements, not claims that a review artifact exists.

This family is **not-ready** without reviewed security/privacy ownership, redacted review artifacts, vulnerability-response ownership, and dependency/advisory sign-off. Pinned-dependency access and the advisory backlog remain unresolved. Synthetic fixtures and negative checks cannot substitute for a production review.

## Observability evidence

Observability evidence must record target revision, environment, owner, artifact paths, rollback context, log/metric/trace coverage, alert thresholds, dashboard ownership, customer-impact reporting, redaction boundaries, and freshness metadata. Operators must supply reviewed artifacts; no production telemetry or dashboard evidence is distributed.

This family is **not-ready** without reviewed observability ownership, dashboard definitions, alert thresholds, redacted telemetry artifacts, and customer-impact reporting sign-off. Synthetic contract checks, wrong-environment rejection, and local-log substitution checks do not establish production observability.

## Incident ownership evidence

Incident evidence must record target revision, environment, owner, artifact paths, rollback context, on-call routing, playbooks, escalation ownership, severity definitions, response drills, redaction boundaries, and freshness metadata. No operational incident or contact material is distributed.

This family is **not-ready** without reviewed incident ownership, routing, playbooks, escalation, severity definitions, response-drill evidence, and redacted incident-management references. Synthetic contract fixtures and rejection of stale, wrong-environment, or private-contact inputs do not satisfy this family.


## Backup/restore/DR evidence

Backup/restore/DR evidence must record target revision, environment, owner, artifact paths, rollback context, backup scope, restore drills, recovery-point and recovery-time objectives, disaster-recovery ownership, redaction boundaries, and freshness metadata. Operators must supply reviewed continuity artifacts.

This family is **not-ready** without reviewed continuity ownership, backup scope, restore-drill evidence, RPO/RTO targets, and redacted recovery references. Contract fixtures must reject missing fields, stale or wrong-environment inputs, sensitive material, and dogfood substitution; they cannot prove a production restore.

## Capacity/performance/load evidence

Capacity/performance/load evidence must record target revision, environment, owner, artifact paths, rollback context, capacity model, load/performance targets, saturation behavior, resource/cost limits, failure criteria, redaction boundaries, and freshness metadata. No production load evidence is distributed.

This family is **not-ready** without reviewed capacity ownership, workload models, performance targets, saturation evidence, resource/cost limits, and pass/fail criteria. Synthetic contract checks, local measurements, and wrong-environment rejection do not establish production capacity.

## Connector support non-substitution rule

Bounded S3, HTTP/webhook, and Postgres connector support is now release-documented in [release-connector-support-scope.md](release-connector-support-scope.md). Those connector support labels are scoped to their checker-accepted connector evidence and support-label transitions. They do **not** satisfy public-production evidence families, do not create a public-production/SLA/customer-release claim, and do not replace deployment, trust-boundary, security/privacy, observability, incident, backup/restore, rollback, capacity/load, release-criteria, or customer-support handoff evidence.

## Non-promotion rule

- `scripts/dogfood-release-readiness.sh` passing means internal dogfood readiness only.
- `vm-app-matrix`, `browser-matrix`, `optional-expensive`, bounded `p2p-networking`, and synthetic-data gates passing means optional/internal dogfood evidence only.
- `public-production` must remain `unsupported-fail-closed`, `required_by_default=false`, and `gate=null` until a future production OpenSpec supplies completed evidence for every family above.
- `scripts/check-dogfood-public-production-boundary.sh` validates this boundary and must fail if the profile or checklist starts implying production support.
