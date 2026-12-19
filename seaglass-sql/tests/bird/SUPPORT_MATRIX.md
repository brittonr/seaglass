# BIRD-SQL dev california_schools dialect support matrix

Status of the curated BIRD-SQL dev gold queries for `california_schools`
against the Seaglass SQL engine (Polars-backed translator) on the pinned
fixture set. The parity rail (`seaglass-sql/tests/bird_parity.rs`) executes
every supported query and compares results to rows sealed from SQLite itself
at fetch time, as sorted multisets under the comparison rules below.

Pinned source: BIRD-SQL dev snapshot `dev_20240627`
(https://bird-bench.oss-cn-beijing.aliyuncs.com/dev.zip, cc-by-sa-4.0; see
`docs/fixtures/bird-sql-dev/manifest.json`).

## Mechanical adaptations (applied to every query)

- Backtick-quoted identifiers (`` `District Name` ``) become double-quoted
  identifiers (`"District Name"`).
- `CAST(x AS REAL)` becomes `CAST(x AS DOUBLE)`.

## Supported (rail-enforced)

| Query | Shape notes |
| --- | --- |
| q1 | expression projection with ORDER BY over the unprojected expression; LIMIT 3 |
| q2 | two-table INNER JOIN, qualified WHERE terms, 5-row result |
| q3 | two-table JOIN with ORDER BY over an unprojected joined column; LIMIT 1 |
| q4 | two-table JOIN returning 751 rows, matched exactly |
| q5 | COUNT(DISTINCT ...) over a JOIN |
| q9 | COUNT over a JOIN with qualified WHERE terms |
| q14 | JOIN with ORDER BY over an unprojected joined column; LIMIT 5 |
| q15 | JOIN with ORDER BY over an unprojected joined column; LIMIT 1 |
| q16 | COUNT over a JOIN with compound WHERE |
| q22 | single table with ORDER BY over an unprojected column; LIMIT 1 |
| q29 | JOIN with ORDER BY over an unprojected joined column; LIMIT 1 |
| q38 | BETWEEN filter over a JOIN |
| q40 | IS NOT NULL filter over a JOIN |

## Deferred (recorded, printed by the rail)

| Query | Reason |
| --- | --- |
| q30 | ambiguous gold answer: `ORDER BY SUM(...) LIMIT 5` cuts through a three-way tie (Emigrant Gap, Hyampom, and Woody all sum to 5), so SQLite and Seaglass may each return a different valid fifth city. The planner runs the query (hidden aggregate sort keys); sealing it needs a tie-aware comparison, not planner work. |

Deferred queries are visible in every rail run
(`bird qN: DEFERRED (...)`). Promoting a deferred query requires planner
support plus a sealed answer and a passing comparison; a query whose LIMIT
splits a tie also needs a comparison that accepts any valid tie member.

## Comparison rules

Rows are compared as sorted multisets: each side's rows are canonicalized to
cell strings and sorted before positional comparison, because a gold ORDER BY
may leave tied rows in engine-specific order. Cell equality reuses the shared
numeric tolerance from the TPC-H comparison helpers: numeric cells compare
equal within half a step of the expected token's decimal precision (floored
at `1e-6`, plus relative `1e-9` of the expected magnitude); other cells
compare by trimmed text.
