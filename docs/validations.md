# Validations in Seaglass

## Overview

Seaglass provides a comprehensive validation system that allows you to ensure data quality throughout your transformation pipeline. Validations check data integrity and enforce business rules without modifying the data.

## Rule Expressions

A validation rule's `expression` is a SQL-like predicate that every row must satisfy. This allows complex rules with AND/OR logic, including cross-column validation. A row for which the expression is false or NULL (`price > 5` with an empty price) is a violation, and `NULL OR true` is true. `IS UNKNOWN` and `IS NOT UNKNOWN` are accepted as the boolean-predicate spellings of `IS NULL` and `IS NOT NULL`.

`NOT` preserves unknown results: `NOT NULL` is NULL, not an evaluation error. `value BETWEEN low AND high` combines the nullable comparisons `value >= low` and `value <= high` with SQL `AND`. A false comparison makes the result false even if the other bound is NULL: `2 BETWEEN NULL AND 1` and `2 BETWEEN 3 AND NULL` are false, and their `NOT BETWEEN` forms are true. When neither comparison is false but one is unknown, the result stays NULL (`2 BETWEEN 1 AND NULL`); negating it still yields NULL. These rules apply to both native SQL and scalar validation, which accepts only true results.

In scalar validation, unary numeric `+` and `-` also preserve NULL, including bare NULL literals and NULL numeric columns. `COALESCE(-amount, 0)` can supply a default for a missing amount, and `(-amount) IS NULL` can test for it without an evaluation error. Nonnumeric operands (including numeric text) still require an explicit numeric cast, and negating the smallest signed 64-bit integer still fails rather than wrapping.

The row evaluator supports these scalar SQL functions: string `LENGTH`, `CHAR_LENGTH`, `UPPER`, `LOWER`, `TRIM`, `LTRIM`, `RTRIM`, `REPLACE`, `CONCAT`, `SUBSTRING`/`SUBSTR`; numeric `ABS`, `ROUND`, `FLOOR`, `CEIL`, `SQRT`, `POWER`/`POW`; date parts `YEAR`, `MONTH`, `DAY`, `HOUR`, `MINUTE`, `SECOND`; type checks `IS_NUMERIC`, `IS_DATE`, `IS_DATETIME`, `IS_BOOLEAN`; `COALESCE`; and `CAST` to integer, float, string, date, or datetime. SQL NULL semantics apply: unresolved comparisons, patterns, and membership return NULL, which is a violation. Date parts need a date/datetime value; use `CAST(text AS DATE)` first for text columns. `FLOOR`, `CEIL`, `SQRT`, and `POWER` accept numeric text and booleans (`true` is 1, `false` is 0); `IS_DATETIME` accepts optional fractional seconds and an already-typed datetime. Type checks trim surrounding whitespace before parsing; `IS_BOOLEAN` also accepts numeric 0 and 1 (including 0.0 and 1.0).

### Example
```nickel
V.rule "customer_basics"
  "age >= 0 AND age <= 120 AND email MATCHES '.*@.*' AND (status = 'active' OR status = 'pending')"
  "Customer failed the basic checks" {
  mode = "fail",
  description = "Every record must satisfy this predicate",
}
```

`V.rule name expression message details` comes from `let V = import "validations.ncl" in`; `details` must give `mode` and `description`. The rule goes in a node's `validations` list (see Node-Level Validations below).

The other stdlib helpers (`V.not_null`, `V.in_range`, `V.one_of`, `V.is_type`,
`V.matches`, and the rest) default `index = 0`, so two of them in one node trip
the duplicate-index rule:

```
validations[1].index 0 is duplicated on node 'n1'; give each rule a distinct
index or wrap the list in V.with_indices
```

Two rules on one node cannot share a name: the Nickel contract and the
JSON/.sg loaders refuse `validations[1].name duplicates validation name
'positive' on node 'n0'`, because the run summary keys findings by rule name and
would merge the two rules into one line.

`V.with_indices [...]` assigns each rule its position as its index, and
`V.rule` leaves `index` unset, so any number of `V.rule` entries in one node
load without an explicit index. A rule's `index` (the JSON field is `order`) is the
explicit evaluation order: rules run in ascending index order, and rules that share
an index keep their list order.

