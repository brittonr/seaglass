# TPC-H scale-1 dialect support matrix

Status of the 22 official TPC-H queries against the Seaglass SQL engine
(Polars-backed translator) on the pinned scale-1 fixture set. The correctness
rail (`seaglass-sql/tests/tpch_correctness.rs`) executes every `supported`
query and compares results to the official answer files under the comparison
rules below.

Pinned source: `kunishou/tpch_tables_scale_1` revision
`9c4692152388c198138a865af044a1b3e86e07db` (see
`docs/fixtures/tpch-scale1/manifest.json`).

## Supported (rail-enforced)

| Query | Adaptation notes |
| --- | --- |
| q1 | `:1` = 90 days; native `DATE 'x'` literal syntax |
| q3 | `:1` = `1995-03-15`, segment `BUILDING`; native date literal; `limit 10` per answer file |
| q6 | date `1994-01-01`, discount `0.06`, quantity `< 24` |
| q10 | window `1993-10-01`..`1994-01-01`; `limit 20` per answer file |
| q12 | window `1994-01-01`..`1995-01-01` (upstream uses a one-year interval); shipmodes `MAIL`, `SHIP` |
| q14 | window `1995-09-01`..`1995-10-01` |

## Cross-engine differential support (DuckDB)

The `duckdb_differential` rail (`seaglass-sql/tests/duckdb_differential.rs`) executes
this same supported set through the Seaglass Polars-backed engine AND through
DuckDB as two independent backends, compares the admitted observations
pairwise through `differential-execution-core`, and classifies both against
this same official-answer fixture.

| Query | Engine | DuckDB | Cross-engine verdict |
| --- | --- | --- | --- |
| q1 | supported | supported | Agreement + ExactMatch both sides |
| q3 | supported | supported (DATE literal, group/order, limit) | Agreement + ExactMatch both sides |
| q6 | supported | supported | Agreement + ExactMatch both sides |
| q10 | supported | supported | Agreement + ExactMatch both sides |
| q12 | supported | supported | Agreement + ExactMatch both sides |
| q14 | supported | supported | Agreement + ExactMatch both sides |

Procedure: the two engine cell surfaces use the same `answer-grid-snap-v1`
normalizer; matching representations snap to shared canonical bytes, and
non-matching cells stay raw so a divergence remains visible at the byte
surface. `admit_independent_backends` rejects single- or duplicate-backend
runs before any comparison.

## Deferred (recorded, printed by the rail)

| Query | Reason |
| --- | --- |
| q2 | correlated subquery in select and order by |
| q4 | EXISTS predicate |
| q5 | outer-join-free six-table plan unverified against answers |
| q7 | scalar substr projection with two-sided expression join |
| q8 | nested case aggregation over national share ratio |
| q9 | expression-heavy nation/product profit aggregation |
| q11 | HAVING compared against a subquery result |
| q13 | left outer join with pattern-match counting |
| q15 | CTE feeding a max-enriched aggregate |
| q16 | NOT IN subquery with multi-key grouping |
| q17 | aggregate subquery inside WHERE |
| q18 | IN subquery with GROUP BY/HAVING threshold |
| q19 | multi-branch OR discount ladder |
| q20 | nested IN subquery over supplier availability |
| q21 | EXISTS and NOT EXISTS over lineitem groups |
| q22 | substring derivation with NOT IN and global average |

Deferred queries are visible in every rail run (`tpch qN: DEFERRED (...)`).
Promoting a deferred query requires an adapted SQL entry plus a passing
comparison against its official answer.

## Comparison rules

- Result column order is asserted **positionally** against the official answer
  header before any value comparison; a mismatch prints both sequences and
  fails the query.
- After the positional assertion, result cells are matched to answer columns
  by name for diagnostic clarity during row comparison.
- Numeric cells compare with a tolerance of `max(0.000001, 0.51 * 10^-k)`
  plus `1e-9` relative, where `k` is the decimal places in the expected
  token. This honors the fixed-decimal rounding in the official answers
  while keeping full-precision tokens tight.
- Datetime cells compare as dates (` 00:00:00` suffixes are stripped).
- Text cells compare whitespace-trimmed: the fixed-width answer format
  cannot preserve leading spaces in values such as `c_comment`.
- Row order must match the answer file exactly; supported queries carry
  explicit `order by` clauses matching the official ordering.

## Fixture integrity

The fetch harness (`seaglass-script-tools/src/bin/fetch-tpch-scale1.rs`)
verifies every cached artifact against the checked-in BLAKE3 manifest before
the rail reads it. Upstream Parquet tables are zstd-compressed, which the
patched Polars stack cannot decode (zstd C libraries break wasm32
cross-compiles), so the harness derives snappy-compressed copies via the
pinned `uv`-managed `polars==1.32.0` converter and pins both digests.
