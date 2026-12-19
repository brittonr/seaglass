# Synthetic data generator

`seaglass-cli generate-data` creates bounded deterministic CSV input rows for local fixtures, demos, and validation/regression evidence. Select exactly one source:

- `--schema` reads an explicit `SyntheticDatasetSpec` JSON (a leading UTF-8 BOM is ignored). `--mode` accepts `valid`, `edge`, and `invalid` in any ASCII case, ignoring surrounding whitespace. It supports string, integer, float, boolean, and date columns, bounded numeric/date ranges, string enums, and nullability. This path generates from the spec alone; it does **not** evaluate pipeline validation rules. Unknown fields are refused (`unknown field `integer_rnage`, expected one of ...`), because a misspelled range would otherwise fall back to the default and publish a fixture the document does not describe. The dataset `name` must not be empty (it names summaries and default fixtures). A column name must not be empty, whitespace-only, or contain a NUL byte (the reader trims a blank header to an empty name, and refuses a NUL byte as binary), and a string enum must not contain a NUL byte, and it may appear only once: a duplicate fails with `synthetic column 'a' is defined more than once` (exit 3) instead of colliding in the CSV header.
- `--pipeline` loads a Seaglass pipeline (`--lib-path` supports Nickel imports), derives an input spec from its referenced columns, and checks the serialized CSV against its enabled, non-`skip` node `Validation` expressions using the pipeline's SQL/Polars rule evaluator. Only the bounded rule subset below is supported; an unsupported or contradictory enforced rule fails before CSV or summary publication rather than claiming rows are valid.

For `--pipeline`, each validation expression must be a conjunction (`AND`, with optional parentheses) of supported column-to-literal predicates:

- integer/float bounds and equality, including negative literals: `amount > 10 AND amount <= 20`, `score >= -0.5`, and `BETWEEN` with literal bounds: `amount BETWEEN 10 AND 20` (`NOT BETWEEN` is outside the subset);
- string equality and literal membership: `status = 'paid'`, `status IN ('new', 'paid')`, also written over the column's text form as `CAST(status AS STRING) IN ('new', 'paid')`;
- non-null requirement: `name IS NOT NULL`, and the non-empty check `name != ''` or `CAST(name AS STRING) != ''` (generated strings are never empty).

