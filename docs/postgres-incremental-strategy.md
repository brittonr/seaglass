# Postgres incremental-read strategy decision

Decision: the first bounded incremental-read slice is **bounded cursor pagination**, not CDC/logical replication.

## Goals

- Preserve current experimental seam-level `full_snapshot`, `cursor_window`, and `bookmark_resume` evidence.
- Verify the narrow cursor-pagination slice with deterministic provider and pipeline tests.
- Keep Postgres production support bounded to the accepted target and separate cursor evidence from CDC/logical-replication or broad resumability claims.

## Non-goals

- No CDC/logical replication implementation.
- No LISTEN/NOTIFY, trigger capture, broad catalog scans, DDL/DCL/admin behavior, or arbitrary SQL.
- No production/SLA support outside the support-label transition, no broad production resumability, and no default live database execution.

## Options compared

| Option | Authority | Verification | Risk | Decision |
| --- | --- | --- | --- | --- |
| Bounded cursor pagination | Host-approved table/query hash, cursor column/order, page size, max pages, policy version, and bookmark hash | Provider + pipeline fixtures; default-off live evidence only | Stale cursors and ordering bugs | **Implemented as experimental first slice** |
| Bookmark resume only | Represented at seam level through host-approved bookmark hashes | Existing seam tests plus bounded cursor-policy validation | Too narrow by itself for product parity | Keep as bounded resume shape, not production resumability |
| CDC/logical replication | Replication slots, publication, WAL privileges | Requires real database topology | High operational/support burden | Defer |
| Trigger capture | DDL and write-path authority | Requires schema mutation evidence | Too invasive | Defer |
| LISTEN/NOTIFY | Session/liveness semantics | Needs long-lived network tests | Not a read-pagination primitive | Not CDC/logical replication; defer |
| Broad catalog scans | Broad DB authority | Hard to constrain | Authority expansion | Reject for now |

## Implemented experimental slice

OpenSpec name: `add-postgres-bounded-cursor-pagination` (`postgres-bounded-cursor-pagination`).

Acceptance gates retained for this slice:

1. host-approved endpoint/database/schema/table or query hash;
2. approved cursor column/order and maximum page size/page count;
3. opaque bookmark/cursor hash only, never raw row values;
4. deterministic provider and pipeline tests;
5. default-off live evidence only;
6. secret scans for raw credentials, DSNs, SQL, table values, and cursor values;
7. readiness/catalog wording that says `production_supported=true only through the support-label transition`; promotion eligibility can come only from the Postgres production-promotion checker.

## Remaining unsupported boundary

Bounded cursor pagination is production-supported only inside the accepted Postgres target, cursor policy, and support-label transition. It provides bounded production/SLA support for that slice only; it does not make CDC/logical replication, broad production pagination, broad resumability, broad catalog scans, or arbitrary SQL available.
