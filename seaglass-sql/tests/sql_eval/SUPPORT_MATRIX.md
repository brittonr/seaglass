# SQL-eval engine parity support matrix

Source: `rasinmuhammed/ecommerce-analytics-sql-evaluation` (MIT), committed at
`examples/data/hf-sources/sql-eval/`.

Purpose: run the publisher's gold SQL through the real
`seaglass-sql` engine and compare each result to the sealed
`expected_answer`. This rail tests the product engine, not a mock.

Run:

```
CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo nextest run -p seaglass-sql \
  --test sql_eval_parity --build-jobs 1
```

## Result on 2026-09-03

- 43 of 43 questions PASS.
- 0 mismatched answers.
- 0 deferred surfaces.

## Capabilities added to close the corpus

### Hidden ORDER BY aggregates

`ORDER BY SUM("gmv")` with the aggregate absent from the SELECT projection now
sort the grouped output correctly. `execute_select` extracts unprojected
aggregate terms, computes them as hidden marker columns inside the group-by,
sorts by the markers, and drops them before the final projection shape is
returned. Positive and negative tests cover correct group ranking and
fail-closed behavior for aggregates over missing source columns.

### SELECT alias preservation on grouped references

A grouped SELECT item such as `expr AS period` now keeps its alias on the
restored output column, so `ORDER BY 1` and alias references resolve
correctly.

## Defects found and fixed by this rail

### Aggregate-only projections broadcast per row

`SELECT ROUND(SUM("gmv"), 2) FROM orders WHERE ...` returned one row per
matched input row, each carrying the correct aggregate value, instead of one
row. Root cause: `expr_contains_aggregate` did not recurse into function
arguments, so `ROUND(SUM(..), 2)` was classified as a plain projection and
lowered through the non-aggregate path. Fix: recursive aggregate detection in
`seaglass-sql/src/sql/plan/tail.rs` plus coverage for BETWEEN and IN lists.

### ROUND ignored precision and truncated

`ROUND(x, 2)` was implemented as `CAST(x AS Int64)`, which truncates and
dropped the precision argument. At half-way boundaries such as `424999.5`
it produced `424999` where SQL `ROUND` must produce `425000`. Fix: dedicated
AST-aware `ROUND` in `seaglass-sql/src/sql/xlate/call.rs` using
`RoundMode::HalfAwayFromZero` and a literal precision 0..=15; added the
Polars `round_series` feature to the workspace-level Polars dependency.

### Left-join key columns were not addressable on the right side

`... LEFT JOIN "customers" p ON c."customer_id" = p."customer_id"
WHERE p."customer_id" IS NULL ...` failed because the join coalesced the
right key away, so `p.customer_id` did not exist after the join. Fix:
`stable_join_args` now keeps both relations' columns
(`JoinCoalesce::KeepColumns`), which also restores correct anti-join NULL
semantics. The full `seaglass-sql` lib and integration suites pass with the
change.

### DATE_TRUNC and STRFTIME with GROUP BY and ORDER BY ordinals

`date_trunc(unit, ts)`, `strftime(ts, fmt)`, `GROUP BY n`, and `ORDER BY n`
were unimplemented. Fix: AST-aware translations in
`seaglass-sql/src/sql/xlate/call.rs` (calendar-unit `truncate`, `strftime`,
literal format guards) and ordinal resolution in the GROUP BY and ORDER BY
planning paths.

## Claim boundary

The 43 passing questions prove the engine executes the tested gold SQL
correctly on the committed fixture tables, including a LEFT JOIN separation
query, monthly time-bucketing order, and sorting by an aggregate absent
from the projection. They do not prove correctness on other schemas,
timestamps, or GROUP BY shapes not present in this corpus.