A numeric `IN` and numeric bounds on the same column intersect: the generator keeps only the allowed values that satisfy the bounds, so `V.in_range "n" 1 5` together with `V.one_of "n" ["3", "4"]` emits 3 and 4 in valid/edge mode. These cover the predicates the stdlib helpers `V.not_null`, `V.in_range`, and `V.one_of` write, so a pipeline authored only with those helpers works with `--pipeline`. Those helpers default `index = 0`, so list several of them in one node through `V.with_indices [...]` (see [validations.md](validations.md#node-level-validations)); two default-indexed helpers are rejected with `validations[1].index 0 is duplicated on node 'n1'`. `V.unique`, `V.matches`, `V.is_type` (`IS_DATE(...)`, `IS_DATETIME(...)`, `IS_BOOLEAN(...)`), and the length helpers are outside the subset and fail the same way as any other unsupported rule.

Integer strict bounds are strict (`amount > 10` starts at 11); strict float bounds use the next representable `f64` inside the requested interval. Fractional equalities are not rounded to a 0.001 grid. Intersections with no representable value fail before publication. Float predicate literals remain limited to finite values within ±1e12; explicit `--schema` ranges can use wider finite bounds.

Rules may mix integer and fractional literals on one column, for example `amount > 1 AND amount < 1.5`, or `amount > 1` and `amount < 1.5` as separate validations. Any enabled, non-`skip` fractional literal selects the float domain for every enforced rule on that column before bounds are intersected, so predicate and rule order do not change the result. Disabled and `skip` rules never promote a column; integer-only columns stay integer-valued.

`OR`, `LIKE`, functions, aggregates, column-to-column comparisons, other SQL expressions, and mixed incompatible types are outside the subset; no partial extraction from unsupported expressions is treated as proof. The tool does not solve arbitrary SQL, joins, aggregates, or post-transformation output schemas.

Disabled (`enabled = false`) and `skip`-mode validations do not constrain generated rows. Enabled `skip` expressions must still parse, matching the executor's behavior. The pipeline executor currently evaluates `active = false` when `enabled = true`; the generator follows that runtime behavior rather than treating `active` as an independent switch.

A rule's `where_clause` (see `docs/validations.md`, Conditional Rules) adds its columns to the generated input, and a column it compares with a number is generated as a number (default range) unless a rule already types it. The clause does not constrain the generated values: `valid` and `edge` rows satisfy the rule's expression on every row, which covers the rows the clause selects. Verification applies each rule only to the rows its `where_clause` selects, as the executor does, so `invalid` mode needs every row to violate a rule on a row that rule checks; a row whose only violation lies outside a rule's `where_clause` fails generation with `all compiled rules evaluated to true; a rule with a where_clause flags only the rows its where_clause selects` instead of publishing rows the pipeline accepts.

`--rows N` and `--seed N` control bounded deterministic replay. One invocation generates
at most 1,000,000 rows, matching the default execution sink row limit: the generator
builds every row in memory, so a larger `--rows` fails with exit 3
(`--rows 1000001 exceeds the maximum 1000000 generated rows; generate a smaller
fixture`) before any file is written. In `valid` mode every emitted pipeline row must satisfy every enforced supported rule; `edge` includes supported boundary values that still satisfy them; `invalid` intentionally emits rows violating at least one enforced rule (or fails rather than publishing an unverified fixture).

Explicit date bounds must parse as calendar dates and satisfy `min <= max`. Malformed dates (such as `2024-02-30`) and reversed bounds fail with exit 3 before CSV or summary publication in every mode, including `--rows 0`; existing output files remain unchanged. Bounds are not silently replaced or swapped. Valid date ranges retain their seeded CSV output, including leap-day boundaries, nullability, and dates before the Unix epoch.

Invalid integer samples must be representable `i64` values outside the inclusive
column range. If an integer column spans `[-9223372036854775808,
9223372036854775807]`, no such value exists: nonempty invalid generation through
`generate_synthetic_dataset` returns `SyntheticDataError::NoInvalidInteger`
with the column name. `generate-data --schema` exits 3 before publishing CSV or
summary output, preserving existing files and leaving missing output directories
uncreated. Valid/edge generation and zero-row header-only output remain supported.
Ranges with a representable value on either side still generate invalid integers.

Invalid string-enum samples must not match any permitted value, including single-option enums derived from equality rules. If the usual marker is already allowed, generation appends underscores until the marker is outside the enum. Selection remains deterministic; non-colliding invalid samples and `valid`/`edge` output stay unchanged.

For finite float bounds, `invalid` samples use the adjacent representable `f64` outside the permitted interval rather than adding or subtracting `1.0`. Lower bounds use their next smaller value; upper-only pipeline rules use the effective upper bound's next larger value. At a lower bound of `-f64::MAX`, this produces `-inf`, intentionally outside all finite values. Invalid sample values can change from earlier versions; `valid` and `edge` generation are unchanged.

Float CSV cells use round-trip `f64` text rather than three-decimal rounding. Integral floats retain float syntax (`1.0`, not `1`) so CSV inference preserves their floating-point type. Generation remains deterministic, but float CSV bytes can differ from older three-decimal output for the same seed. Valid float generation also uses overflow-safe interpolation when finite endpoints have a nonfinite difference, such as `[-1e308, 1e308]`.

A rule set containing only a "value must be present" rule (`IS NOT NULL`, or the non-empty check `name != ''` / `CAST(name AS STRING) != ''` that `V.not_null` emits) produces invalid rows as null cells when the generated dataset has at least two columns: the null is an empty field, which the native pipeline reads as null and which fails the rule. A single-column dataset cannot represent a null row — it would be a blank line, and the reader drops a blank line that ends the file — so `--mode invalid` fails with `invalid mode cannot write a null cell into a single-column CSV ...; generate at least two columns ...` instead of publishing rows that silently pass. CSV is the only output format. With `--summary-json`, generation warnings are also printed to stderr
(`Warning: pipeline did not expose referenced input columns; using default 'value'
string column`) so a run that fell back to a default column does not look clean while
its summary sits in a file; without the flag they stay in the stdout summary.
`--summary-json` writes the machine-readable summary: `seed`, `rows`, `mode`, `columns`,
`warnings`, `output`, `output_format` (`csv`), `dataset` (the spec's `name`), `input` (the
`--schema` or `--pipeline` path), and `csv_formula_policy` (`escape`, the policy applied to
the generated CSV).

Without `--summary-json`, the summary is newline-terminated JSON on stdout and the human success message goes to stderr. The command writes and flushes stdout before reporting success. A broken pipe or full stdout device returns an output error with exit 1 rather than panicking. The CSV is already published at that point and remains intact; this is not a transaction that rolls back the CSV on summary failure. With `--summary-json`, the summary goes only to its file and does not require working stdout.

`--out` and `--summary-json` must name different destination entries. Identical paths, relative aliases (including missing parents followed by `..`), and directory-symlink aliases fail with exit 3 before generation or output-directory creation; existing files remain untouched. Only parent directories are resolved: distinct leaf names remain valid even if they currently share a symlink target or hard-linked file, because publication replaces each leaf entry. This is a point-in-time admission check, not a multi-file transaction or a lock against concurrent parent-directory changes. `--out` and `--summary-json` must name files: an existing directory, or a path under a parent that is a file, is refused with exit 3 before generation.

Generated CSV applies the fixed `Escape` formula policy to user-controlled column-name headers and String/Date cell values before encoding: after ASCII whitespace/control, leading `=`, `+`, `-`, or `@` receives an apostrophe. Integer/float negatives remain numeric, and a String/Date cell whose whole text parses as a finite number (for example `-1` in a numeric `IN` set) is left numeric too, so the CSV reader infers a numeric column and a negative keeps its sign. Benign headers retain their bytes, and the input spec remains unchanged. Header names that collide after escaping fail as invalid configuration (exit 3) before CSV publication instead of merging columns. The direct `synthetic_dataset_to_csv` API returns bytes together with typed `csv_formula_policy = Some(Escape)`; the CLI records that selected policy as `"escape"` in its summary JSON.

A missing `--pipeline` or `--schema` file is a missing file (exit 2), matching a run and `validate`; an existing file that fails to load stays a configuration error (exit 3). `--pipeline` checks nonempty fixtures using this same protected CSV representation. If protection changes an emitted value so it no longer satisfies a rule (for example, `status = '=paid'`), `valid`/`edge` generation fails with exit 3 before CSV or summary publication. References to renamed headers fail evaluation in every mode rather than being counted as intentional validation failures in `invalid` mode, and the failure names the protected header and drops Polars' plan dump. Numeric negatives and literals/headers already protected by an apostrophe retain their bytes; `--schema` still performs no pipeline-rule checks.

Verification reads the emitted bytes with native CSV type inference instead of assigning the inferred spec's types to an in-memory frame. Numeric-looking strings such as `'001'` or `'1'`, and normalized booleans such as `'TRUE'`, can therefore fail `valid`/`edge` generation even though the raw strings satisfy a rule. Lowercase boolean literals and heterogeneous string enums remain supported when their actual CSV representation satisfies the compiled predicates. The generator does not force column types or weaken validation to make these fixtures pass.

Output remains headered, comma-separated CSV; the `--out` extension check is case-insensitive (`.CSV` and `.Csv` are accepted, `.txt` is not). For nonempty fixtures with enforced rules, read-back uses the pipeline's `has_header` and `delimiter` settings and the native 100-record schema-inference sample. A pipeline with `io.has_header = false` and enforced rules rejects with `generate-data writes a header row, but the pipeline sets io.has_header = false, so verification would read the header as data. Set has_header = true, or add the header by hand when the fixture has no enforced rules`. Incompatible settings, changed row counts, and CSV parse failures reject before publication; they are not counted as deliberate rule violations in `invalid` mode. Zero-row output and fixtures without enforced rules do not require row-rule verification. The generator does not execute transformations or convert CSV to another pipeline input format.

CLI pipeline example (a pipeline with `id > 0`):

```bash
seaglass-cli generate-data \
  --pipeline examples/pipelines/csv_to_parquet.ncl \
  --rows 8 --seed 42 --mode valid \
  --out target/synthetic-data-generator-check/pipeline-valid.csv \
  --summary-json target/synthetic-data-generator-check/pipeline-summary.json
```

CLI schema example. The spec is a `SyntheticDatasetSpec`; the primitive types and
field names are lower case (`string`, `integer`, `float`, `boolean`, `date`), and
a capitalized `"Integer"` fails with `unknown variant \`Integer\`, expected one of
\`string\`, \`integer\`, \`float\`, \`boolean\`, \`date\``:

```json
{
  "name": "people",
  "columns": [
    { "name": "id", "primitive_type": "integer", "nullable": false,
      "integer_range": { "min": 1, "max": 5 } },
    { "name": "score", "primitive_type": "float", "nullable": true,
      "float_range": { "min": 0.0, "max": 1.0 } },
    { "name": "status", "primitive_type": "string", "nullable": false,
      "enum_values": ["new", "paid"] },
    { "name": "joined", "primitive_type": "date", "nullable": false,
      "date_range": { "min": "2024-01-01", "max": "2024-01-31" } },
    { "name": "flag", "primitive_type": "boolean", "nullable": false }
  ]
}
```

A range or `enum_values` on the wrong primitive type is refused (`synthetic integer
column 'id' cannot use enum_values; it applies only to string columns`, exit 3):
the generator ignores such a field, so the published fixture would not be the one
the document describes.

A `nullable: true` column is still filled in `valid` mode: the fixture stays
non-null so it satisfies every rule. `edge` mode emits one all-null row (every
nullable column empty in the first row) followed by the boundary rows, and
`invalid` mode uses out-of-range values rather than nulls — except the
pipeline-rule case below, where a "value must be present" rule makes the null cell
the violation. That covers the stdlib `V.not_null` helper, whose predicate is the
conjunction `col IS NOT NULL AND CAST(col AS STRING) != ''`: invalid mode writes
the null for either form. A single-column CSV cannot hold a null row (a blank line
is dropped at the end of the file), so the generator refuses it with the
single-column explanation. Add a null row by hand when a fixture must exercise null handling in
`valid` mode.

Every range object needs both bounds: `{"min": 0}` fails with `missing field
\`max\`` and `{"max": 10}` with `missing field \`min\`` (a one-sided bound is not
treated as open-ended). `nullable` defaults to false, `enum_values` is optional for
a string column (absent or empty generates `s_<n>`-style values), and a reversed
range fails with `synthetic column 'n' has an invalid range: min must be <= max`.

```bash
seaglass-cli generate-data \
  --schema target/synthetic-data-generator-check/schema.json \
  --rows 8 \
  --seed 42 \
  --mode valid \
  --out target/synthetic-data-generator-check/valid.csv \
  --summary-json target/synthetic-data-generator-check/summary.json
```

`--out` and `--summary-json` refuse an existing file with `Output file 'x.csv'
already exists; choose a different output path` (exit 3); pass `--overwrite` to
replace it, as `convert` and `new` require. Both destinations are checked before
either is written, so an existing summary refuses the run without publishing the
CSV (the reverse order already refused before its write).

Rust API equivalent (the caller owns pipeline loading and output publication):

```rust
use seaglass_sample_data_provider::synthetic_data::{
    generate_synthetic_dataset_from_pipeline_adapter,
    SyntheticGenerationMode,
};

let pipeline = seaglass_pipeline_io::service::load_pipeline_file(
    std::path::Path::new("examples/pipelines/csv_to_parquet.ncl"),
    &[],
)?;
let fixture = generate_synthetic_dataset_from_pipeline_adapter(
    &pipeline,
    42,
    8,
    SyntheticGenerationMode::Valid,
)?;
// Publish fixture.csv.content and retain its csv_formula_policy with fixture.generation.summary.
// fixture.spec and fixture.generation.rows remain available for diagnostics.
```

Run `scripts/check-synthetic-data-generator.sh` to verify the explicit `--schema` path's deterministic replay, valid/edge/invalid modes, and fail-closed rejection of unsupported output formats. Pipeline-rule generation is covered by the `seaglass-cli` `cli_pipeline_e2e` tests, which hand generated CSV to the runtime rule engine and check strict bounds, disabled rules, unsupported rules, invalid-mode violations, and seed replay.
Run `scripts/check-synthetic-data-owner-boundary.sh` to audit the provider/consumer dependency and source-module boundary. Run `scripts/check-synthetic-readiness-evidence.sh` to execute bounded generation and provider/pipeline/CLI runtime checks and emit a JSON receipt with observed test counts and content digests. These local checks do not establish production readiness or hosted service availability.

The owner guard checks the local Cargo dependency direction, provider module export, and declarations of existing provider-owned fixture-policy APIs throughout pipeline/CLI runtime Rust modules. It allows adapters importing those APIs; it is not a universal detector for newly named fixture policy, which still requires ownership review.
