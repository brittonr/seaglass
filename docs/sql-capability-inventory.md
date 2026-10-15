# SQL Capability Inventory

This inventory maps user-facing SQL capability claims to the current shared `WasmEngine` / Polars-backed expression translator. It is intentionally backend-neutral: Seaglass no longer has separate native DataFusion and WASM SQL engines.

## Audited surfaces

- `seaglass-sql/README.md`
- `docs/SEAGLASS_EXPRESSION_LANGUAGE.md`
- `docs/transformations.md`
- `seaglass-sql/src/engine/function_registry.rs`
- `seaglass-sql/src/engine/polars_translator.rs`
- web SQL autocomplete/query-editor surfaces under `seaglass-web/src/components/*sql*` and `seaglass-web/src/services/sql_service.rs`

## Current engine boundary

The current executable expression engine is `seaglass_sql::engine::WasmEngine`, created by `seaglass_sql::engine::create_engine()` for native and WASM callers. Time-dependent SQL requires an explicit shell-owned timestamp via `translate_at(...)`, `execute_at(...)`, `create_engine_at(...)`, or `WasmEngine::new_at(...)`.

This SQL timestamp rule is one instance of the shared [deterministic execution boundary](deterministic-execution-boundary.md): replay/audit callers pass semantic time explicitly, while `create_engine()` remains a shell convenience path. Computed-column transformation replay uses `ComputedColumnTransformation::execute_at(...)` / `validate_params_at(...)` through the pipeline `execute_transformation_expr_at(...)` seam so time-dependent SQL such as `CURRENT_DATE` follows the executor timestamp.

## Supported expression families

The translator currently supports:

- comparisons: `=`, `==`, `!=`, `<>`, `<`, `<=`, `>`, `>=`
- logical operators: `AND`, `OR`, `NOT`
- arithmetic operators: `+`, `-`, `*`, `/`, `%`
- null predicates: `IS NULL`, `IS NOT NULL`
- range/list predicates: `BETWEEN`, `IN`, `NOT IN`
- pattern predicates: SQL `LIKE` and regex `MATCHES`
- string concatenation: `||`
- searched/simple `CASE` expressions
- casts to supported scalar Polars types
- selected aggregate expressions in expression translation: `COUNT`, `SUM`, `AVG`, `MIN`, `MAX`, `STDDEV`, `STDDEV_POP`, `VARIANCE`, `VAR_POP`, `MEDIAN`
- selected string functions: `UPPER`, `LOWER`, `LENGTH`, `LEN`, `CHAR_LENGTH`, `TRIM`, `LTRIM`, `RTRIM`, `REPLACE`, `SUBSTRING`, `SUBSTR`, `CONCAT`
- selected math functions: `ABS`, `ROUND`, `FLOOR`, `CEIL`, `SQRT`, `POWER`, `POW`
- selected date/time functions with explicit time context where needed: `NOW`, `CURRENT_DATE`, `CURRENT_TIMESTAMP`, `YEAR`, `MONTH`, `DAY`, `HOUR`, `MINUTE`, `SECOND`
- conditional null fallback: `COALESCE`

## Registry-only or planned functions

`function_registry::all_functions()` feeds autocomplete/documentation metadata and is broader than the currently executable translator. These entries MUST NOT be documented as guaranteed executable unless tests are added and pass through the shared engine:

- registry-only/null helper spellings: `is_null`, `is_not_null`
- registry-only/planned string helpers: `split`
- registry-only/planned parser-special math helper aliases: `ceiling`; unsupported logarithms: `log` and aliases such as `ln`, `log10`, `log2`
- registry-only aggregates/statistics beyond the translator subset: `mode`, `percentile`, `quartile`, `count_distinct`, `count_null`, `null_rate`, `corr`, `covar`
- registry-only date helpers: `today`, `date_diff`, `date_add`; translator-only `CURRENT_DATE` is the supported current-date spelling
- registry-only type helpers: `to_int`, `to_float`, `to_string`, `to_date`, `to_datetime`, `to_boolean`, `try_cast`, `is_date`, `is_datetime`, `is_boolean`
- registry-only conditional helpers: `if`, `nullif`, `nvl`, `ifnull`
- registry-only validation helpers: `is_email`, `is_phone`, `is_url`, `is_uuid`, `is_numeric`, `is_alpha`, `is_alphanumeric`
- registry-only pattern helpers: `regex_extract`, `regex_match`, `regex_replace`, `regex_split`, `fuzzy_match`, `similarity_score`, `soundex`, `levenshtein`
- registry-only window helpers: `row_number`, `rank`, `dense_rank`, `lag`, `lead`, `first_value`, `last_value`, `nth_value`, `cum_sum`, `cum_min`, `cum_max`, `cum_count`

## Unsupported claim policy

Unsupported SQL, joins, broad SQL solving, backend-specific DataFusion claims, and registry-only autocomplete entries must fail closed with explicit diagnostics. Documentation may mention registry-only entries only as autocomplete/planned/adapter-specific metadata, not as current shared-engine support.

Verification guard:

```bash
./scripts/check-sql-capability-docs.rs
RUSTC_WRAPPER= RUSTC_BOOTSTRAP=1 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=target cargo test -p seaglass-sql registry_only_functions_fail_closed_in_shared_engine --lib
```