### Complex Expression Examples
```sql
-- Business rule validation
(customer_type = 'premium' AND credit_limit >= 10000) OR (customer_type = 'standard' AND credit_limit <= 5000)

-- Data quality checks with multiple conditions
order_date <= ship_date AND quantity > 0 AND (status != 'cancelled' OR refund_amount > 0)

-- Using IN operator with OR conditions
country IN ['US', 'CA', 'MX'] AND (age >= 18 OR parent_consent = true)

-- Cross-column validation
end_date > start_date AND min_value <= max_value

-- Nested parentheses for complex logic
(product_type = 'digital' OR (product_type = 'physical' AND warehouse_id IS NOT NULL)) AND price > 0

-- Using NOT operator
NOT status IN ['cancelled', 'refunded'] AND payment_received = true
```

A rule record also accepts a `where_clause` field that limits the rows the rule checks (see [Conditional Rules](#conditional-rules)). It does not replace `expression`: a rule with only a `where_clause` fails with `Validation 'name' is enabled but missing an expression`, and an enabled rule with a blank `expression` fails with `Validation 'name' is enabled but has an empty expression`. `seaglass-cli validate` and every run both report these with exit 3, so a JSON or `.sg` pipeline cannot reach execution with a rule that has nothing to check. A `Filter` transformation, by contrast, uses its own `where_clause` to drop rows.

### Benefits of Rule Expressions
- **Single Expression**: Define all validation logic in one place
- **Complex Logic**: Support for AND/OR operators and parentheses
- **Better Performance**: Single pass evaluation instead of multiple condition checks
- **SQL Familiarity**: Uses familiar SQL-like syntax
- **Operator Precedence**: AND has higher precedence than OR; use parentheses for clarity

### Supported Features
- **Operators**: =, !=, <, >, <=, >=, IN, MATCHES (whole-value pattern match, see below)
- **Logical**: AND, OR, NOT
- **Boolean Literals**: `true` and `false` (unquoted)
- **Precedence**: NOT (highest) > AND > OR (lowest)
- **Examples with NOT**:
  - `NOT status = 'blocked'`
  - `NOT email MATCHES '.*@spam\\.com'`
  - `age >= 18 AND NOT (status IN ['blocked', 'suspended'])`
- **Boolean Examples**:
  - `is_active = true`
  - `verified != false`
  - `has_permission = true AND is_admin = false`

### MATCHES patterns
`value MATCHES 'pattern'` is SQL `SIMILAR TO`: the **whole** value must match, so
`email MATCHES '@'` accepts only the one-character value `@`; write `'.*@.*'` for
"contains" (`'^abc'` and `'abc$'` behave the same as `'abc'`, not as prefix and
suffix tests). The rest of the pattern is regex syntax (`.`, `*`, `+`, `?`, `|`,
`(...)`, `{m,n}`, `[a-z]`), plus two SQL wildcards **outside** square brackets:
`%` matches any run of characters and `_` any single character. Inside `[...]`
both are ordinary members, so `'[A-Za-z0-9_]+'` accepts underscores and nothing
else, and `'[a-z._%+-]+@.*'` accepts a local part with `_` or `%`. Put a backslash
before a wildcard to match it literally: `'user\\_[0-9]+'` requires an underscore.

## Validation Modes

`mode` alone decides whether a violation is a warning or an error at
execution time (`warn` keeps rows and reports advisory findings; `fail`,
`strict`, and `collect` report errors). The rule's `severity` field is
descriptive metadata for the editor and exports; it does not change whether a
run fails. Validation reports and CSV exports render the failing value as data
(`10`, `ada`, `null`) rather than a debug wrapper.

A rule's `mode` is one of five values:

- `warn`: reported as a warning; the run continues and publishes its output. Useful for monitoring data quality without losing records, for example suspicious phone numbers.
- `collect`: reported as an error; the run continues and publishes its output (exit code 0).
- `fail`: reported as an error; the run stops, publishes nothing, and exits with code 4. Useful for critical data quality checks, for example missing required fields.
- `strict`: behaves like `fail`.
- `skip`: the rule is not evaluated.

No mode removes rows by default: a smaller output comes from transformations, and the
CLI logs it as `Transformations reduced rows by N` beside the rules'
`Validation reported ...` line. `enabled = false` or `mode = "skip"` turns a rule off;
the `active` flag does not change whether a rule runs. `validation.on_failure = "split"`
is the explicit exception: it removes the rows that fail an enabled rule from that node's
output before downstream work (see the rejected-rows output below).

### Rejected-rows output

Set `validation.rejected_output = "rejects.csv"` to write every row that fails an enabled
row-level rule, whatever the report's collection limits keep. Each rejected row keeps the
node's columns and adds three: `_seaglass_node` (the node id), `_seaglass_rules` (every
failed rule name for that row, `;`-separated), and `_seaglass_row` (the row number the
validation report uses). The file format follows the extension: `.csv`, `.json`,
`.parquet`, `.arrow`/`.ipc`/`.feather`, or `.xlsx`/`.xls`. An existing rejects file is
refused unless the run was allowed to overwrite output (`--overwrite`), the same policy the
main output follows, so a rejected-rows run never replaces yesterday's file by accident.

- `on_failure = "keep"` (the default) leaves every row in each node's output.
- `on_failure = "split"` removes the failing rows from that node's output before downstream
  transformations run, so the main output shrinks as well.
- A fail-mode rule still fails the run with exit code 3 (or 4 for an unsupported format),
  and the rejected rows are written first so the operator can inspect them.
- `seaglass-cli --rejected-output FILE` and `--on-failure keep|split` override the pipeline's
  settings for one run; without them the pipeline file decides.
- A run warns when `rejected_output` is set but `validation.enabled = false` or no enabled rule
  exists, because nothing can be written.
- `validate` refuses a rejected-rows path the run would refuse: a blank value, an absolute
  path, or an extension outside the list above (exit 3), so a typo does not wait for the run.
- Source-bounded streaming collects each chunk's rejected rows and publishes them once at
  the end, so a streamed run holds the rejects in memory until then; the in-memory run does
  the same for the whole table.
- When no row fails, no rejected file is written and the receipt's `rejected_output` is absent.
  That also means an older rejects file is left untouched; check the receipt rather than
  assuming the file on disk came from this run.
- Aggregate rules have no row identity; a run that configures a rejected output logs
  `[WARN] node '<id>' validation '<name>' uses an aggregate expression; it has no
  row-level rejects for the rejected-rows output`.

A validated node whose frame already carries one of the three reserved column names is
refused rather than silently overwriting it. Source-bounded streaming writes the same rows
with the same row numbers, because chunk offsets shift `_seaglass_row` before the rows are
appended.

The pipeline's `validation` block is the policy for those rules: `enabled = false`
turns every rule off, `stop_on_error = true` stops at the first rule that reports an
error, and `max_errors_count`/`max_warnings_count` bound how many detail records a
report keeps (the summary still counts them all). The category toggles
(`validate_types`, `validate_ranges`, `validate_formats`,
`validate_business_rules`, `validate_references`) are accepted only at their default
`true`: setting one to `false` fails the load with `Unsupported validation policy
field 'validate_ranges': category-specific validation toggles are not mapped to node
rules`, because a rule carries its own category and the toggle would silently not
apply. `seaglass-cli` also warns when the stored `execution` block differs from the
run options (see [transformations.md](transformations.md)).

A malformed aggregate rule is refused when the pipeline loads: `SUM(amount) GROUP BY > 100`
fails with `Invalid condition expression: ... GROUP BY requires at least one column`
(exit 3), because the aggregate grammar is checked without data. A special column name
in an aggregate expression may be quoted with backticks or double quotes
(`COUNT("api-key") GROUP BY "api-key" <= 1`), as in the row-expression language. A rule's `where_clause` is
checked the same way: a `GROUP BY` rule cannot be scoped (`where_clause is not supported on
GROUP BY rules; filter the rows in an earlier node instead`) and a clause that does not
parse is refused before the rows run. Other unevaluable rules
are discovered at run time — a rule that names a column the node does not have
(`amout >= 0`) checks no rows. Under `collect` it is recorded as an error on the pseudo-column `validation_error` and under `warn` as a warning, so a `collect` or `warn` run still exits 0; `fail` and `strict` stop the run. Each of those four modes logs `WARN Validation 'typo' did not run, so it checked no rows: ...` with the engine's reason and the available columns, because the summary line `Validation reported 1 error(s)` otherwise reads as one failing row (`skip` never evaluates the rule). `seaglass-run` installs no log subscriber and has no validation CSV option, so read its `--report-json` totals (`validation_errors`, `validation_warnings`, and the omitted counts) or the audit receipt there.

### Viewing warnings in the web editor

The Validation Results panel shows Warn-mode findings separately from Fail-mode errors. Its summary displays an error count and, when warnings exist, a separate warning count; the **Warnings** section lists each warning message. Warn-mode findings do not stop processing or turn the error count into a failure. Check this panel after applying a rule to distinguish retained data with warnings from rejected data with errors.

## Validation Conditions

Validations use a condition syntax that supports various operators:

### Comparison Operators
- `==` or `=` - Equal to
- `!=` or `<>` - Not equal to
- `>` - Greater than
- `>=` - Greater than or equal to
- `<` - Less than
- `<=` - Less than or equal to

### Pattern Matching
- `LIKE` / `NOT LIKE` - Whole-value SQL patterns: `%` matches any sequence (including newlines), and `_` matches one Unicode character. An explicit `ESCAPE '!'` makes the next pattern character literal: `code LIKE 'A!_%' ESCAPE '!'` matches `A_42` but not `AX42`; `!!` matches a literal `!`. Text and patterns support Unicode, but the current SQL parser requires the escape character itself to be single-byte.
- Scalar validation accepts literal, column and computed `LIKE` patterns, and preserves NULL when either operand is NULL. For non-NULL scalar operands, an unfinished escape at the end of a pattern is rejected rather than matched literally. Native SQL execution accepts literal string or bare NULL patterns; `LIKE NULL` returns Boolean unknown rather than a pattern error.
- `MATCHES` - Regex pattern matching
- The pattern is a regular expression matched against the whole value; `:email`-style shortcuts are not expanded here (see regex.md)
- `SIMILAR TO` / `NOT SIMILAR TO` - SQL-style pattern matching (`%` matches any text and `_` one character), e.g. `email SIMILAR TO '%@%'`.
- Columns named `SIMILAR` or `TO` remain valid identifiers; editor dependency checks recognize these words as operators only in a complete `SIMILAR TO` phrase.

### Set Operations
- `IN` - Check if value is in a list

## Examples

### Basic Validation
```nickel
V.rule "age_validation" "age >= 18" "Must be 18 or older" {
  mode = "warn",
  description = "Adults only",
}
```

### Email Validation
`MATCHES` takes a regular expression and matches the whole value; predefined
`:email`-style shortcuts belong to the `RegexValidate`, `RegexExtract`, and
`RegexReplace` transformations (see [regex.md](regex.md)).
```nickel
V.rule "email_check" "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'" "Invalid email format" {
  mode = "warn",
  description = "Email must look like an address",
}
```

### Multiple Value Check
```nickel
V.rule "status_check" "status IN ['active', 'pending', 'completed']" "Invalid status value" {
  mode = "fail",
  description = "Status must be one of the known values",
}
```

### Custom Regex Pattern
```nickel
V.rule "product_code_check" "code MATCHES '^[A-Z]{3}-\\d{4}$'" "Invalid product code format" {
  mode = "fail",
  description = "Product codes look like ABC-1234",
}
```

## Cross-Column Validation

Validate relationships between multiple columns by referencing them directly in a rule's expression:

```sql
-- Ensure date relationships are correct
start_date <= end_date

-- Validate calculated fields
total == (price * quantity + tax)

-- Compare password fields
password == confirm_password

-- Complex multi-column rules
min_value <= current_value AND current_value <= max_value
```

For more details, see the [Cross-Column Validation Guide](cross_column_validation.md).

## Conditional Rules

A rule's `where_clause` limits the rows it checks: the expression is evaluated only
on rows where the clause is true, and every other row (including one where the
clause is NULL) passes. Row numbers in the report still count every input row.

```nickel
{
  name = "physical_items_ship",
  expression = "warehouse_id IS NOT NULL",
  where_clause = "product_type = 'physical'",
  error_message = "physical items need a warehouse",
  mode = "collect",
}
```

A whole-table aggregate expression (`SUM(amount) > 100`, `COUNT(*) = 6`) still
computes over every input row when the rule has a `where_clause`: the clause
selects which rows record the violation, not which rows feed the aggregate. A
scoped aggregate therefore needs a `Filter` in an earlier node
(`Filter` keeps the `where_clause` rows, then the rule aggregates that node's
input). Measured: `COUNT(*) = 2` scoped to two of three rows reports both scoped
rows, because `COUNT(*)` counted all three.

A GROUP BY rule refuses a `where_clause` (the rule records `where_clause is not
supported on GROUP BY rules`); filter the rows in an earlier node instead. The
`V.rule` helper does not take the field, so write the rule as a record, as above.

## Node-Level Validations

Validations are applied at the node level in your pipeline:

```nickel
{
  id = "validate_customer_data",
  name = "Customer Data Validation",
  input_source = "clean_data",
  transformations = [],
  validations = [
    V.rule "email_validation" "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'"
      "Invalid email address" {
      mode = "warn",
      description = "Email must look like an address",
    },
    V.rule "age_validation" "age >= 0 AND age <= 120" "Invalid age value" {
      mode = "fail",
      description = "Age must be plausible",
    },
  ],
}
```

A node's validations run against the node's **input**, before its own
transformations. A rule on a column the node creates (a `ComputedColumn`, or the
join source's columns on a `Join` node) fails with "Validation execution error:
unable to find column", and a rule on a column the node rewrites or filters sees
the unchanged values and all rows. Put such a rule on the next node, whose input
is this node's output.

Each rule needs a non-empty name. Names that differ only by surrounding
whitespace count as duplicates, because the summary and report group findings by
name; `validate` and a run both refuse such a pipeline with exit 3 before any
rows execute.

## Validation Reports

After a run that recorded findings, `seaglass-cli` prints a `Validation Summary:` to
stderr: one `Node "<name>":` block per node with error records (`✗ <condition>: N
violation(s)`), then a `Warnings:` block for warn-mode findings (the merged report
carries no node for them), then the totals. Blocks are grouped by node id, because
node names need not be unique; when two nodes share a name, each heading adds its
id (`Node "Same (a)":`). The node count covers the nodes named in
error blocks, so a warn-only run prints `1 violation(s) (0 error(s), 1 warning(s))`
without claiming a node count. A run whose details were truncated prints the
condition counts under no node heading and without a node count, because only the
merged report keeps the exact totals; the truncation notice that follows names the
recorded and total counts.

`--validation-report` and `--validation-csv` are produced from a completed run.
A `--dry-run` preflight executes no rows, so both flags are skipped with a log
line naming them and the reason.
A `fail`/`strict` violation stops the run, but the CLI still writes both files
with the findings that stopped it, plus the audit receipt when one was requested;
`collect` and `warn` runs write both files too. Only a failure that carries no
validation report — an execution error, for example — leaves them unwritten, and
the CLI logs `--validation-report '<path>' was not written because pipeline
execution failed` instead of leaving the request silently absent. A sink
guardrail that runs after validation (`--max-output-rows`, an unwritable output)
also carries no report: that run prints the sink error instead of a `Validation
Summary` and writes neither file, even for `warn`/`collect` rules that recorded
findings. The failure
receipt is written in both cases. A downstream execution error can fail the run
before an upstream node's rules are evaluated (measured in both lazy and
`--no-lazy` runs: a later `UpperCase` on an integer column reported
`Failed to collect lazy frame: invalid series dtype` while an earlier `fail`-mode
rule on another node never ran), so that run reports the execution error, leaves
the rule's findings out of the report, and skips the validation files.

When validations fail in Warn mode, Seaglass keeps processing and reports the violations.
Strict/Fail mode rejects invalid input and does not publish a successful output.

### Command Line Options
```bash
# Export validation errors and warnings as CSV
seaglass-cli -p pipeline.ncl --validation-csv validation_findings.csv

# Export validation errors in key-value format
seaglass-cli -p pipeline.ncl --validation-report validation_report.txt

# Log validation failures to a file
seaglass-cli -p pipeline.ncl --log-file validation.log
```

CSV validation reports escape formula-leading text fields (including node names,
reported values, messages, and warnings) with a leading apostrophe before
encoding; row indices and summary counts remain numeric. Both the CLI
`--validation-csv` report and `ValidationExportService` CSV summary use this
default policy.

The key-value report (`--validation-report`) names its heading after its contents:
`# Validation Warnings - <timestamp>` when the run recorded warnings and no error
records (the warnings then follow directly), and `# Validation Errors - <timestamp>`
otherwise, with a separate `# Validation Warnings` section after the error records.
It writes one record per line
(`type="row"`, `type="aggregate"`, `type="warning"`) with every text field
double-quoted. Inside a field, backslash, double quote, newline, carriage
return, tab, other control characters, and the Unicode line and paragraph
separators are written as escapes (`\\`, `\"`, `\n`, `\r`, `\t`, `\u{1b}`), so
a cell value or a node, column, or message text can never start a second record
and a consumer can read each field back unchanged. Aggregate records give
`group` and `aggregate_values` as sorted `{key: value}` text, and
`affected_rows` as a bare integer, the way `row` and `original_row` are bare on a
row record.

### Report Contents
- Original row index for easy reference
- Column name that failed validation: the rule's `column` when it is set and the
  data has it (every single-column `V.*` helper sets it), otherwise the
  alphabetically first column the expression reads, so give a cross-column rule
  such as `price > cost` a `column` to choose which value is reported
- Actual value that failed, taken from that column
- Error message: the rule's `error_message` when set, otherwise
  `Validation '<rule name>' failed`, so the rule name appears in the report only
  for rules without a custom message; the `condition` field (the rule's
  expression) identifies the rule either way
- Node where validation failed

Cells of columns whose names look like credentials or identifiers (`password`,
`token`, `secret`, `api_key`, `ssn`, `credit_card`, and the other names the data
preview masks) are written as `[REDACTED]` in the reports, fail-mode diagnostics,
and every other consumer of the findings. This covers a failing row's `value` and
the group keys of aggregate violations (`V.unique "api_key"` reports
`api_key: [REDACTED]`); `row` and `original_row` still locate the record in the
input.

The CLI CSV uses `node_id,node_name,column,row,original_row,value,condition,message,rule`.
`rule` names the rule for a warn-mode finding (the warning text carries it) and is
empty for error records, whose `condition` identifies the rule. A row-level warning
(`Validation '<rule>' failed at row …`) fills the row and column cells; an aggregate
or execution note (`Validation '<rule>': …`) keeps its full text in `message`. The
key-value form adds `rule="<name>"` to a warn-mode line the same way.
An aggregate violation (a rule with `GROUP BY`, such as `V.unique`) writes one
row with `column` and `value` set to `aggregate`, empty `row` and
`original_row`, and the group named in `message` (`dept unique failed (dept:
a)`); the key-value report carries the full `group` and `aggregate_values`
text. A rule that calls an aggregate function without `GROUP BY`
(`SUM(amount) > 100`, `COUNT(*) = 6`) is a row predicate evaluated against the
whole table, so when it fails every row is reported rather than one aggregate
record; write the `GROUP BY` form when you want a single finding. The record's
`value` is the failing column's value when the expression names one; a
column-less rule such as `COUNT(*)` leaves it missing, which the CSV writes as
`N/A` and the key-value form as `value="null"` (and `row`/`original_row` as an
empty CSV cell or `null`), so the same absence reads the same way inside each
format. Both forms need the whole table, so streaming refuses them.
`row` and `original_row` count data rows from 0 in the data the rule ran against (the
node's input, see above) and do not count the header, so `row = 0` is the first data row
(line 2 of a CSV with a header) and `row = 1` the second. The same numbers appear in
`fail`-mode diagnostics (`row 1`) and warn-mode messages; for a node that follows another
node they count that node's input rows, not lines of the original file. A run with
`--enable-streaming` validates one chunk at a time but numbers rows the same way, from
the start of the node's whole input, so its report matches an in-memory run's.
A `fail` or `strict` rule is the exception: the run stops at the first chunk with a
violation, so the failure message and receipt count only the rows read so far
(`reported 2 validation error(s)` where an in-memory run of the same data
reports 8); later chunks are never read.
Structured error records populate these fields. Warn-mode findings are recorded
as text (`Validation '<rule>' failed at row <n> (column: <col>): <message>`), and
the CSV and key-value formatters split that text back into `column`, `row`,
`original_row`, and `message` (the rule's message without the location prefix).
`node_id`, `node_name`, `value`, and `condition` stay empty on those rows because
the warning text does not carry them. A warn-mode run can succeed while still
writing warning rows.

### Collection limits

A run records at most `validation.max_errors_count` error details (default 100) and
`validation.max_warnings_count` warning details (default 1000), taking each rule's
first failing rows in input order, but it counts every violation: a limit of `0`
selects the default rather than recording no details (a `mode = "collect"` rule
counts its findings as errors, so `max_warnings_count` bounds only warnings a rule
can actually record, such as `warn`-mode findings with `severity = "warning"`). The summary,
`seaglass-run`'s report, and the audit receipt give the full totals, and when
details were left out `seaglass-cli` prints `Validation details were truncated:
reports list 100 error(s) and 144 warning(s) of 216 and 144 total` (the key-value
report adds a `type="truncation"` line). The console summary is headed
`Validation Summary:`; a warn-only run prints only its `Warnings:` section there.
A run that also passes `--validation-csv` prints a `Validation Error Summary:`
block with per-node/column error counts before it, and that block is absent when
the run recorded no errors. Both blocks group by node id; when two nodes share a
name, the id appears after it (`Node 'Same (a)', Column 'id': 1 error(s)`). A `fail`-mode rule still stops the run at its first
violation. Streaming applies the same limit across the whole run:
each chunk applies it to its own findings and the merged report is truncated
again, so a streamed run with `max_errors_count = 1` records one detail, not
one per violating chunk. A source-bounded streaming report also keeps at most
64 error details and 64 warning details per node
(`SOURCE_BOUNDED_VALIDATION_SAMPLE_LIMIT`), the sample it can hold without
growing with the chunk count, so a streamed run of 216 violations lists 64
details where an in-memory run lists 100; the totals, the omitted counts, and
the truncation line still count every violation. A limit of `0` selects the compatibility defaults
(100 errors and 1000 warnings) rather than recording nothing, and the
pipeline's `validation.stop_on_error = true` fails any run that records at
least one validation error — including `collect`-mode errors — with exit 4
before output publication; warnings alone do not stop it. Raise the limit in
the pipeline's `validation` section to record more details:

```ncl
validation = { max_errors_count = 1000 },
```

## Best Practices

1. **Use the Filter transformation** for data cleaning operations that remove rows
2. **Use Warn mode** for data quality monitoring
3. **Use Fail mode** for critical business rules
4. **Combine multiple validations** for comprehensive checks
5. **Write the regular expression** for common formats (email, phone, etc.) in `MATCHES`; the `:email` shortcuts belong to `RegexValidate`
6. **Provide clear error messages** to help with debugging
7. **Order matters** - validations are applied in sequence

## Performance Considerations

- Validations are applied during pipeline execution
- Complex regex patterns may impact performance
- Prefer the simplest pattern that states the rule
- With `--enable-streaming`, rules run once per chunk. A rule that calls an
  aggregate function (`SUM(amount) > 100`, `COUNT(*) = 6`, `amount <= MAX(amount) / 2`,
  or an aggregate rule with `GROUP BY`) needs the whole table, so an explicitly
  streamed run refuses it before reading any rows with `Validation 'six' on node 'n1'
  calls an aggregate function ... but streaming evaluates rules one chunk at a time`
  and `Hint: run without --enable-streaming to process the whole input in memory`
  (exit 4); without that check it compared each row with its chunk's total.
  Auto-streaming falls back to an in-memory run for such a pipeline.
