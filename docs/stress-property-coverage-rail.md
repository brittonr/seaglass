# Stress and Property Coverage Rail

Ignored property/stress tests are not part of the default fast rail. They are run through the named `property-stress` nextest profile so time budget and reproducibility policy are explicit.

## Command

Use a caller-owned seed and case count. Save all failure artifacts under the evidence directory.

```sh
env \
  CARGO_TARGET_DIR=target \
  RUSTC_WRAPPER= \
  PROPTEST_CASES=256 \
  PROPTEST_RNG_SEED=<hex-seed> \
  SEAGLASS_PROPERTY_FAILURE_EVIDENCE_DIR=evidence/property-stress/<yyyy-mm-dd>-<slug> \
  cargo nextest run --workspace -P property-stress --run-ignored only
```

## Evidence checkpoint schema

Each run that promotes, blocks, or investigates a stress/property result records:

- `command`: exact command line, including `--run-ignored only` and `-P property-stress`.
- `revision`: `jj log -r @ --no-graph` output or equivalent immutable revision identifier.
- `seed`: exact `PROPTEST_RNG_SEED` value.
- `case_count`: exact `PROPTEST_CASES` value.
- `time_budget`: nextest `property-stress` `slow-timeout` value.
- `minimized_failing_input`: minimized failing input from proptest output or `proptest-regressions`, if available; otherwise record `not available` with reason.
- `result`: pass/fail/blocked.
- `owner`: person or agent responsible for the next action.
- `next_action`: rerun, promote regression, fix implementation, or archive as evidence.

## Checker

Validate the rail metadata before claiming coverage:

```sh
scripts/check-stress-property-coverage-rail.sh
```

The checker fails if the profile, ignored-test markers, seed/case command policy, or required evidence fields drift.

## SQL planner metamorphic receipt shape

The `prop_metamorphic` proptest exercises the randomized rewrite surface. The
always-on smoke test `metamorphic_fixed_surface_passes_and_receipt_validates`
writes the deterministic receipt at `SEAGLASS_METAMORPHIC_RECEIPT` when
`SEAGLASS_METAMORPHIC_REQUIRE=1`. The receipt contains no timestamps, so two
runs under the same seed produce byte-identical files:

- `schema`: always `seaglass.metamorphic-receipt.v1`.
- `seed`: exact `PROPTEST_RNG_SEED` value.
- `case_count`: exact `PROPTEST_CASES` value.
- `generated_query_count`: number of plans executed.
- `applied_rewrite_count`: total catalog applications across plans.
- `families`: per-family applied counts from the closed rewrite catalog.
- `eet_rules`: per-rule counts of the `expression-equivalence` family, by
  rule number of Table 2 in Jiang and Su, "Detecting Logic Bugs in Database
  Engines via Equivalent Expression Transformation" (OSDI 2024).
- `skipped`: per-family counts of rewrites the translator refused as
  unsupported (or EET could not type); a skip never counts as applied.

The rail fails closed when the receipt is missing under REQUIRE mode,
malformed JSON, missing one of the required fields, or carries a foreign
schema string. A mutated or skipped catalog entry fails the reconciliation
check (`applied == attempted`, every family exercised), as does an EET rule
that never fired on the fixed surface; the fixed surface must not skip.

The `expression-equivalence` family rewrites the typed expressions of each
single-table plan (projected columns and the parsed WHERE predicate) with
EET rules 1-6, keeps the FROM relation and ORDER BY terms unchanged
(rule 7), and compares result multisets. Random `p`, `p'`, and same-typed
`e'` come from the plan's proptest-generated `eet_seed`; random expressions
are at most 3 deep and each rewritten query transforms at most 6 nodes
(`EetBounds`). A seeded mutation renders `IS NULL` as `IS NOT NULL` inside
CASE WHEN conditions, as a mistranslating engine would, and the unit tests
require the family to detect it.

The `--run-ignored only` filter excludes the always-on smoke test, so the
standard profile command does not write a receipt. A run that must write the
receipt calls the smoke test by name:

```sh
env \
  CARGO_TARGET_DIR=target \
  RUSTC_WRAPPER= \
  PROPTEST_CASES=256 \
  PROPTEST_RNG_SEED=<hex-seed> \
  SEAGLASS_METAMORPHIC_REQUIRE=1 \
  SEAGLASS_METAMORPHIC_RECEIPT=target/metamorphic-receipt.json \
  cargo nextest run -p seaglass-sql --test prop_metamorphic \
    -E 'test(metamorphic_fixed_surface_passes_and_receipt_validates)'
```

## SQL self-oracle receipt shape

The `prop_sql_self_oracle` proptest exercises the randomized oracle surface.
The always-on smoke test `fixed_surface_passes_and_receipt_validates` writes
the deterministic receipt at `SEAGLASS_SELF_ORACLE_RECEIPT` when
`SEAGLASS_SELF_ORACLE_REQUIRE=1`:

- `schema`: `seaglass.sql-self-oracle-receipt.v1`.
- `seed` and `case_count`: exact proptest envelope values.
- `generated_query_count`: fixed/generated plans executed.
- `tlp_partition_count`: truthy, falsey, and NULL partitions executed.
- `norec_variant_count`: tautology, false-disjunct, and wrapper variants
  (NoREC runs on WHERE plans only).
- `bounds`: row, table, and predicate-depth caps.
- `tlp_feature_counts`: passed TLP cases per feature: `where`, `min`,
  `max`, `sum`, `count`, `avg`, `distinct`, `group-by`, and `having`.
- `skipped_feature_counts`: per-feature counts of cases the translator
  refused as unsupported; a skip never counts as passed.
- `divergences`: empty on PASS, otherwise named diagnostics.

Besides WHERE, TLP partitions the clauses of Rigger and Su (OOPSLA 2020):
MIN/MAX take the extremum of the partition results, SUM/COUNT add them (an
empty partition's NULL SUM adds nothing), AVG divides the partitioned SUM by
the partitioned COUNT, DISTINCT takes the set union, GROUP BY recombines per
group key, and HAVING partitions the subject predicate inside HAVING. Each
recombination has a seeded mutation (dropped NULL or false class, average of
averages, multiset union) the unit tests require it to detect. The property
test generates the `facts` fixture itself (up to 8 rows with NULLs in every
nullable column); the fixed surface must pass every feature at least once.

Missing fields, malformed JSON, unsupported generated constructs, and bound
violations fail closed with the missing field or violated dimension named.

The `--run-ignored only` filter excludes the always-on smoke test, so the
standard profile command does not write a receipt. A run that must write the
receipt calls the smoke test by name:

```sh
env \
  CARGO_TARGET_DIR=target \
  RUSTC_WRAPPER= \
  PROPTEST_CASES=256 \
  PROPTEST_RNG_SEED=<hex-seed> \
  SEAGLASS_SELF_ORACLE_REQUIRE=1 \
  SEAGLASS_SELF_ORACLE_RECEIPT=target/self-oracle-receipt.json \
  cargo nextest run -p seaglass-sql --test prop_sql_self_oracle \
    -E 'test(fixed_surface_passes_and_receipt_validates)'
```

## SQL oracle mutation-validity campaign

Run the bounded cargo-mutants campaign through the wired driver, not a bare
`cargo mutants` command:

```sh
scripts/run-mutation-oracle-rail.sh
```

The typed source policy is `docs/mutation-oracle-policy.ncl`; Rust consumes the
checked-in JSON export at `docs/generated/mutation-oracle-policy.json`. The
policy pins cargo-mutants 27.1.0, three semantic scope classes, 22 selected
mutants, serial execution, a 90-second per-mutant timeout, and a 3600-second
total budget.

The receipt at `target/mutation-oracle/receipt.json` records scope, budgets,
selected count, killed/surviving/crash/unviable counts, every mutant outcome,
and complete survivor triage. Test-process signals and timeouts are `crash`,
not survivors. Every survivor must match `docs/mutation-oracle-triage.json` as
`behavior-preserving` (justification required) or `coverage-gap` (owner and
follow-up required). Untriaged survivors and malformed receipts fail closed.
