# Transformations in Seaglass

## Overview

Transformations are the core building blocks of Seaglass pipelines. They allow you to clean, modify, and reshape your data as it flows through the pipeline.

### Import resolution

An authored pipeline's own directory is searched first, so a sibling
`transforms.ncl` or `validations.ncl` shadows the bundled copy. After that come the
bundled stdlib and then each `--lib-path` directory (and `SEAGLASS_LIB_PATH`
entries); a user copy of a stdlib name such as `transforms.ncl` therefore loses to
the bundled file, while a custom module (`mytransforms.ncl`) resolves only through a
lib path. `seaglass-cli --lib-path` and `SEAGLASS_LIB_PATH` both work. Missing
imports fail the load with search-path guidance. If a diagnostic may contain
credentials, its paths and source excerpts remain withheld; a controlled
missing-import cause preserves the `--lib-path` / `SEAGLASS_LIB_PATH` hint,
including for file and stdin conversion. A `--lib-path` or
`SEAGLASS_LIB_PATH` entry that is not a directory fails before the load (exit 3),
naming the variable and the entry; empty `SEAGLASS_LIB_PATH` segments from a stray
`:` are skipped. Within those paths the
first directory that holds the module wins: `--lib-path` directories are searched
in the order given and come before `SEAGLASS_LIB_PATH` entries (a module in the
first `--lib-path` directory beats a copy in the environment).

### Catalog and execution ownership

The Add transformation picker lists the built-in transformations registered in
the shared native/WASM expression registry. Its parameter form comes from the
same registry metadata. A column selector appears only for column-scoped
transforms; dataset-scoped transforms such as `Filter`, `Sort`, `Deduplicate`,
`SqlQuery`, `Join`, and `ComputedColumn` configure their inputs in the parameter
form instead. `Sum`, `Count`, `Average`, `Min`, and `Max` still require a source
column selection. Without `group_by`, each broadcasts its aggregate across all
input rows; with `group_by`, each broadcasts its partition aggregate within
each group. `validate` parses `group_by` with the shared column-list parser and
`Count`'s `count_nulls` as a boolean, so a malformed list or a value other than
`true`/`false` fails before any row is read (exit 3). Neither reduces the number of rows. `group_by` is a column list,
written as a JSON array (`["dept","team"]`, the only form that can name a column
containing a comma) or as comma-separated names (`dept, team`, what the
multi-column selector writes). A grouping column may appear only once. The result column is `alias` when given, otherwise
`<column>_sum`, `count`, `<column>_avg`, `<column>_min`, or `<column>_max`. The
result name must not already exist in the input; an aggregate that would
overwrite a source column fails instead of replacing it.
Required parameters must be supplied before Add succeeds; joins additionally
need their input nodes connected in the pipeline.

Startup fails with the missing name if a canonical shared built-in was not
registered. Native may include additional plugins; WASM defaults must match
the canonical built-in names exactly.

For `ComputedColumn`, the required `output_column` parameter also names the
created output column (no separate source-column selector is needed). If that
name is a column the node's input already has, the step replaces it (Polars
`with_column` semantics) and the original values are gone — choose a new name to
add a column beside it. An empty `output_column` is refused (exit 3), because an
empty alias would keep the expression's own name and add nothing.

Both key lists must name columns of the same type (two numeric keys are
upcast when the wider type holds every value, so `Int32` joins `Int64` and `Float32`
joins `Float64`, but `Int64` does not join `Float64`). Every mismatch fails before the
join runs with
`Invalid parameter value 'name' for right_on: join key 'id' holds i64 in the
node input but 'name' holds str in the join source; both keys need the same
type, so convert one of them first with ToString, ToInt, or ToFloat`.

`Join` must be the only enabled transformation on its node (`Node 'left' has a
Join transformation mixed with 1 other transform(s). Join must be the only
transformation on a node.`), so filter or compute the rows it joins in an
earlier node. `seaglass-cli validate` and the run both refuse that shape, a
`Join` without `join_source`, a `join_source` that names a node the pipeline does
not have, and a `ConditionalSplit` that is not the final enabled transformation,
with exit 3 — for JSON and `.sg` pipelines too, not only for authored Nickel.
`join_source` is read only by an enabled `Join`, so a node that sets it without
one runs on its `input_source` alone; `seaglass-cli` and `seaglass-run` warn
that the join source is unused. `Join` takes `join_type` (`inner` when absent, or `left`, `right`, `full`,
`cross`; the executor ignores ASCII case and also reads `outer` and `full_outer`
as `full`) and requires the node's `join_source` plus both key lists as JSON
arrays (`left_on` selects columns from the node input, `right_on` from the join
source); each list names distinct columns (`left_on = ["id", "id"]` fails the load
with `Join parameter 'left_on': join key 'id' is listed more than once; name it
once`), the two lists must hold the same number of columns, and a non-cross join
needs at least one key (`left_on has 1 keys but right_on has 2 keys — they must
match`, `at least one join key column is required (use join_type = "cross" for a
cartesian product)`). A bare `right_on = "id"` is rejected, and an unknown type fails with
`Invalid parameter value 'bogus' for join_type: Must be one of: inner, left,
right, full, cross`. A `cross` join pairs every row of the node input with
every row of the join source and needs no keys (keys it is given are ignored);
it suffixes the join source's key column like any other non-key column. The
standalone `contracts Join` helper marks both keys optional, because a record
contract cannot require them only for non-cross joins; the pipeline contract and
`validate` still refuse a non-cross join without keys (`Join
transformations[0].params.left_on is required unless join_type is cross`),
while a cross join passes all three. Non-key columns that share a
name get `params.suffix` (default `_right`), and a suffix that would collide
with an existing column fails the join before it runs rather than overwriting
it: `Invalid parameter value '_right' for suffix: the join source's column
'name' becomes 'name_right', which the node input already has; choose a
different suffix`.

Every join type returns the same column layout: the node input's columns first,
with each key under its `left_on` name, then the join source's non-key columns
(duplicates carrying the suffix). A right join keeps every join-source row in
the join source's order, and a row with no match in the node input keeps its
key, with the node input's columns null. A full join keeps every row of both
inputs the same way: a row from only one side takes its key from that side and
leaves the other side's columns null. Null keys never match.

`SqlQuery` runs through the SQL engine with the node input registered as the
table named by `params.table_name` (default `input`). `table_name` must be
non-empty, and it must not name a table that `additional_tables` also maps: the
mapping registers after the node input and would silently replace it, so
`validate` refuses both with exit 3 (`SqlQuery parameter 'table_name': must not
be empty`, and `... 'SRC' is also mapped in additional_tables; the mapping
replaces the node input table`). `params.additional_tables`
is a JSON map from SQL table names to pipeline node IDs, so a query can join
another node's output; every value must name a node in the pipeline, and
`validate` and the run refuse `{"extra": "missing"}` with `SqlQuery
additional_tables table 'extra' maps to missing node 'missing'` (exit 3) instead
of failing when the query runs. Result columns drop a table qualifier when the
unqualified names stay unique (`i.name` becomes `name`, as in PostgreSQL and
DuckDB; the SQL engine itself names a `t.col` select item `col`); qualified
names are kept when stripping would collide (`SELECT a.id, b.id`), because a
result cannot hold two columns of one name. An alias always wins.

A relation alias prefixes every column of that relation (`i.id`), and an
unqualified name resolves to the one aliased relation that has it:
`SELECT id FROM input AS i` and `SELECT name, z FROM input i JOIN other o ON i.id = o.id`
work in the select list, `WHERE`, `GROUP BY`, `HAVING`, `QUALIFY`, and `ORDER BY`,
and `ORDER BY`/`HAVING` still prefer a select alias of the same name. A name that
two aliased relations share (`id` in that join) stays ambiguous and fails with
`unable to find column "id"`; qualify it. `SELECT *` (and `o.*`) publishes
bare names the same way (`id`, `name`), keeping `i.id`/`o.id` only where two
relations share a name. A table name qualifies its own columns like an alias
(`SELECT input.id FROM input`, `FROM input JOIN extra ON input.id = extra.id`),
except in a table joined to itself; alias the relations there. An `ON`
condition resolves unqualified names the same way (`FROM input i JOIN lookup l
ON id = oid`).
`JOIN ... USING (id)` works with or without aliases and shows the key once; a later join may use the merged key (`JOIN c ON k = c.k`), while naming that key by its original relation (`b.k`) is not supported because the per-side key columns are merged and dropped. A non-key name both relations carry appears from each side (a frame cannot hold duplicate names, so this engine keeps the relations' internal qualified names such as `a.k2`/`b.k2` when they differ, and suffixes the right copy `_right` when both would be bare; DuckDB repeats the bare name), and all column orders follow SQL: the left relation's columns first, then the right relation's non-key columns. `RIGHT JOIN` returns the same layout, with the left relation's duplicate-named columns sourced from the left relation and an unmatched right row leaving them NULL. `JOIN ... USING (id)` works with or without aliases and shows the key once, as
`id`; `i.id` and `o.id` also name that key where they always equal it: both sides of an inner join, the left side of a `LEFT` join, the right side of a `RIGHT` join. The other side of an outer join (and either side of a `FULL` join) can be NULL where the key is not, so refer to the key as `id` there.
An `ON` key that names no column on either side fails with `JOIN ON equality
must compare keys from opposite relations: ...`.
With `DISTINCT`, an `ORDER BY` column must be in the select list (an
alias or ordinal of a selected item counts); an unpublished column is refused
with `ORDER BY column 'id' is not in the DISTINCT select list` instead of ordering
the deduplicated rows by a hidden column.

`io.excel_sheet_name`, `io.parquet_options`, and a non-default `io.delimiter` only
reach a load or save of their own format; setting one beside other formats runs as if
it were absent and logs `io.excel_sheet_name is ignored because neither the input nor
the output format is Excel` (the same shape for `parquet_options` and `delimiter`).
`io.delimiter` is one character or one of the names the CSV loader reads — `comma`,
`semicolon`, `tab`, `pipe`, and the two-character `\t` — in both the JSON loader and
the Nickel contract, which normalizes a name to its character; a converted `.ncl`
therefore loads when the JSON source spelled a name.

A JSON input's `json_row_pointer` and `json_column_paths` are a pair, and an XML
input's `xml_row_path` and `xml_column_paths` are another: giving one without the
other, or either beside a different `input_format`, is refused by `validate` (exit 3)
with `JSON row pointer and column paths must be supplied together` or `... apply only
to a JSON input format`. The pair is also required before the file is read, so a run
never discovers it late. `validate` also checks the selector syntax, because it is
static: a JSON column path without a leading `/`, a `~` escape other than `~0`/`~1`, an
empty column map, a relative XML `xml_row_path` (it must be `/root/.../row`), or XML
column entries that contain `/`/`:` or repeat one element all exit 3 with
`JSON mapping: ...` or `XML mapping: ...` instead of failing at the first read.

`Export`, `ConditionalSplit`, `RenameColumn`, `RemoveColumn`, and
`ReorderColumns` are **executor-managed**, not shared-registry expressions:
they operate on whole datasets, multiple outputs, or external I/O.
Column-management controls are separate from the shared-registry Add picker.
`ValueMap` and `Mapping` are **external**: the mapping integration registers
them separately and they do not belong to the default built-in picker.
`Export` and the three column-management operations placed in a pipeline node
execute at their configured positions among that node's other transformations,
rather than being ignored. An `Export` before a rename writes the original
column names; a later node result contains the renamed columns. `RemoveColumn`
takes `columns` and `ReorderColumns` takes `column_order`, each a JSON array
(`["notes", "score"]`) or a comma-separated list (`notes, score`) of column
names, the same forms `Sort`, `Deduplicate`, and `Aggregate` accept. Both act on
the whole dataset, so their `column` field is a blank or `*` placeholder; a
non-blank `column` is ignored, and `RenameColumn` still needs the column it
renames. A comma
list skips empty entries, so `a,,b` and a trailing `a,` read as `a, b` and `a`,
while the JSON-array form refuses an empty name (`column names must not be
empty`); a list that names no column at all (`","`, `"[]"`, or `""`) fails with
`must specify at least one column`. The list must name at least one column (`validate` reports `RemoveColumn parameter
'columns': must list at least one column`, exit 3), because an empty list would
remove or reorder nothing and read as a successful step. Every
listed name must exist when the step runs: a misspelled name fails the run with
`RemoveColumn: column 'scroe' does not exist; columns: id, score` (a repeated
name is removed once), so a typo cannot leave a column such as `ssn` in the
output. `RenameColumn` likewise fails with `Column 'notes' does not exist`.

`ReorderColumns` moves the listed columns to the front in the order given and
keeps every unlisted column after them in its previous order, so
`column_order = "extra,id"` turns `id, amount, s, extra` into
`extra, id, amount, s`; it never drops a column (use `RemoveColumn` for that),
and a repeated name is used once.

A `Join`'s `suffix` (default `_right`) must not be empty: it is appended to a
join-source column whose name the node input already has, so an empty suffix
would leave two columns with one name. `validate` reports
`Join parameter 'suffix': must not be empty; ...` (exit 3) and the executor
refuses it too.

`ConditionalSplit` takes `condition` (`params.where_clause`, which
`T.conditional_split` writes, is accepted as an alias and used only when
`condition` is absent; setting both fails the load with `ConditionalSplit
parameter 'where_clause': cannot be combined with 'condition'; set only one of
them`; a top-level `where_clause` is not read) and must be the
final enabled transformation in its node. Rows that
satisfy the condition flow to the node's normal output; the remaining rows leave
through the node's unmatched output, which a later node consumes with
`input_source = "<split_node_id>:unmatched"`. The split node and its unmatched
consumer are separate nodes, so a pipeline that only needs the matched rows can
stop at the split. Rows whose condition is null go to the unmatched output. A
malformed condition is refused when the pipeline loads with
`ConditionalSplit parameter 'condition': Syntax error: …` (exit 3), and a split
with no condition fails at load with
`ConditionalSplit parameter 'condition': is required (params.condition, or
params.where_clause from T.conditional_split)` (exit 3). `label_matched` and
`label_unmatched` are display-only labels for the two outputs (defaults
`matched` and `unmatched`); the web flow canvas shows them on the split edges.

A JSON or `.sg` pipeline that Seaglass itself writes (a `convert` output, a
`--save-sg` document) spells `input_source` in the tagged form — `"Original"`,
`"File"`, `{"Node": "a"}`, `{"NodeUnmatched": "a"}` — while hand-written pipelines
use the strings above. Both load: the string form reads as the keyword, so a node
literally named `original`, `file`, or `x:unmatched` round-trips only through the
tagged form, which is why the writer emits it. Only `original`/`Original` and
`file`/`File` are keywords: any other string, including `ORIGINAL` or `FILE`, is a node
id and fails with `Input node not found: ORIGINAL` when no node carries it.

A `"<node_id>:unmatched"` input exists only when that node runs an enabled
`ConditionalSplit`; `validate` and the run refuse any other pairing with
`Node 'n1' reads the unmatched output of node 'n0', which has no enabled
ConditionalSplit` (exit 3) instead of failing during execution.

A node that reads another node (`input_source = "<node_id>"` or
`"<node_id>:unmatched"`) must do something with the rows: give it a
transformation or a validation, or, when it only marks where the pipeline's rows
end, declare `role = "Sink"`. Without either it is a legacy compatibility node,
and `validate` and the run both stop at preflight with `node ... with role
Compatibility cannot accept upstream rows; it has no transformations or
validations, so give it one, or declare role = "Sink"` (exit 3; the run reports
it as `Pipeline validation failed: Node dependency error: node role preflight
failed: ...`, before any data is read). A node without transformations that reads
`original` is a source and needs no role.

A declared `role` is one of `Source`, `Transform`, `Sink`, `Compatibility`, or `Unknown`, and
it must match the node's own semantics: a node reading `original` with no transformations is
`Source`, a node with a transformation is `Transform`, and a node that only ends the rows is
`Sink`. A mismatch fails `validate` and the run with exit 3, naming both sides — `node 'a'
declares role Sink but has Transform semantics`, `node 'b' declares role Transform but has
Compatibility semantics` — and a lower-case or unknown spelling fails to load with
``unknown variant `sink`, expected one of `Source`, `Transform`, `Sink`, `Compatibility`,
`Unknown` ``.

`Export` requires `output_path` and a non-empty `column` (`column = "*"`; an
empty `column` breaks the pipeline contract). Its `format` defaults to `csv`,
and CSV output additionally requires `csv_delimiter`: an `Export` with neither
`format` nor `csv_delimiter` fails with `CSV delimiter parameter is required
for CSV exports`. `csv_delimiter` is `comma`, `semicolon`, `tab`, or `pipe` in
any letter case, or one literal single-byte character other than a quote or a
line break (a longer or multi-byte value is rejected); `validate` and
`--validate-contracts` report a missing or rejected delimiter before the run.
`csv_delimiter` applies only to `format = "csv"`: beside another format it
changes nothing and the CLI warns `Export on node '<id>' sets csv_delimiter, which
only applies to format = "csv" (the format is 'json')`.
`format` is `csv` (the default), `json`, `parquet`, `arrow`, or `excel`; `xlsx`
and `xls` are accepted as `excel`, the names `io.output_format` also uses for
it, and `ipc`/`feather` are accepted as `arrow`. An `excel` export writes a real
`.xlsx` workbook, or BIFF8 when `output_path` ends in `.xls`, the same as the
pipeline's own Excel sink. An `arrow` export writes an uncompressed Arrow IPC
file on native builds; the web build has no IPC codec support and refuses it.
`xml` parses as a pipeline format but `Export` cannot write it: `validate`
refuses it with `Export does not write XML; set the pipeline's io.output_format
instead`.

`output_path` must name a file: a trailing separator (`sub/`) is
refused with `Export transformation rejected output_path authority: output path
must name a file, not a directory 'sub/'` (missing parents are a separate
execution-time refusal). An `Export` refuses to replace an existing file unless
`overwrite = "true"`, reporting `existing output requires explicit overwrite
policy; pass overwrite=true to replace it`. `overwrite` is the string `"true"`
or `"false"`; any other value fails the load with `Export parameter 'overwrite':
must be 'true' or 'false', got 'maybe'`.

`Export` also takes the native sink's guardrails: `max_rows`, `max_columns`,
`max_schema_fields`, and `max_estimated_bytes` (non-negative integers; the
defaults are 1,000,000 rows, 1,024 columns, 1,024 schema fields, and the sink's
byte budget). Exceeding one stops the run with `output has 10 rows, limit 5 rows` before
either file is replaced, and a value that is not an integer fails validation with
`Export parameter 'max_rows': must be a non-negative integer, got 'abc'` (exit 3);
a raw executor call that skips validation reports the same failure as
`Export transformation has invalid 'max_rows' value 'abc'; expected a
non-negative integer`. These are executor-managed
parameters: an unknown key is reported by `--validate-contracts` and warned
about on a plain run, so a `max_output_rows` typo no longer silently drops the
limit.
An `Export` may also name the pipeline's own output file, on the node the primary
sink writes (an export node is a sink and cannot feed another node). The export
publishes the file while the node's transformations run, and the primary sink then
writes the same path, replacing the exported copy without needing `--overwrite`;
`seaglass-cli` warns ``Export on node 'n1' writes to the pipeline output file
'o.csv', which the primary sink writes after the export; the exported copy is
replaced``. A file that already existed before the run still stops it: the export
refuses it (`pass overwrite=true to replace it`) unless its own `overwrite = "true"`
asks for the replacement, and `--overwrite` alone does not. The grant is a
`seaglass-cli` shell decision: `seaglass-run` keeps its own authority, so the same
pipeline needs its `--overwrite`.

An `Export` may name one of the pipeline's own input files. The run warns
`Export on node 'n1' writes to the pipeline input file 'in.csv', which this run
already read; the export replaces it`: the rows load first, and with
`overwrite = "true"` the export then replaces the source file (the default
refuses the existing file). Use a distinct path unless replacing the input is
the intent.

Two enabled exports may name the same path. The later one replaces the file the
earlier one wrote, and `seaglass-cli` warns with both node IDs (`Export on node
'n2' writes the same path 'side.csv' as node 'n1'; the later export replaces the
earlier file`).

An `Export` publishes its file while the node's transformations run, before the
node's validations and before the primary sink. A run that later fails — a
`fail`/`strict` rule, the primary sink's `--max-output-rows`, or a write error —
leaves the exported file in place, and `seaglass-cli` warns
``node 'n1' exports to 'side.csv' before its fail rule 'r' runs, so a run that
stops on that rule still publishes the file`` when the node has both. Bound the
file with `Export`'s own `max_rows` if its size matters.

An enabled `Export` publishes one file per run, so a pipeline that has one does
not use source-bounded streaming: with an explicit `--enable-streaming` the run
stops before any file is written with `Transformation 'Export' is not compatible
with streaming mode` (drop the flag, or the `Export`), and auto-streaming
downgrades to in-memory execution instead. Streaming each chunk would otherwise
publish a partial file and then refuse the file its own run had just written. A failed export leaves the existing
file and the pipeline's own primary output untouched. The file extension does
not choose the format: an `Export` without `format` writes CSV even to
`side.json`, so `seaglass-cli` warns `Export on node 'n1' writes csv data to the
'.json' file 'side.json', which names json; set its format parameter or rename
the file` when `format` and a recognized extension disagree.

Nickel-authored pipelines must use string values in each transformation's
`params` record, including numeric-looking values such as `days = "30"`.
`PipelineStrict` rejects numeric `params` because the runtime's
`Transformation.params` is a string map. Transformation helpers may take Nickel
numbers as arguments but encode their runtime parameters as strings. Strict
`execution.batch_size_rows`, `memory_limit_mb`, and `timeout_secs` are positive
u32 values; `validation.max_errors_count` and `max_warnings_count` are
nonnegative u32 values. `validation.rejected_output` is a non-blank path, and
`validation.on_failure` is `keep` or `split` (the snake_case wire values the JSON
loader uses; see [validations.md](validations.md) for the rejected-rows output). Metadata `created_at` is RFC3339-like when set, `name` is
nonblank when nonempty, and every `tags` entry is nonblank. The JSON and Preserves
loaders enforce the same execution bounds and log-level values (a `memory_limit_mb`, `timeout_secs`, or
`batch_size_rows` of 0 and a `log_level` outside `trace`, `debug`, `info`, `warn`,
and `error` fail the load), so a compatibility document cannot carry a value the
Nickel contract refuses.

A UTF-8 BOM at the start of a `.json`, `.ncl`, or Preserves text `.pr` pipeline file is ignored.

The `PipelineStrict` contract also rejects unknown fields, so a misspelled key in an authored Nickel pipeline (`transformation`, `enable`, `pipline`) is an error. The JSON compatibility loader is looser: it rejects an unknown field inside `io` and a transformation that lacks a required field, but it ignores unknown keys on the pipeline, on each node, and on each transformation, so older documents keep loading. A node whose `transformations` key is misspelled therefore loads with no transformations, a misspelled top-level `pipeline` loads with no nodes (the run then warns `the pipeline has no nodes, so the output is a copy of the input` and publishes the input unchanged), and a transformation with `"enable": false` still runs. For a `.json` pipeline file, `seaglass-cli` logs and `seaglass-run` prints one warning that names every ignored key by its path, for example `pipeline file 'p.json' has keys the JSON loader ignores, so they change nothing: pipline, pipeline.0.transformation, pipeline.0.transformations.0.enable; check their spelling`, and `seaglass-cli validate` prints it as `[WARN]` (exit 0). A file written by `convert` has no ignored keys. `convert` converts a JSON file or stdin, and warns about ignored keys in either; a stdin warning labels the source `<stdin>`. Check the output of a hand-written JSON pipeline, or author it in Nickel and `convert` it. Keys inside `params` are not ignored keys of the loader, so a misspelled parameter (`colums` for `Deduplicate`'s `columns`) used to run with the parameter's default; `seaglass-cli` and `seaglass-run` now warn `transformation parameters break their contracts, and this run does not check them: [n1] Deduplicate.colums: unknown parameter 'colums'. ...`, and `seaglass-cli validate` or `--validate-contracts` refuse such a pipeline (authored Nickel refuses it when it loads).

In a `.json` pipeline, scalar `params` values load as their text form, so
`"nulls_last": true` and `"limit": 5` reach the executor as `"true"` and `"5"`;
an array or object value is refused with a hint to write it as a JSON string,
which is the form the executor reads (`"columns": "[\"a\",\"b\"]"`). Authored
Nickel is unchanged: `PipelineStrict` still rejects numeric `params`.

The pipeline's `execution` block is stored with the pipeline but not applied by `seaglass-cli` or `seaglass-run`: `parallel`, `cache_enabled`, `memory_limit_mb`, `timeout_secs`, `batch_size_rows`, `log_level`, `enable_type_inference`, and `validate_input`/`validate_output` change nothing at run time; the last two have no defined behavior at all, so no option replaces them (a pipeline with `memory_limit_mb = 1` runs an input that needs 10 MB, and `timeout_secs = 1` does not stop a three-second run). `seaglass-cli` logs one warning that names each of them that differs from its default, with the option that does the job (for `validate_input`/`validate_output` the note says that no option applies and no defined behavior reads them); `seaglass-run` installs no log subscriber and stays silent. The run options carry the controls: `--enable-parallel`, `--enable-cache`, `--enable-memory-budget` with `--memory-budget-mb`, `--enable-type-inference`, and `-v` / `RUST_LOG`; there is no run timeout. The `validation` block is applied: `enabled = false` skips every validation, `max_errors_count` caps the recorded violations, and `stop_on_error = true` fails the run (exit 4, no output) when a validation reports an error.

The JSON and `.sg` loaders read the cache toggle as `execution.cache_enabled`, the same name Nickel and this document use; the former JSON-only spelling `materialized_results_enabled` is still accepted as an alias so older files keep loading.

`--enable-memory-budget --memory-budget-mb <N>` bounds the largest frame a run
materializes: exceeding it fails before the sink publishes (`Memory budget exceeded:
requested 1709018 bytes, limit 1048576 bytes`, exit 4, with `Increase the memory budget
with --memory-budget-mb`). A streamed run applies the same budget to each chunk, so a
1 MB budget that fails in memory succeeds with `--enable-streaming
--streaming-chunk-size 2000` over the same input. `--track-memory` prints the per-stage
memory report after a successful run.


A transformation's `validate` block (`validate = { pattern = "^[A-Z]+$", message = "..." }`) is likewise stored but not applied: preflight checks that `pattern` compiles, and nothing checks the transformation's output against it. `seaglass-cli` warns ``transformation `validate` blocks are stored but not applied: UpperCase on node 'n1' (pattern '^[A-Z]+$'; use a rule such as V.matches "name" "^[A-Z]+$" "...")``. Check outputs with node validation rules in a later node, which read the transformed column.

Authored `state_machine.node_traces[].transitions[]` cache
`input_hash`/`output_hash` numbers retain full-range u64 values when evaluated
as JSON; these hashes are not subject to the u32 configuration limits above.

## Transformation Ordering with Index

Enabled transformations within a node execute in stable ascending `index` order.
An omitted `index` defaults to `0` in a Nickel-authored pipeline. Equal indices
retain their authored order, so file position still matters for ties.
A JSON pipeline names this field `order`, and every transformation and validation
there must have one (the load fails with ``missing field `order` `` otherwise); an
`index` key in a JSON pipeline is ignored and named in the ignored-key warning above.

A JSON pipeline spells `output_mode` with the lowercase variants `replace`, `newcolumn`,
and `customcolumn`: a bare string (`"output_mode": "newcolumn"`), the unit record
(`{"newcolumn": null}`), or a named record (`{"customcolumn": "upper_name"}`). The name
belongs to `customcolumn`; `{"newcolumn": "upper_name"}` fails to load with
``invalid type: string "upper_name", expected unit`` and `"NewColumn"` with
``unknown variant `NewColumn`, expected one of `replace`, `newcolumn`, `customcolumn` ``.

### Index Feature

```nickel
# Transformations execute in ascending index order; ties retain authored order.

{ "type" = "Trim", column = "email", index = 10 },  # Executes second

{ "type" = "LowerCase", column = "email", index = 20 },  # Executes third

# This appears last in the file but executes first due to its lower index.
{ "type" = "NormalizeWhitespace", column = "address", index = 5 },  # Executes before all others
```

### Benefits

- **Logical Organization**: Group related transformations together in the file
- **Explicit Ordering**: Execution order is always clear from index values
- **Easy Reordering**: Change execution order by changing index values
- **Stable Ties**: File position determines the order of equal indices

### Index Rules

1. **Optional**: An omitted `index` defaults to `0` in Nickel-authored pipelines
2. **Execution Order**: Enabled transformations execute in ascending index order
3. **Same Index**: Transformations with identical index values retain their authored order
4. **Disabled**: Disabled transformations are skipped regardless of index
5. **ConditionalSplit**: In a strict pipeline it must be the final enabled
   transformation in effective `(index, authored position)` order; its branch
   selection runs after the node's ordinary transformations

### Example: Grouping by Purpose

```nickel
# Group 1: Data Cleaning (index 100-199)
{ "type" = "Trim", column = "first_name", description = "Clean whitespace", index = 100 },

{ "type" = "Trim", column = "last_name", index = 101 },

# Group 2: Standardization (index 200-299)
{
  "type" = "Capitalize",
  column = "first_name",
  description = "Standardize names",
  index = 200,
},

{ "type" = "LowerCase", column = "email", index = 201 },

# Group 3: Business Logic (index 300+)
{
  "type" = "ConditionalReplace",
  column = "customer_tier",
  description = "Flag adults",
  index = 300,
  params = { condition = "age >= 18", if_true = "adult", if_false = "minor" },
},
```

## WHERE Clause Support

SQL-like predicates (`AND`, `OR`, `NOT`, `IN [...]`, `LIKE`, `MATCHES`, `IS NULL`, parentheses) appear in four places, each under its own field name:

| Where | Field | Effect |
| --- | --- | --- |
| `Filter` | top-level `where_clause` | Keeps the rows for which the predicate holds |
| `ConditionalReplace`, `ConditionalTransform`, `ConditionalCast`, `ConditionalNull` | `params.condition` | Changes only the rows for which the predicate holds |
| `ConditionalSplit` | `params.condition` (`params.where_clause` is accepted) | Routes rows to the matched and unmatched outputs |
| Validation rule | `expression` | Every row must satisfy it |

A predicate nested deeper than 128 levels fails to translate with `Expression
exceeds maximum nesting depth of 128` — a 200-clause `AND` chain reaches it, since
`AND` nests to the left. Only `Filter` reads a top-level `where_clause`. An authored Nickel pipeline that gives any other enabled transformation a non-blank one is refused at load with `... has a top-level where_clause, which only Filter reads`. The JSON and `.sg` compatibility loaders still accept it and ignore it, so the transformation runs on every row (a `Replace` with `where_clause = "age > 18"` also replaced the row whose `age` is 10); both binaries log `Replace on node 'a' sets a top-level where_clause ('age > 18') that only Filter reads; use params.condition for a Conditional* step or filter the rows in an earlier node`, and `ConditionalTransform`/`ConditionalReplace` change only some rows. A validation's own `where_clause` is different: it scopes the rows that rule checks (a `GROUP BY` rule refuses one), as the [validations guide](validations.md#conditional-rules) describes.

### WHERE Clause Syntax

```sql
-- Simple predicate
age >= 18 AND status = 'active'

-- Complex predicate with OR and parentheses
(age >= 21 AND country = 'US') OR (age >= 18 AND country IN ['CA', 'UK'])

-- Pattern matching: the whole value must match, so put `.*` around a fragment
email MATCHES '.*@gmail[.]com' AND created_date > '2023-01-01'

-- Multiple conditions
score >= 80 AND score <= 100 AND grade != 'F' AND (status = 'active' OR override = true)

-- Using NOT
NOT status = 'blocked'
age >= 18 AND NOT (country IN ['restricted1', 'restricted2'])
NOT email MATCHES '.*@spam[.]com' AND verified = true
```

### Supported Features
- **Logical Operators**: AND, OR
- **Comparison Operators**: =, ==, !=, <>, <, >, <=, >=
- **Pattern Matching**: MATCHES with regex patterns, matched against the whole value.
  The pattern is compiled when the predicate is validated, so an invalid regex
  (`g MATCHES '('`) fails the load with `Invalid condition expression: Syntax
  error: Invalid regex pattern: ...` (exit 3) instead of during row evaluation
- **IN Operator**: column IN ['value1', 'value2', ...]
- **Parentheses**: For grouping conditions
- **Case Insensitive**: AND/OR operators are case-insensitive
- **Literal types**: a quoted value is text. Compare a number column with an
  unquoted number (`amount > 6`; `amount > '6'` fails with `cannot compare string
  with numeric type`), and a date or datetime column with a typed literal
  (`day >= DATE '2024-01-15'`, `at >= TIMESTAMP '2024-01-15 10:00:00'`; a quoted
  `'2024-01-15'` fails with `cannot compare 'date/datetime/time' to a string
  value`). A column the CSV reader loaded as text, such as an ISO date before
  `ToDate`, compares with quoted text, so `created_date > '2023-01-01'` above
  compares the text form. `seaglass-cli` adds a `Hint:` line to both failures.

### Operator Precedence
- Parentheses have the highest precedence
- AND has higher precedence than OR
- Use parentheses to explicitly control evaluation order

Example showing precedence:
```sql
-- This evaluates as: (age > 18 AND status = 'active') OR vip = true
age > 18 AND status = 'active' OR vip = true

-- Use parentheses to change the order:
age > 18 AND (status = 'active' OR vip = true)
```

### Supported Operators
- **Comparison**: =, !=, <, >, <=, >=
- **Logical**: AND, OR, NOT
- **Special**: IN, MATCHES
- **Precedence**: NOT (highest) > AND > OR (lowest)
- **Parentheses**: Use to override default precedence

## Transformation Categories

`seaglass-cli validate` parses every enabled transformation's structured
parameters with the same parsers the executor uses, so a malformed
`aggregations`, `additional_tables`, `left_on`/`right_on` (a JSON array is
required, unlike the comma-separated lists `Sort` and `Deduplicate` accept), an
unknown `Export` `format`, a blank `RenameColumn` `new_name`, or a broken
`ConditionalSplit` `condition` fails before any data is read. The same holds for
every SQL-bearing parameter: the `condition` of `ConditionalReplace`,
`ConditionalNull`, `ConditionalCast`, and `ConditionalTransform`, the
`expression` of `ComputedColumn` and `ValueMapExpr`, and `ConditionalTransform`'s
`transform_params` (a JSON object of string values) and inner `transformation`
name. The inner transformation's own parameters are validated too, so a bad
`Round.decimals` inside `ConditionalTransform` fails before execution.

`seaglass-cli validate` and `--dry-run` also read the input's column names (a
single headed CSV without repeated names, or a single Parquet file) and follow
them through the pipeline: renames, removals, computed columns, SQL query
results, splits (both branches), and joins (both sides). A step that reads a
column it will not have is refused with exit 3:

```text
Pipeline validation failed: node 'b' transformation 1 reads column 'name', which is not among its columns at that step (id, nm)
```

The check is exact, not exhaustive: it stops at a step it cannot model (a SQL
query with `additional_tables`, an unparseable condition), it ignores column
types, so `UpperCase` on an integer column still fails only at run time, and it
does not run for JSON, Excel, or XML inputs or for several input files.
`validate` also warns when an enabled validation rule names a column the input
lacks, because such a rule cannot run and the default `warn` mode lets the run
succeed. A normal run does not perform this check; it fails at execution
(exit 4).

A `SqlQuery` body must be a `SELECT`, a `VALUES` list, or a supported set
operation: `(SELECT 1)` (a parenthesized query body) fails validation with `only SELECT, VALUES, and
UNION/INTERSECT/EXCEPT queries are supported` (exit 3). A scalar query without `FROM`, such as `SELECT 1 AS value`,
is valid and produces one row rather than repeating once per input row.
`SqlQuery` validation checks statement syntax and unsupported clauses; table
resolution and expression translation happen when the node executes.

Scalar expression parameters are translated at load, not only parsed: translation is what
execution does, so its guards run before any row is read. `ComputedColumn` with
`expression = "NOPE(n)"` fails `validate` and the run with `Unknown function:
NOPE` (exit 3), an invalid `MATCHES` pattern fails with `Invalid regex pattern:
...`, and `expression = "n / 0"` fails with `Division by zero: / divides by the
literal 0`. Clock functions still translate (`now()`, `current_date()`).

`validate` also runs the node-role preflight, so a declared role that
contradicts the node's transformations (for example `role = "Sink"` on a node
with an `UpperCase`, or a `ConditionalSplit` sink without an `Export`) fails
validation with exit 3 and the same message the run reports, instead of
`[OK]` followed by a failed run.

`validate` checks the whole pipeline, not just its parameters: the loader also
requires every file in `io.input_files` to exist, so validating a configuration
before its data arrives exits 2 with `Input file not found: '<path>'` (an
invalid configuration exits 3, and `[OK] Pipeline validation successful` exits
0). Pass an existing placeholder file when only the configuration matters:
`--dry-run` loads the same input list, so it also exits 2 with
`Input file not found: '<path>'` and does not replace the placeholder.

The snippets in this section are entries of a node's `transformations` list, so
they go inside a pipeline such as

```nickel
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [{
    id = "n1",
    name = "Transform",
    input_source = "original",
    transformations = [
      # the snippets below
    ],
  }],
}
```

Nickel is the authored pipeline format (`seaglass-cli convert` writes `.json`,
`.sg`, and `.pr` from it); a `.toml` pipeline is not loaded. `"type"` names the
transformation, `column` its source column, and `params` its parameters.
`description`, `enabled`, `index`, `where_clause`, `validate`, and `output_mode`
are optional, and so is `params` when every parameter of the transformation is
optional: `{ "type" = "Count", column = "id" }` counts every row, and
`Sum`/`Average`/`Min`/`Max` broadcast over the whole input the same way. Dataset-scoped transformations (`Filter`, `Sort`, `Deduplicate`,
`SqlQuery`, `Join`, `ComputedColumn`) take their inputs from `params` or their
own field and need no `column`.

### Row-Based Transformations

#### Filter
Filters rows based on a condition, keeping only rows that match the specified criteria.
The predicate comes from the transformation's top-level `where_clause`, or from
`params.where_clause` / `params.condition` for older documents. Setting more than
one of those sources fails validation and the run instead of silently preferring the
top-level field; `params.condition` and `params.where_clause` are likewise mutually
exclusive. a `Filter` with
none of them fails with `node 'a' enabled Filter at transformations[0] has no
predicate; set its where_clause, params.where_clause, or params.condition`
(exit 3 from `validate` and from the run).

```nickel
{ "type" = "Filter", where_clause = "age >= 18" },

# Example conditions:
# "status == 'active'"
# "price > 100 AND quantity > 0"
# "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$'"
# "category IN ['electronics', 'books']"
# "name IS NOT NULL"
# "date >= '2024-01-01'"
```

In Nickel-authored pipelines, use `T.filter "age >= 18"`; the predicate is
the only argument. Invalid predicates fail execution without writing output.

#### Aggregate
Groups rows and computes named summary columns. The Nickel helper takes only
grouping columns and aggregation specifications; no dummy column argument:

```nickel
T.aggregate ["Category"] [
  { column = "Quantity", function = "sum", alias = "total_quantity" },
  { column = "*", function = "count", alias = "row_count" },
]
```
The aggregation list must contain at least one specification. An empty
`T.aggregate [] []` fails at runtime without publishing output; an empty
grouping list with non-empty aggregations computes table-wide summaries. A
grouping column may appear only once: `group_by = ["g", "g"]` fails the load with
`Aggregate parameter 'group_by': grouping column 'g' is listed more than once; name
it once` (Polars refused it only when the frame was collected). Each
`alias` must be unique and must not repeat a grouping column: `validate` and the
run refuse it with `alias 'v' repeats a column the result already has; choose a
unique alias` (exit 3), instead of Polars failing the collect with `duplicate
output name` or `column with name 'g' has more than one occurrence`.

A JSON pipeline passes the same list as one JSON string in `params.aggregations`, because
every `params` value is a scalar: `"aggregations": "[{\"column\":\"amount\",\"function\":\"sum\",\"alias\":\"total_quantity\"}]"`
(an array value fails to load with `invalid type: sequence, expected a scalar parameter
value`), with `params.group_by` naming the grouping columns. Unlike `Sum`/`Count`/
`Average`/`Min`/`Max`, which broadcast over the rows they keep, `Aggregate` reduces the
frame: `dept,total_quantity,row_count\na,30,2\nb,5,1` for the grouped case above, and one
row for a table-wide summary.

`Aggregate` and `GroupBy` emit one row per group in the order each group's first row
appears in the input (Polars `group_by_stable`), the same order SQL `GROUP BY` and GROUP
BY validation rules use; add a `Sort` after the node for key order.
`docs/polars-engine-policy.md` ("Grouped output order") lists the order contract of every
order-sensitive operation.

`sum` of a group whose values are all null is `0`, because Polars adds nulls as
zeros; `mean`, `min`, and `max` of such a group are null and `count` counts
non-null values (`0`) and both counts are 64-bit integers. `SqlQuery`'s `SUM` differs there: SQL returns `NULL` for
an all-null group and for zero rows (`SELECT SUM(amount) ...` over no rows), and
the translator wraps the aggregate to keep that, so `COALESCE(SUM(x), 0)` is the
SQL spelling of the transformation's `0`. Pick one surface when a downstream step
distinguishes `0` from null.

`alias` on `Sum`, `Count`, `Average`, `Min`, or `Max` (including the default
`<column>_sum`, `count`, `<column>_avg`, `<column>_min`, or `<column>_max`) must
be a nonempty name other than `*`, must not repeat the source column, and must
not repeat a `group_by` column; `validate` and the run refuse an empty or placeholder alias with
exit 3 instead of letting the sink reject an empty header later.

Integer sums (including `Aggregate`'s `sum`) are accumulated in 128 bits; a total
that does not fit in `i64` fails with `SUM overflowed the 64-bit integer range`
instead of wrapping, and grouped sums no longer panic inside Polars.

`Filter`, `Sort`, and `Deduplicate` take their inputs from `where_clause` or
`params`, so they need no `column`. `Sum`, `Count`, `Average`, `Min`, and `Max`
reshape the frame but read a source column, so they need one:
`Transformation 'Sum' requires a non-empty column` (exit 3).

#### SQL Query
Runs a SQL query against the current input DataFrame, registered as the
`input` table. `seaglass-cli list-sql-functions [TEXT]` lists the SQL functions it knows. Its result replaces the node's rows and columns:

```nickel
T.sql_query "SELECT name, age FROM input WHERE age > 25 ORDER BY age DESC"
```

The single argument must be a Nickel string. `T.sql_query` uses `_row` because
the query reads the whole input table; no source-column argument is required.
Invalid SQL fails execution without publishing output.

The dialect covers `SELECT` with expressions and aliases, `WHERE`, `GROUP BY` (columns, expressions, ordinals, or `GROUP BY ALL`), `HAVING`, `ORDER BY` (columns, expressions, ordinals, and `NULLS FIRST` / `NULLS LAST`), `LIMIT` / `OFFSET`, `TOP n`, `FETCH FIRST n ROWS ONLY`, `DISTINCT`, and `DISTINCT ON` without grouping or aggregates. It also supports derived tables, `WITH` CTEs, `UNION [ALL]`, `INTERSECT`, and `EXCEPT`. Scalar queries such as `SELECT 1 AS value` do not require `FROM` and produce one row. Predicates include `ILIKE` and null-safe `IS [NOT] DISTINCT FROM`.

Projection options `SELECT * EXCLUDE (...)`, `EXCEPT (...)`, `REPLACE (...)` and `RENAME (...)` are supported. For example, `SELECT * EXCLUDE (secret) FROM input` removes that column, while `SELECT * REPLACE (v + 1 AS v) FROM input` replaces its values. `SELECT i.* FROM input i` is supported and publishes the original, unqualified column names.

Selected windows are supported, not every SQL window form. For example, `ROW_NUMBER() OVER (PARTITION BY g ORDER BY id DESC)` numbers rows within each partition, and `SUM(v) OVER (PARTITION BY g)` broadcasts the partition total. `QUALIFY` filters projected columns and aliases, including a projected window alias: `SELECT id, ROW_NUMBER() OVER (PARTITION BY g ORDER BY id DESC) AS n FROM input QUALIFY n = 1` keeps one row per group according to that window order. A grouped query may apply windows to its aggregates, evaluated over the grouped rows: `SELECT g, SUM(v) * 1.0 / SUM(SUM(v)) OVER () AS share FROM input GROUP BY g`. Without a SELECT alias it may also read columns the select list drops, and it runs after `WHERE` and before `DISTINCT`: `SELECT id FROM input QUALIFY ROW_NUMBER() OVER (PARTITION BY g ORDER BY ts DESC) = 1`. `SUM`, `COUNT`, `MIN`, `MAX`, and `AVG` with a window `ORDER BY` are running aggregates: the default frame includes rows tied on the ordering key (`SUM(v) OVER (PARTITION BY g ORDER BY d)` gives tied rows the same total), `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW` stops at the row itself, for `SUM`, `COUNT`, and `AVG` a `ROWS` frame may start at `UNBOUNDED PRECEDING`, `n PRECEDING`, or `CURRENT ROW` and end at `CURRENT ROW`, `n FOLLOWING`, or `UNBOUNDED FOLLOWING` (moving and centered averages, remaining totals), `MIN` and `MAX` accept `ROWS` frames bounded on both sides, of any width (moving maximum), and frames open on one side (`CURRENT ROW AND UNBOUNDED FOLLOWING`: the minimum of the remaining rows); a `ROWS` frame may also lie wholly before or after the row (`1 FOLLOWING AND 2 FOLLOWING`), and `SUM`/`COUNT`/`AVG` accept `GROUPS` frames, which count peer groups (`GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW` covers the previous key's rows and the current key's), and NULL ordering keys sort last in either direction unless `NULLS FIRST`, as in query-level `ORDER BY` and DuckDB. `RANGE` frames with numeric offsets (`RANGE BETWEEN 3 PRECEDING AND CURRENT ROW`, one numeric ordering key) and `GROUPS` frames work for `SUM`/`COUNT`/`AVG`/`STDDEV`/`VARIANCE` (`RANGE` also for `MIN`/`MAX`), and `MIN`/`MAX`/`FIRST_VALUE`/`LAST_VALUE`/`NTH_VALUE` accept any `ROWS` frame; other frame and function combinations are refused with a message naming what is supported; `ROW_NUMBER`, `RANK`, `DENSE_RANK`, `PERCENT_RANK`, and `CUME_DIST` accept several ordering keys, each with its own direction and NULL placement (`ORDER BY d DESC, id`). A `ROWS`/`RANGE BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING` frame makes an aggregate read the whole partition and lets `LAST_VALUE(v) OVER (PARTITION BY g ORDER BY d ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING)` return the partition's last value; With the default frame, which ends at the current row's last tied row, `LAST_VALUE` returns that row's value (as in PostgreSQL, often not the partition's last value). `FIRST_VALUE`, `LAST_VALUE`, `LAG`, `LEAD`, `NTILE`, and the `CUM_*` helpers accept several ordering keys. `NTH_VALUE(v, n)` with an `ORDER BY` returns the `n`-th row's value once the frame reaches it (NULL before), with the default, `ROWS ... CURRENT ROW`, or whole-partition frame. A named window (`SUM(v) OVER w ... WINDOW w AS (PARTITION BY g)`) is replaced by its definition. See the [SQL capability inventory](sql-capability-inventory.md) for each window helper's supported forms and ordering rules.

Set-operation branches pair their columns by position and the result takes the left branch's names, as in SQL (`SELECT name FROM a UNION SELECT dept FROM b` publishes one `name` column); branches with different column counts fail with `UNION branches must have the same number of columns (left 2, right 1)`. `UNION` without `ALL`, `INTERSECT`, and `EXCEPT` return each value once (a value repeated on both sides of `INTERSECT` appears once); `INTERSECT ALL` keeps `min(m, n)` copies of a row and `EXCEPT ALL` keeps `max(m - n, 0)`. Set operations compare NULLs as equal, so a NULL on both sides is in `INTERSECT` and not in `EXCEPT`. Branches coerce to a common column type per position — an integer branch beside a float one becomes `Float64`, different integer widths become `Int64`, a `Date` beside a `Datetime` becomes `Datetime`, and a null-typed column takes the other side's type — while a string beside a number keeps the operator's mismatch error.

Query-level `ORDER BY` places NULLs last in both directions unless `NULLS FIRST` is given. After a set operation, `ORDER BY 1` names the first combined output column, and a position past the last column is refused with `ORDER BY position 3 is out of range`. Integer `/` and `%` use Polars' floor and divisor-sign rules (`-7 / 2` is `-4`, `-7 % 3` is `2`), not SQL's truncation toward zero; the [SQL capability inventory](sql-capability-inventory.md) gives the `DOUBLE` cast and `CASE` forms that produce the SQL values.

`INNER`, `LEFT`, `RIGHT`, `FULL` and `CROSS` joins are supported. An `INNER JOIN ... ON` may combine key equalities with any other condition (`ON a.id = b.id AND b.active`, `ON a.v BETWEEN b.lo AND b.hi`, `OR`); the equalities between the two sides become join keys and the rest filters the joined rows. A `LEFT` or `RIGHT` join may add conditions that each read one table, with SQL's meaning: a condition on the joined table filters it before matching (`a LEFT JOIN b ON a.id = b.id AND b.active`), and a condition on the preserved table limits which of its rows look for a match, so a row failing it appears once with NULLs (`AND a.v > 10`). In a `FULL` join both tables are preserved, so a row failing its own table's condition appears once, unmatched. Any other outer-join condition, including one reading both tables (`ON a.id = b.id AND a.v > LENGTH(b.k)`) or with no key equality at all, runs from SQL's definition: the inner join's matched pairs plus each unmatched preserved row once, in the preserved table's order. A `RIGHT JOIN` runs as a swapped left join but lists the left relation's columns first, as SQL does. A join with `ON` qualifies its keys with an alias or table name (`FROM input i JOIN other o ON i.id = o.id`, `FROM input JOIN other ON input.id = other.id`), and `USING` works with or without aliases (`FROM input i JOIN other o USING (id)`; the key appears once, as `id`). `NATURAL JOIN` is `USING` over every column name the two relations share (each appearing once per side); with no shared name it is a cross join. A `USING` key is named once: a right or full join fills that column from whichever side has the row, and no `id_right` duplicate is returned. An unqualified name resolves to the one relation that has it; a name two relations share must be qualified.

Inline and generated tables: `VALUES (1, 'a'), (2, 'b')` is a table (`FROM (VALUES ...) AS x(n, m)`, a CTE body, or a `UNION` branch; columns default to `column1`, `column2`, ...), and `FROM generate_series(1, 10) AS g(n)` yields the integers 1 through 10 (inclusive, optional step), which with a `LEFT JOIN` fills gaps in a sequence. Any table or subquery alias may carry a column list (`FROM input AS i(a, b)`). In the `SELECT` list, `UNNEST(SPLIT(tags, ';')) AS tag` expands a list into one row per element (a NULL or empty list adds no rows; one `UNNEST` per `SELECT`), and `COLUMNS('^sales_')` selects every column whose name matches the regex. Row values also compare with `IS [NOT] DISTINCT FROM` under null-safe equality (`(1, NULL) IS NOT DISTINCT FROM (1, NULL)` is true, `(1, 2) IS DISTINCT FROM (NULL, NULL)` is true, and a row beside a scalar is refused with a width message). Predicates include row-value `IN` against a literal list (`(g, d) IN (('a', 1), ('b', 3))`) or a subquery whose rows have the same arity (`(g, d) IN (SELECT g, d FROM ...)`, evaluated once while planning like other uncorrelated subqueries; a column-count mismatch is refused) and `LIKE`/`ILIKE ANY (...)` / `ALL (...)`; aggregates include `MAX_BY(value, key)` / `MIN_BY` (the value from the row with the largest / smallest key). Any aggregate accepts `FILTER (WHERE ...)` (`COUNT(*) FILTER (WHERE status = 'open')`). `PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY v) AS median` and `PERCENTILE_DISC` compute percentiles as in PostgreSQL. Dates shift with `INTERVAL` literals (`order_date + INTERVAL '1 month'`), and `TO_CHAR`/`TO_DATE` read PostgreSQL templates (`TO_CHAR(d, 'YYYY-MM')`).

A CTE column list names its columns by position (`WITH c(n) AS (SELECT id FROM t)`). `WITH RECURSIVE r(n) AS (anchor UNION [ALL] step)` evaluates the anchor and then the step against the rows the previous round added, until a round adds none; `UNION` (without `ALL`) drops rows already produced, so graph walks over cycles end. A recursion that runs more than 1,000 rounds or produces more than 1,000,000 rows fails. Column types come from the anchor (`SELECT 1` is a 32-bit integer; write `CAST(1 AS BIGINT)` for larger counts).

`GROUP BY ROLLUP (a, b)` adds subtotal rows for each prefix of the list plus a grand total (`GROUP BY a, ROLLUP (b)` keeps `a` in every level); `CUBE (a, b)` groups by every subset of its keys and `GROUPING SETS ((a), (b), ())` by each listed set; a key a row does not group by reads NULL inside each select item. `GROUPING(a)` is 1 on rows that do not group by `a` and 0 otherwise (`GROUPING(a, b)` is a bit mask, `a` highest), so `CASE WHEN GROUPING(a) = 1 THEN 'Total' ELSE a END` labels totals without mistaking a NULL key for one. A grouped SELECT may also compute over plain-column keys (`SELECT UPPER(a), SUM(v) ... GROUP BY a`).

`GROUP BY` may name a SELECT alias (`SELECT UPPER(name) AS u, COUNT(*) FROM input GROUP BY u`); an input column with the same name takes precedence, as in PostgreSQL, and an alias of an aggregate cannot be a key.

Uncorrelated expression subqueries run once while the query is planned and become literals: `x IN (SELECT col FROM t)` (at most 10,000 rows; `NOT IN` against a NULL keeps no rows, as in SQL), `EXISTS (SELECT ...)`, and a scalar `(SELECT AVG(v) FROM t)` (zero rows is NULL, more than one row fails). The subquery must return one column of Boolean, integer, float, text, or DATE values. A correlated `EXISTS` / `NOT EXISTS` that is a top-level `WHERE` condition and links to the outer query only through equalities (`WHERE EXISTS (SELECT 1 FROM orders o WHERE o.pid = p.id AND o.z = 'y')`) runs as a semi or anti join, and a correlated `x IN (SELECT y FROM ... WHERE inner.k = outer.k)` runs as a semi join on `x = y` plus those equalities. Correlated `NOT IN` is not an anti join when the subquery returns NULL, so it stays unsupported. A correlated scalar subquery whose select item is one aggregate, in the SELECT list or WHERE of a query without `*` or grouping (`(SELECT COUNT(*) FROM orders o WHERE o.pid = p.id)`), runs as a left join with the subquery grouped by its correlation keys; COUNT reads 0 and other aggregates NULL for an outer row with no matches. Other correlated subqueries (one that names the outer query's columns any other way) fail with a hint to use a JOIN.

`TOP n PERCENT` and `FETCH FIRST n PERCENT ROWS ONLY` keep the first `ceil(n%)` of the rows after any `OFFSET`; `TOP n WITH TIES` and `FETCH FIRST n ROWS WITH TIES` also keep every later row tied with the last kept row on the `ORDER BY` (they require an `ORDER BY` and refuse GROUP BY, aggregates, and DISTINCT).

Unsupported forms still fail rather than silently dropping clauses: correlated subqueries, `SELECT ... INTO`, `CAST ... FORMAT`, and `DISTINCT ON` with grouping or aggregates. A bare column beside a whole-table aggregate needs a `GROUP BY`: `SELECT id, SUM(v) FROM input` fails instead of returning only the sum.

The SQL text parser rejects empty `IN ()` / `NOT IN ()` lists. Programmatic callers of `engine::polars_translator::translate` may supply an `Expr::InList` with an empty list: membership is false and negated membership is true, even for NULL operands. Native translation still binds and evaluates the operand, preserving its column, scalar or aggregate cardinality; missing columns and invalid casts remain errors, including on empty input. This does not add empty-list syntax to SQL text.

`LIST_POSITION(list, value)` and its `ARRAY_POSITION` alias accept column or scalar search values. They return the first matching element's one-based `BIGINT` position, or NULL when the value is absent, the list is empty/NULL, or the search value is NULL (NULL does not search for a NULL element). Scalar lists broadcast over search columns and scalar search values broadcast over list columns. Numeric element/search types use native numeric promotion; unrelated types, such as integer elements searched with text, fail rather than being stringified. These list/type checks also apply when the input table has zero rows.

`LIST_COUNT(list, value)` / `ARRAY_COUNT(list, value)` count matching elements per row. Either operand may be a column or scalar, with scalar operands broadcast over the other. Unlike `LIST_POSITION`, a NULL search value counts NULL elements. Empty lists return zero; whole NULL lists return NULL. Counts retain the native unsigned index type. Numeric comparisons use native promotion; incompatible element/search types fail, including on zero-row inputs.

`ARRAY_REMOVE(list, value)` removes every matching element without reordering or deduplicating the remaining elements, and retains the source list's element type even when comparison promotes numeric operands. Either argument may be a column or scalar; scalar lists and scalar removal values broadcast over the other argument. Unlike position lookup, a NULL removal value removes NULL elements. Non-NULL removal values retain NULL elements, NULL lists remain NULL, and removing every element yields an empty list rather than a NULL list. Comparisons use the native equality coercions; incompatible types fail even with zero input rows.

`LIST_FILL_NULL(list, replacement)` and its `ARRAY_FILL_NULL` alias replace only NULL elements, preserving list order and length. Either argument may be a column or scalar, with scalar operands broadcast over the other argument. A NULL replacement leaves NULL elements unchanged; a NULL list stays NULL rather than becoming a list of replacements, and an empty list stays empty. The result uses the native common element/replacement type, even when no elements need filling (for example, integer elements with a floating replacement produce a floating list). All-NULL element lists acquire the replacement type; whole NULL lists carry the same inferred list type without gaining elements.

`LIST_JOIN(list, separator[, replacement])` / `ARRAY_JOIN(list, separator[, replacement])` return strings. The list, separator and replacement may be columns or scalars, with scalar operands broadcast per row. Elements and replacements cast to strings (including numeric/Boolean replacements). With a replacement argument, NULL elements use that row's replacement; a NULL replacement leaves those elements skipped. Without a replacement, `ARRAY_JOIN` skips NULL elements while `LIST_JOIN` returns NULL when an element is NULL. Whole NULL lists and NULL separators return NULL; an empty list with a non-NULL separator returns an empty string.

Both list-join functions check each result's UTF-8 byte length, counting separators only between retained elements, before reserving a reusable working buffer fallibly. Oversized results beyond Rust's addressable string capacity or Arrow's 32-bit per-string byte limit return execution errors; allocator-rejected working-buffer requests also return errors rather than invoking the aborting allocation handler. The checks cover scalar and row-wise inputs and replacement values, and skipped NULL elements do not inflate the size. These per-string guards do not cover output-column allocation failures, execution-wide memory use or OS-level OOM termination after memory overcommit.

`CONCAT_WS(separator, values...)` requires a string literal or bare NULL separator. A non-NULL separator joins values after native string coercion, skipping NULL values but retaining empty strings; no values or all-NULL values produce an empty string. A bare NULL separator produces typed NULL strings, but every value expression is still translated, bound and checked for supported string conversion, including on zero-row inputs. Missing columns, unknown functions, unsupported casts and list-to-string conversions remain errors rather than silently returning NULL. Existing permissive numeric text casts are unchanged: `CAST('bad' AS BIGINT)` produces NULL, which ordinary `CONCAT_WS` skips. Repeated value expressions are valid, and aggregate arguments retain their global or grouped row counts.

`STRING_AGG(value, separator)` and `GROUP_CONCAT(value[, separator])` aggregate non-NULL values, with an optional internal `ORDER BY`; `GROUP_CONCAT` defaults to a comma. Separators must be string literals or bare NULL. A NULL separator retains this engine's typed NULL result, but values and ordering expressions still bind and undergo native conversion/evaluation checks. Missing columns, unsupported conversions and invalid ordering expressions remain errors, including on empty input. A global aggregate returns one NULL row on empty input; empty grouped input produces no groups.

`STRING_AGG` also supports `OVER ()` and partition-only windows. With a NULL separator, it validates values, internal ordering expressions and partition keys without sorting, joining or building aggregate groups. This preserves input-row cardinality and validation even when the input is empty. Primitive column values retain native string coercion. `LISTAGG` is still unsupported by the SQL parser path.

Constant-value `STRING_AGG` / `GROUP_CONCAT` results check the complete UTF-8 byte length, including only separators between retained repetitions, before reserving the result buffer. Results beyond Rust's addressable string capacity or Arrow's 32-bit per-string byte limit are rejected even if the allocator could satisfy the request. For example, aggregating a 65,536-byte constant across 65,536 rows would require a 4 GiB string and fails before reserving it. The check also applies to grouped aggregates and supported constant `STRING_AGG` windows. Supported `DISTINCT` aggregation uses its deduplicated count; NULL, empty-input and singleton rules are unchanged. This per-string capacity guard is not an execution-wide memory budget and does not prevent unrelated allocation failures or OS-level OOM termination.

`SPLIT(text, delimiter)` returns a list of strings and treats the delimiter literally, not as a regular expression. Text and delimiters may be columns or scalars, with scalar operands broadcast per row. NULL operands (including bare NULL and Null-typed columns) produce typed NULL lists, not empty lists. Empty delimiters split into Unicode characters without leading/trailing empty elements; splitting empty text by an empty delimiter yields an empty list. Nonempty delimiters preserve empty fields, including a trailing empty field. Non-string/non-NULL operands are errors, including on zero-row inputs.

`SPLIT_PART(text, delimiter, position)` selects a one-based field using a literal, non-overlapping delimiter. Text, delimiter and position may be columns or scalars and broadcast per row. NULL operands, nonpositive positions and out-of-range positions return NULL strings. Positions retain BIGINT coercion, including truncation of fractional numeric values. Nonempty delimiters retain leading, adjacent and trailing empty fields. Selection scans through the requested field without building a complete split list; late fields still require scanning preceding delimiters.

An empty string literal delimiter is rejected by `SPLIT_PART`. For compatibility, a computed empty delimiter remains accepted and includes empty boundary fields around the Unicode characters: `SPLIT_PART('é🙂', LOWER(''), 2)` is `'é'`, and empty text has two empty fields. This differs from `SPLIT`'s empty-delimiter rule. `REGEXP_SPLIT_PART` continues to use regular-expression splitting followed by one-based selection.

`REGEX_SPLIT(text, pattern)` / `REGEXP_SPLIT(text, pattern)` split on regular-expression matches instead of literal delimiters. Either operand may be a string column or scalar, with scalar broadcasting. NULL operands, including bare NULL or Null-typed columns, return typed NULL lists. Empty patterns split into Unicode characters; nonempty patterns preserve trailing empty fields. Invalid regexes fail when evaluated against non-NULL text. Non-string/non-NULL operands are rejected, including on zero-row inputs.

`REGEX_EXTRACT_ALL(text, pattern)` / `REGEXP_EXTRACT_ALL(text, pattern)` return lists of complete non-overlapping matches in source order, retaining duplicates (capture groups do not replace the complete match). Text and patterns may be columns or scalars, with scalar broadcasting. No matches produce an empty list; NULL operands (including bare NULL and Null-typed columns) produce typed NULL lists. An empty pattern produces zero-width matches at Unicode character boundaries, including the beginning/end, rather than returning the characters. Invalid scalar or per-row regexes return errors when compiled, not panics. Non-string/non-NULL operands are rejected even on zero-row inputs.

`REGEX_COUNT(text, pattern)` / `REGEXP_COUNT(text, pattern)` return BIGINT counts of non-overlapping matches. Text and patterns may be columns or scalars, with scalar operands broadcast per row. No matches return zero; NULL operands return NULL, including bare NULL and Null-typed columns. An empty pattern counts Unicode character boundaries (including both ends), so `REGEX_COUNT('é😊', '')` is `3`. Invalid patterns fail when compiled; non-string/non-NULL operands are rejected even on zero-row inputs.

`REGEX_REPLACE(text, pattern, replacement)` / `REGEXP_REPLACE(text, pattern, replacement)` replace all non-overlapping matches and expand capture references such as `${1}` in replacement text. An optional fourth flags literal must include `g` and may add `i` (case-insensitive) or `c`. All operands may be columns or scalars, with scalar broadcasting; primitive pattern/replacement values retain their string casts. Valid NULL operands return typed NULL strings, including NULL patterns/replacements. Non-NULL patterns are validated even when text or replacement is NULL; invalid scalar patterns also fail on empty inputs. An empty pattern inserts replacement text at Unicode character boundaries. The source text must remain a string or NULL.

Regex count, extract-all and replacement functions use the same bounded, thread-local Polars compilation cache for scalar and column patterns. `POLARS_REGEX_SIZE_LIMIT` limits compiled regex size in bytes on both paths; set it before starting the CLI/runner process. A column pattern cannot bypass a limit that rejects the equivalent scalar pattern. This is a regex compilation limit, not a total execution-memory budget.

On the native SQL execution path, `LIKE`, `ILIKE` and `SIMILAR TO` (including their negated forms) require a string or polymorphic NULL left operand even when the pattern is NULL. Numbers, booleans, dates, lists and typed non-string NULLs are rejected; use an explicit `CAST(value AS STRING)` for intentional non-string matching. Bare NULL and Null-typed columns remain valid. A NULL pattern produces typed Boolean NULL results after operand validation, preserving global/grouped/windowed aggregate cardinality and empty-input behavior; such results do not select rows in `WHERE`.

`REPEAT(text, count)` / `REPLICATE(text, count)` accept integer count columns or computed integer expressions as well as literals. Scalar text and counts broadcast per row. A NULL text or count returns NULL; a zero count returns an empty string for non-NULL text. Counts must be nonnegative and fit BIGINT; negative counts are errors even with NULL text, and noninteger types are rejected rather than truncated. Result byte lengths are checked for representability before allocation. Empty text remains empty even with the maximum BIGINT count.

`SPACE(count)`, `REPEAT` and `REPLICATE` check each output's UTF-8 byte length against Rust's addressable capacity and Arrow's 32-bit per-string limit before reserving its buffer fallibly. Thus `SPACE(4294967296)` and `REPEAT('é',2147483648)` are rejected before attempting a 4 GiB result allocation, even on a 64-bit platform. An allocator-rejected representable request also returns an execution error instead of invoking the process-aborting allocation handler. Empty/zero repetitions do not allocate a result buffer. These are per-string allocation guards, not an execution memory budget; they cannot prevent unrelated backend allocation failures or OS-level OOM termination after an overcommitted allocation is accepted.

`LPAD(text, width[, fill])` / `RPAD(text, width[, fill])` pad to a width measured in Unicode characters, or truncate longer input to that many characters. The fill remains a single-character string literal, defaulting to a space; text and width may be columns or scalars and broadcast per row. NULL text/width produces NULL, zero width produces an empty string for non-NULL text, and negative widths are errors. The complete UTF-8 result length, including the retained input prefix and multibyte fill characters, must fit both Rust's addressable capacity and Arrow's 32-bit per-string limit before reserving a reusable padding buffer fallibly. For example, `RPAD('é',4294967295,'x')` would need 4 GiB despite its smaller character width and is rejected before reservation. These per-string guards cannot prevent unrelated backend allocation failures or OS-level OOM termination.

`SUBSTRING_INDEX(text, delimiter, count)` accepts nullable integer count columns and computed integer expressions; the delimiter must still be a string literal. Positive counts select the leading parts, negative counts the trailing parts, and magnitudes exceeding the number of parts return the whole text, including BIGINT's signed extremes. Scalar text/counts broadcast per row. Zero counts or empty delimiters return empty strings for non-NULL operands; NULL text/counts return NULL. Delimiters are matched left-to-right without overlap, even when selecting trailing parts (`SUBSTRING_INDEX('aaa', 'aa', -1)` returns `'a'`). Noninteger counts and values outside BIGINT are rejected rather than truncated.

For a delimiter consisting of one Unicode character, negative counts search from the end and stop at the requested boundary. Multi-character delimiters retain forward non-overlapping matching, since reverse matching could choose different boundaries for overlapping patterns. The output is still materialized as a string column; this optimization reduces delimiter traversal, not output allocation.

`POSITION(needle IN text)`, `INSTR(text, needle)`, `STRPOS(text, needle)`, `LOCATE(needle, text)` and `CHARINDEX(needle, text)` return the first match's one-based Unicode character position, or zero for a non-NULL search with no match. An empty needle matches at position one. NULL text or needle returns a typed NULL position, including bare NULL and Null-typed columns; scalar operands broadcast across column operands. Text must be a string or NULL; needles retain native string coercions, including numeric, boolean and date values. Both operands are bound and validated even when one is NULL, so `POSITION(NULL IN missing)` is an error. `REGEXP_INSTR` retains its separate zero-on-NULL compatibility behavior.

`INITCAP(text)` treats each run of Unicode alphanumeric characters as a word: its first character is uppercased and the remainder lowercased. Every non-alphanumeric character is a word boundary and is preserved exactly, including punctuation, underscores, tabs/newlines and Unicode whitespace. For example, `INITCAP('hello-WORLD')` returns `'Hello-World'`, while `INITCAP('123ABC')` returns `'123abc'` because digits belong to the same word. Lowercase mappings retain the complete word's context, so `INITCAP('ΟΣ')` returns `'Ος'`, with a final sigma. Unicode case mappings may expand a character (initial `ß` becomes `SS`); original dotted `İ` initials remain intact. NULL text remains NULL and empty text remains empty.

`LEVENSHTEIN(a, b)` counts unit-cost Unicode-character insertions, deletions and substitutions, without Unicode normalization or grapheme clustering. `SIMILARITY_SCORE(a, b)` is `1 - distance / max(original character lengths)`, with a score of one for two empty strings; `FUZZY_MATCH(a, b)` accepts scores at least `0.8`. Equal prefixes and suffixes are skipped at whole-character boundaries before allocating the edit-distance working storage, without copying the unmatched text. Scores still use the original full lengths, not the shortened spans. NULL or non-string operands yield NULL distance/score and a false fuzzy-match result.

`FUZZY_MATCH` also checks the best possible score allowed by the difference in Unicode character lengths. If that upper bound is strictly below `0.8`, it returns false without allocating edit-distance working storage. A bound of exactly `0.8` remains eligible; passing the length bound is not itself a match, so the normal edit-distance comparison still decides the result. `LEVENSHTEIN` and `SIMILARITY_SCORE` continue to calculate exact distances and scores.

`TRANSLATE(text, from, to)` maps Unicode characters positionally: a character found in `from` is replaced by the corresponding character in `to`, or removed when `to` has no character at that position. The first occurrence of a duplicate character in `from` wins; surplus `to` characters are ignored, and unmapped characters remain unchanged. All three operands may be nullable string columns or computed string expressions, with scalar broadcasting. An empty `from` leaves text unchanged; an empty `to` deletes mapped characters. NULL in any operand returns NULL, including bare NULL or Null-typed mapping columns. Non-string/non-NULL operands are rejected even on zero-row inputs.

For large `from` mappings, `TRANSLATE` builds an indexed lookup rather than scanning every source mapping for each input character. Small mappings retain a linear fast path. Scalar mapping tables are reused across rows, and both representations preserve the same first-source precedence, deletion and unmapped-character rules.

SQL `REPLACE(text, needle, replacement)` replaces literal text, not regex matches; an empty needle leaves the input unchanged. All three operands must be strings or NULL and may be columns or scalars, with scalar broadcasting. Valid NULL operands produce a typed NULL string. Operand types and bindings are checked independently before NULL propagation: `REPLACE(NULL, 1, 'x')` is an error, not a NULL result. These checks also apply on zero-row inputs.

`LIST_TO_ARRAY(list, width)` converts lists to fixed-size arrays while preserving their element type. `width` must be a positive literal integer, and each non-NULL list must have exactly that many elements; mismatched lengths fail rather than being padded or truncated. NULL lists remain typed NULL arrays, including bare NULL or Null-typed columns: `LIST_TO_ARRAY(NULL, 2)` is a NULL array, whereas `LIST_TO_ARRAY(ARRAY[NULL,NULL], 2)` is a non-NULL array containing two NULL elements. `ARRAY_TO_LIST` preserves this distinction on conversion back to lists, including on empty input tables.

`ARRAY_TO_LIST(array)` also accepts bare NULL and Null-typed columns, returning NULL lists with Null element type without inventing a fixed array width. Typed fixed-size arrays retain their element type, order, NULL elements and whole-array validity. Non-NULL scalar values and ordinary variable-length lists are rejected; SQL `ARRAY[...]` expressions are variable-length lists, so use `LIST_TO_ARRAY(..., width)` first when a fixed-size array is required.

`LIST_GATHER(list, indices)` and its `ARRAY_GATHER` alias select elements in index order, retaining repeated selections and the source element type. Indices are zero-based (`0` selects the first element); negative indices count from the end (`-1` selects the last). An out-of-bounds or NULL index produces a NULL element, including when every index is NULL. An empty index list produces an empty result; a NULL source or whole NULL index list produces a NULL list instead. Scalar source/index lists broadcast over the other argument, and empty results/input tables retain the source element type. Index elements retain the existing `Int64` cast behavior: numeric strings parse, floating values truncate, booleans become 0/1, and unparseable strings become NULL indices.

`ARRAY_FLATTEN(list)` removes one nesting level from each list row while preserving leaf order and types; deeper lists remain nested. A NULL outer list remains NULL, a NULL inner list contributes one NULL element, and an empty inner list contributes no elements. Empty outer lists remain empty, and already-flat lists retain their values. Bare NULL and Null-typed columns return NULL lists rather than failing list evaluation. Empty input tables retain the inferred output list type.

`LIST_DIFF(list, lag)` and its `ARRAY_DIFF` alias subtract each element's lagged neighbor without changing the list length. Positive lags compare with earlier elements; negative lags compare with later elements. Missing neighbors and NULL operands produce NULL differences, including when the lag exceeds the list length. Lag zero yields zero for non-NULL numeric elements and NULL for NULL elements. NULL lists (including bare NULL and Null-typed columns) remain NULL lists, whereas lists of NULL elements remain non-NULL lists of NULL differences; empty lists stay empty. Lags may be integer columns or computed integer expressions; scalar operands broadcast per row. A NULL lag produces a NULL list. Noninteger lag types are rejected even on zero-row input, and evaluated lag values must fit BIGINT rather than being silently truncated or converted to NULL. Native arithmetic determines the result element type; literal lags retain the native fast path.

List set operations are `LIST_UNION` / `ARRAY_UNION`, `LIST_INTERSECT` / `ARRAY_INTERSECT`, `LIST_DIFFERENCE` / `ARRAY_EXCEPT`, and `LIST_SYMMETRIC_DIFFERENCE`. Both operands must be lists (or NULL); scalar lists broadcast over list columns. A whole NULL operand propagates a NULL result, not an empty set. NULL elements participate as one distinct set member: union/intersection of `[NULL,NULL]` and `[NULL]` yields `[NULL]`, while difference/symmetric difference yields an empty list. Empty sets remain distinct from NULL lists. Results use the common element type, including numeric promotion and Boolean/date preservation, and retain that type on zero-row input. Set output order is not guaranteed; use `LIST_SORT` / `ARRAY_SORT` when order matters.

`LIST_HEAD(list, count)` and `LIST_TAIL(list, count)` return a prefix or suffix while retaining the element type and original order. Counts may be scalar or per-row; scalar lists broadcast over count columns. For nonnegative counts, zero returns an empty list and a count larger than the list returns the whole list. NULL sources (including bare NULL and Null-typed columns) remain NULL lists, and a NULL count produces a NULL list rather than an empty list. NULL elements inside selected ranges remain elements; empty results and zero-row inputs retain the source element type.

`LIST_SLICE(list, start, length)` and its `ARRAY_SLICE` alias use a one-based start and preserve element order/type. Scalar lists broadcast over per-row bounds. For nonnegative lengths, zero length or a start beyond the list produces an empty list. NULL sources (including bare NULL and Null-typed columns) and NULL bounds produce NULL lists instead; selected NULL elements remain elements. Nonpositive literal starts fail before execution, and computed nonpositive starts map to NULL results. Source/binding checks still apply on zero-row inputs.

`LIST_MIN(list)` / `ARRAY_MIN(list)` and `LIST_MAX(list)` / `ARRAY_MAX(list)` return element extrema, not positions, and retain the source element type (including Boolean, text and date). NULL elements are ignored when non-NULL values exist; empty lists, all-NULL element lists and whole NULL lists return NULL. Bare NULL and Null-typed columns are accepted as NULL sources. Empty input tables retain the inferred element result type, and non-list scalar sources are rejected.

`LIST_MEAN(list)` / `ARRAY_AVG(list)` and `LIST_MEDIAN(list)` / `ARRAY_MEDIAN(list)` ignore NULL elements and return NULL for empty lists, all-NULL element lists and whole NULL lists. Bare NULL and Null-typed columns produce NULL Float64 results. Integer lists produce floating results, so averaging `[1,2]` yields `1.5`; Float32 lists retain Float32 output. Native temporal typing is preserved: date means/medians produce microsecond datetimes, including midpoint dates. Zero-row inputs retain the inferred result type, and non-list scalar sources are rejected.

`LIST_STD(list)` / `ARRAY_STD(list)` and `LIST_VAR(list)` / `ARRAY_VAR(list)` compute sample standard deviation and variance (`ddof = 1`), ignoring NULL elements. Fewer than two non-NULL values produce NULL, not zero; constant lists with at least two values produce zero. For `[1,3,5]`, sample variance is `4` and sample standard deviation is `2`. Bare NULL, Null-typed columns and all-NULL lists yield NULL Float64 results; Float32 numeric lists retain Float32 output. Zero-row inputs retain inferred result types, and non-list scalar sources are rejected.

`LIST_SUM(list)` / `ARRAY_SUM(list)` ignore NULL elements while retaining native sum result types. Whole NULL lists (including bare NULL and Null-typed columns) return NULL, not zero. Typed empty and all-NULL numeric lists sum to zero. Boolean lists count true elements as UInt32; Float32 lists retain Float32 output and Float64 lists retain Float64. Zero-row inputs retain the inferred result type, and non-list scalar sources are rejected.

`LIST_REPLACE(list, old, new)` and its `ARRAY_REPLACE` alias accept per-row search/replacement values as well as scalars. Replacements retain the source list's element type, length and order; unmatched elements remain unchanged. NULL search values match NULL elements, and NULL replacement values write NULL elements. Whole NULL lists stay NULL, while empty lists stay empty. Native mapping semantics remain available: list-valued `old`/`new` map multiple values, or a scalar `new` replaces every member of `old`. Duplicate old keys, incompatible mapping lengths and failed strict casts to the source element type are errors when evaluated. Scalar source lists broadcast over mapping columns.

`ARRAY_INSERT(list, position, value)` inserts before a positive one-based position, appending when the position exceeds the list length. Inserting into an empty list produces the inserted value; inserting into a whole NULL list (including bare NULL or a Null-typed column) leaves the result NULL. A NULL position produces a NULL list, while a NULL inserted value becomes an element in a non-NULL list. Scalar lists broadcast over position/value columns. Nonpositive literal or computed positions are errors, including with a NULL source; positive positions as large as BIGINT's maximum append without wrapping.

`ARRAY_APPEND(list, value)` / `ARRAY_PREPEND(list, value)` require a list source, not a scalar string/number/boolean implicitly wrapped as a list. Whole NULL sources (bare NULL or Null-typed columns) propagate NULL, consistently with `ARRAY_INSERT`; use `ARRAY[NULL]` when a list containing a NULL element is intended. An empty list becomes the supplied value sequence, while a NULL scalar value adds a NULL element to a non-NULL list. Original elements retain their order, and scalar lists broadcast over value columns. This source validation applies on zero-row input as well.

`ARRAY_CONCAT(list, list, ...)` requires at least two nullable list operands. It preserves operand order, duplicates and NULL elements, with native element type promotion and scalar-list broadcasting. Empty lists contribute no elements. A whole NULL list at any position propagates NULL; use `ARRAY[NULL]` to contribute a NULL element instead. Non-NULL scalar operands are rejected at every position, including on zero-row inputs; wrap intended scalar elements explicitly as `ARRAY[value]`.

#### ValueMapExpr
Maps every row through a SQL expression, so a `CASE` chain can translate values
without a `Filter` per case:
```nickel
{
  "type" = "ValueMapExpr",
  column = "status",
  params = { expression = "CASE WHEN status = 'A' THEN 'active' ELSE 'inactive' END" },
},
# "A" -> "active", anything else -> "inactive"
```
`params.expression` is required and must not be empty: a missing one fails
`validate` and the run with `Missing required field: ValueMapExpr transformation
on column <name> requires 'expression' parameter` (exit 3), and an empty one with
`ValueMapExpr parameter 'expression': Boundary violation: SQL expression must not
be empty`; any expression the SQL translator accepts works,
not only `CASE`, so `v * 10` is a valid mapping. The expression sees the node's
columns as they are, including nulls (`CASE WHEN v IS NULL THEN -1 ELSE v * 2 END`
maps a null input to `-1`), and the result replaces the column. Unlike
`ComputedColumn`, there is no `output_column`: use
`output_mode = { customcolumn = "<name>" }` (a bare `output_mode = "newcolumn"` keeps the
original values under the derived name `<column>_ValueMapExpr`), or `ComputedColumn`, to
keep the original values. The transformation lists only `expression`, so `seaglass-cli
validate` refuses any other parameter name.

#### Deduplicate
Removes duplicate rows based on all columns or a specified subset of columns.

```nickel
# Remove exact duplicates (all columns)
{ "type" = "Deduplicate", params = { keep = "first" } },  # Special column for row operations

# Deduplicate based on specific columns
{
  "type" = "Deduplicate",
  params = { columns = "[\"email\"]", keep = "first" },  # JSON array of column names
},
# `column` is not read: it deduplicates on every column, and seaglass-cli warns.
{ "type" = "Deduplicate", column = "email", params = { keep = "first" } },

# Deduplicate based on multiple columns
{
  "type" = "Deduplicate",
  params = { columns = "[\"name\", \"city\"]", keep = "last" },
},

# Remove all duplicates (keep none)
{
  "type" = "Deduplicate",
  params = { columns = "[\"email\"]", keep = "none" },  # Only keeps rows that appear exactly once
},
```

**Parameters:**
- `columns` (optional): JSON array of column names (or a comma-separated list) to consider for deduplication. If not specified, all columns are used. Every listed column must exist: a misspelled name fails the run with `not found: "amout" not found` instead of being skipped, and a column may appear only once. The older name `subset` is accepted when `columns` is absent, by the run and by `validate`; setting both fails the load with `Deduplicate parameter 'subset': cannot be combined with 'columns'; set only one of them`.
- `keep`: Which occurrence to keep:
  - `"first"` (default): Keep the first occurrence
  - `"last"`: Keep the last occurrence
  - `"none"`: Remove all duplicate rows (only keep unique rows)
  - Other values are rejected before execution.

**Use Cases:**
- Remove duplicate customer records based on email
- Keep the most recent record per user (use `keep = "last"`)
- Find unique values across multiple columns
- Clean data before aggregations or joins
- Identify records that appear only once (use `keep = "none"`)

#### Sort
Sorts rows by one or more columns. In an authored Nickel pipeline, import
`transforms.ncl` as `T` and place this expression in a node's
`transformations` array:

```nickel
T.sort [
  { column = "region", descending = false },
  { column = "score", descending = true },
] true
```

The ordered Nickel array sets key precedence and the boolean `descending`
sets each key's direction. The final required `nulls_last` boolean applies to
every key: `true` places nulls last and `false` places them first, including
under descending order. Equal-key rows retain their input order. `T.sort`
serializes specs into the runtime's JSON-string `params.columns` and emits
`params.nulls_last` as a lowercase boolean string. See
`examples/pipelines/sort_demo.ncl` for a complete runnable single-key pipeline.
At least one sort key is required; `T.sort [] true` fails at runtime without
publishing output. A key may appear only once (`sort column 'email' is listed
more than once; name it once`).

**Use Cases:**
- Order customer records alphabetically
- Sort transactions by date (newest first)
- Rank products by price within categories
- Prepare data for reports with specific ordering requirements
- Create leaderboards or rankings

### Text Transformations

Text and regex steps accept an all-null (`Null` dtype) column and produce an
all-null text result; other non-text dtypes are reported before execution.

#### Capitalize
Converts all text to uppercase (legacy alias for UpperCase).
```nickel
{ "type" = "Capitalize", column = "name" },
```

#### UpperCase
Converts all text to uppercase.
```nickel
{ "type" = "UpperCase", column = "country_code" },
```

#### LowerCase
Converts all text to lowercase.
```nickel
{ "type" = "LowerCase", column = "email" },
```

#### Trim
Removes leading and trailing whitespace.
```nickel
{ "type" = "Trim", column = "description" },
```

### String Manipulation

#### Replace
Replaces literal substring occurrences, not regular-expression matches.
Import `transforms.ncl` as `T` in an authored pipeline:
```nickel
T.replace "status" "N/A" "Unknown"
```
For regex patterns instead, use `T.regex_replace "phone" "[^0-9]" ""`;
it emits `RegexReplace` with `pattern` and `replacement` parameters,
whereas literal `Replace` uses `from` and `to`. `from` must not be empty: an
empty search text matches between every pair of characters (`ab` with
`to = "X"` became `XaXbX`), so `validate` reports `[ERROR] [a] Replace.from: must
not be empty; an empty search text would insert the replacement between every
character` (exit 3) and the run fails with `Invalid parameter value '' for from:
must not be empty`. `to` may be empty, which deletes each match.

#### Length
Replaces each value with its length in characters; nulls stay null. Use a
custom output column to keep the text and add the length beside it.
```nickel
{
  "type" = "Length",
  column = "description",
  output_mode = { customcolumn = "description_length" },
},
# Creates: description_length (without output_mode, the column itself is replaced)
```

#### Concatenate
Join two string columns into a named output column without replacing either
source. Import `transforms.ncl` as `T` in an authored pipeline:

```nickel
T.concatenate "first_name" "last_name" " " "full_name"
```

The arguments are the source column, other column, separator, and output
column. An `other_column` that is empty or `*` fails the load (`must name a
column`; `'*' is the whole-row placeholder ...`, exit 3). The helper sets
`params.other_column`, `params.separator`, and
`output_mode.customcolumn`; `params.new_column` does not control the output
name. Use `""` as the separator to join without punctuation. The runtime
ignores null inputs: one null yields the other value, and two nulls yield an
empty string (distinct from null in CSV output).
See [`examples/pipelines/concatenate_demo.ncl`](../examples/pipelines/concatenate_demo.ncl)
for two named results with their original columns preserved.

#### Substring
Extracts a portion of the string.
```nickel
{ "type" = "Substring", column = "product_code", params = { start = "0", length = "3" } },
```

In Nickel, `T.substring "product_code" 0 3` takes a signed integer start
(negative positions count from the end) and a non-negative integer length.
The runtime validates both parsed integer parameters: in a hand-written `params`
record or a JSON pipeline, a `start` or `length` that is not an integer, or a
negative `length`, fails the run (exit 4). A `length` that did not parse used to
be read as absent and returned the rest of the string.
Mapping `M.substring "product_code" "suffix" (-1) 1` uses the same
signed-start/non-negative-length contract; zero length is valid. A null input stays null,
while a start past the end or a zero length yields an empty string (`""` in CSV), not
null.

#### PadLeft / PadRight
Pad UTF-8 text to a minimum **character** width (shorter strings are unchanged;
nulls remain null). `length` is a nonnegative integer no greater than 1,000,000.
`fill_char` must be exactly one Unicode character; it defaults to a literal space.
Convert numeric columns with `ToString` before applying string padding. `validate`
reports both violations (`[ERROR] [a] PadLeft parameter 'fill_char': must contain
exactly one Unicode character (space is valid)`) with exit 3.
```nickel
{ "type" = "ToString", column = "id", index = 0 },

{
  "type" = "PadLeft",
  column = "id",
  index = 1,
  params = { length = "10", fill_char = "0" },
},
# "123" becomes "0000000123"

{
  "type" = "PadRight",
  column = "category",
  index = 2,
  params = { length = "8", fill_char = " " },
},
# "A" becomes "A       " (the fill space is significant)
```

For Nickel-authored pipelines, use `T.to_string "id"` before
`T.pad_left "id" 10 "0"` when the source is numeric; use
`T.pad_right "category" 15 " "` for trailing spaces. Import `transforms.ncl`
as `T` and place these in a node's `T.indexed [...]` transformation list.
The width is a Nickel number and the fill a string; helpers encode `length`
as a string while the runtime checks its range and validates one-character
fills. The runnable
[`test_new_transformations.ncl`](../examples/test_new_transformations.ncl)
has an exact-output oracle for both padding directions.

#### Split
Splits a string and extracts a specific part.
```nickel
{ "type" = "Split", column = "full_name", params = { delimiter = " ", index = "0" } },  # Get first part (0-based index)
# "John Doe" -> "John"
```

`T.split "full_name" " " 0` takes a non-negative integer index; `0`
selects the first split component. Fractional and negative indices fail
before execution, and in a JSON pipeline an index that is not a non-negative
integer fails the run (`Invalid parameter value 'abc' for index: must be a
non-negative integer`); it used to be read as absent, which turned the column
into a list of every part.
Mapping `M.split "full_name" "first_name" " " 0` uses the same
non-negative integer index, including zero. A null input stays null, and an index past the
last part yields null (an empty CSV cell), not an empty string. The delimiter is literal
text, so `"cd"` splits on that two-character run, and an empty delimiter is refused:
`validate` and the run both fail with `Split parameter 'delimiter': must not be empty`
(exit 3) — it used to leave every value unchanged with exit 0.

Without `index`, the column becomes a list of every part, and CSV and Excel
cannot store nested data: the sink stops with `CSV output cannot store nested
data: column(s) 'full_name' hold list/struct values; set `index` on a `Split` or
write parquet` or the same message with `Excel` in place of `CSV`, naming the
nested columns. Parquet and JSON keep the list; the generated XML sink writes
it as text because every XML column is text.

#### Contains
Checks if string contains a substring (returns boolean).
```nickel
{
  "type" = "Contains",
  column = "email",
  params = { substring = "@gmail.com" },
  output_mode = { customcolumn = "is_gmail" },
},
```

#### StartsWith / EndsWith
Checks if string starts or ends with a specific substring.
```nickel
# Check if starts with prefix
{ "type" = "StartsWith", column = "product_code", params = { prefix = "PROD-" } },

# Check if ends with suffix
{ "type" = "EndsWith", column = "filename", params = { suffix = ".csv" } },
```

#### RemoveNonAlphanumeric
Removes all non-alphanumeric characters.
```nickel
{ "type" = "RemoveNonAlphanumeric", column = "phone" },
# "(555) 123-4567" -> "5551234567"
# "user@example.com" -> "userexamplecom"
# "hello-world!" -> "helloworld"
```

**Implementation Note:** Uses Polars' `map` with Rust's regex engine to properly remove all non-alphanumeric characters, ensuring consistent behavior across all input types.

#### NormalizeWhitespace
Normalizes all types of whitespace by replacing multiple spaces with single space and trimming.
```nickel
{ "type" = "NormalizeWhitespace", column = "description" },
# "  This   has    spaces  " -> "This has spaces"
# "Tab\tand\nnewline" -> "Tab and newline"
# "Unicode\u{00A0}spaces" -> "Unicode spaces"
```

**Features:**
- Handles regular spaces, tabs, newlines, and carriage returns
- Normalizes Unicode whitespace (non-breaking space, em/en spaces, thin spaces)
- Removes zero-width spaces entirely
- Collapses any number of consecutive spaces efficiently
- Trims leading and trailing whitespace
- Uses regex-based implementation for comprehensive whitespace handling

**Implementation Note:** Uses Polars' `map_elements` with Rust's regex engine to properly handle all whitespace patterns, overcoming Polars' native regex limitations.

`Sort` takes `columns` as a JSON array of column names or
`{"column", "descending"}` objects (mixed arrays work), plus a top-level
`nulls_last` boolean (default `true`) and an `ascending` boolean (default
`true`) that sets the direction of the entries written as bare names — an object
entry keeps its own `descending`. Every entry is a literal column name: an
expression (`"amount * 2"`) or a SQL ordinal (`"1"`) in `columns`, `group_by`, or
`Deduplicate`'s `columns` fails with `unable to find column`; write the expression
as a `ComputedColumn` first, or use `SqlQuery`, where SQL selectors apply. Unknown keys inside a sort object are rejected
rather than ignored, so a misplaced `nulls_last` cannot silently do nothing.

A JSON pipeline may also use the older multi-column form: `by` (comma-separated
names) with `descending` (one boolean per name, same length) instead of
`columns`. The executor still reads it, and a plain run warns that the parameters
break the transformation's contract, which does not list `by`/`descending` and
requires `columns`. `seaglass-cli validate` treats the same violation as an error
(`[ERROR] ... Sort.columns: required parameter 'columns' is missing`, exit 3), and
authored Nickel cannot express the form. Prefer `columns`.

`convert` refuses to write a `.ncl` pipeline that its own loader rejects, so
converting a JSON pipeline that uses that form fails with `converted Nickel
pipeline does not load: ... Sort.columns: required parameter 'columns' is
missing ...` and publishes nothing; `.sg` keeps the parameters and still
converts. It also refuses a `.ncl` output that `validate` would reject on an
executor-managed parameter the Nickel loader does not check (for example an
`Export` without `csv_delimiter`): `converted Nickel pipeline violates its
parameter contracts: ... Export.csv_delimiter: required parameter
'csv_delimiter' is missing ...`.

`Trim` strips Unicode whitespace from both ends, including tabs, newlines,
and non-breaking spaces; interior whitespace is untouched. Use
`NormalizeWhitespace` to collapse interior runs.

`RemoveNonAlphanumeric` keeps Unicode letters (with their combining marks) and
decimal digits, so `café 東京!` becomes `café東京`; only punctuation, symbols,
and separators are removed.

### Numeric Transformations

Arithmetic, rounding, and log/root/power/mod transforms cast their input to
`Float64` strictly. A text column such as `" 10 "` fails with
``conversion from `str` to `f64` failed`` instead of producing an all-null
column; convert the column explicitly (`Trim`, `ToFloat`) or run with
`--enable-type-inference` when the input is clean numeric text. That flag
inserts best-effort conversions ahead of the arithmetic, so text that is not
numeric (`" 10 "`, `abc`) becomes empty cells and the run still succeeds. A
`Join` node and any node fed by a join have no statically provable input schema,
so the flag skips them rather than failing the pipeline; `--verbose` logs
`Skipping type inference for node '<id>': its input schema is not statically
provable (for example a join output)`. Keep typed steps after a join explicit (`ToInt`,
`ToFloat`) when the arithmetic depends on a specific source type.
Explicit `ToInt`/`ToFloat` conversions trim surrounding whitespace and keep
their best-effort policy: unconvertible values become null. `ToDate`,
`ToDateTime`, and `ParseDate` also trim surrounding whitespace and are strict
instead: a value that does not match the format fails the run and the error
names the offending values.

#### Round
Rounds numbers to specified decimal places. Integer columns stay integer-typed and
unchanged; float columns remain floats.
```nickel
{ "type" = "Round", column = "price", params = { decimals = "2" } },
```

In Nickel pipeline files, use `T.round "price" 0` to round to whole numbers.
Decimal places must be an integer from 0 to 10. `T.round` rejects anything else
when the pipeline loads, and a hand-written `params.decimals` outside 0..=10 fails
`validate` and the run (both exit 3) with `Round parameter 'decimals': must be an
integer from 0 through 10, got 400`; a Nickel `decimals = 400` written as a number
instead of a string breaks the `params` contract at load. Past 10 places a float no
longer rounds cleanly
(99 places turned `1.234` into `1.2340000000000002`, and 400 turned every value
into `NaN`). Both pipeline `T.round` and
mapping `M.round "price" "rounded_price" 2` use `params.decimals`. Float
columns remain floats, so CSV output can render whole values as `1.0`.


#### Abs
Returns the absolute value.
```nickel
{ "type" = "Abs", column = "balance" },
```

`Abs` fails instead of wrapping when a signed integer column contains its minimum
value (`i64::MIN`, `i32::MIN`, `i128::MIN`, ...): the result is not representable
in the same type. Cast the column to `Float64` first when that edge is possible.

#### Floor / Ceil
Rounds down or up to nearest integer. Integer columns are already whole, so they stay
integer-typed and unchanged; float columns remain floats.
```nickel
{ "type" = "Floor", column = "rating" },
```

#### Mathematical Operations
Basic arithmetic operations.
```nickel
# Addition
{ "type" = "Add", column = "price", params = { value = "10.5" } },

# Subtraction
{ "type" = "Subtract", column = "total", params = { value = "5" } },

# Multiplication
{ "type" = "Multiply", column = "quantity", params = { value = "1.1" } },

# Division
{ "type" = "Divide", column = "total", params = { value = "100" } },

# Power/Exponentiation
{ "type" = "Power", column = "base", params = { exponent = "2" } },  # Squares the value

# Square Root
{ "type" = "Sqrt", column = "value" },

# Logarithm
{ "type" = "Log", column = "value" },
# Natural log by default

# Logarithm with custom base
{ "type" = "Log", column = "value", params = { base = "10" } },  # Log base 10

# Modulo (remainder)
{ "type" = "Mod", column = "value", params = { divisor = "10" } },  # value % 10
```

Nickel arithmetic helpers take numbers, for example `T.add "price" 10` and
`T.multiply "price" 2`, not quoted numeric strings. They serialize the operand
into the runtime's string-valued `params.value`.

A numeric literal must be finite: `NaN`, `inf`, `-inf`, and a value that
overflows to infinity (`1e400`) are refused with `[ERROR] [a] Add.value: must be
finite` from `validate` (exit 3) and `Invalid parameter value 'NaN' for value: must
be finite` from the run (exit 4), instead of turning the whole column into `NaN` or
`inf`.

`Divide` and `Mod` refuse a zero divisor before any row is read: `Divide`'s `value`
and `Mod`'s `divisor` read `0`, `0.0`, `0e0`, and `1e-400` (which underflows to zero)
as the same invalid operand. `validate` and the run both fail with `Divide parameter
'value': must not be zero` (`Mod parameter 'divisor'` for `Mod`, exit 3). A value that
does not parse is a contract violation, so `" 0 "` is rejected as unparsed rather than
as a zero divisor. A disabled transformation is skipped; parameter-contract checks also skip it, so a stale parameter on a disabled step neither fails `validate` nor warns on a run.
`Sqrt`, `Log`, and a fractional `Power` of a negative value produce `NaN`, which
CSV output writes as `NaN`; nulls stay null, so a downstream step that treats
`NaN` and null alike still sees a gap.

`Log` is the natural logarithm unless `base` is given; `base` is a number written as a
string (its default is e's value, `2.718281828459045`), so the letter `"e"` is refused
as `expected a number, got string`. The base must be positive and not 1: `validate` and the run both fail with `Log
parameter 'base': must be positive and not equal to 1` (exit 3). A non-finite base such
as `"1e400"` is a contract violation (`[n0] Log.base: must be finite`) that `validate`
reports; a run without contract enforcement reaches execution and exits 4 with `Log
parameter 'base': must be finite`. Base values e, `10`, and `2` use exact routines, so `Log` with
`base = "10"` returns `3.0` for `1000`, not `2.9999999999999996`; other bases
divide natural logarithms. Zero, negative, and NaN inputs give NaN.

### Date/Time Transformations

#### ParseDate
Parses string to date using specified format.
```nickel
{ "type" = "ParseDate", column = "date_string", params = { format = "%Y-%m-%d" } },
```

#### FormatDate
Formats date to string using specified format.
```nickel
{ "type" = "FormatDate", column = "timestamp", params = { format = "%Y-%m-%d %H:%M:%S" } },
```

#### Date Extraction
Extract components from dates. The column must already hold a date or datetime:
a CSV column of ISO text loads as text, so parse it first with `ParseDate` (or
`ToDate`). Extraction from text fails the run with `ExtractYear needs a date or
datetime column, but column 'order_date' holds String; convert it first with
ParseDate and its format, or ToDate`. `ExtractHour` and `ExtractMinute`
require a datetime: a date column is refused with `a date has no time of day;
use ExtractDay, ExtractMonth, or ExtractYear` instead of Polars' internal
`` `hour` operation not supported for dtype `date` ``.
```nickel
# Extract year
{ "type" = "ExtractYear", column = "order_date" },

# Extract month (1-12)
{ "type" = "ExtractMonth", column = "order_date" },

# Extract day of month (1-31)
{ "type" = "ExtractDay", column = "order_date" },

# Extract hour (0-23)
{ "type" = "ExtractHour", column = "timestamp" },

# Extract minute (0-59)
{ "type" = "ExtractMinute", column = "timestamp" },

# Extract weekday (1-7, where 1 is Monday)
{ "type" = "ExtractWeekday", column = "date" },

# Extract quarter (1-4)
{ "type" = "ExtractQuarter", column = "date" },
```

#### Date Arithmetic
Add or subtract days from dates.
```nickel
# Add days to a date
{ "type" = "AddDays", column = "start_date", params = { days = "30" } },

# Subtract days from a date
{ "type" = "SubtractDays", column = "end_date", params = { days = "7" } },

# Calculate difference between two dates, in whole days
{ "type" = "DateDiff", column = "start_date", params = { other_column = "end_date" } },
# Result: integer days, end_date - start_date
```

`T.add_days "start_date" (-1)` accepts signed integer days, including zero
and negative offsets; the absolute offset must be at most 90,000,000 days, beyond which
the duration arithmetic would overflow Polars' date range. `SubtractDays` uses the same bound. Parse CSV text into a date first, for example with
`T.parse_date "start_date" "%Y-%m-%d"` before `T.add_days`.
Mapping `M.add_days "start_date" "previous_date" (-1)` also accepts signed
integer offsets on a date-typed source column.

**DateDiff Notes:**
- `other_column` is the only parameter and the result is always days. It must
  name a column: an empty value fails the load with `DateDiff parameter
  'other_column': must name a column`, and `*` with `'*' is the whole-row
  placeholder for a transformation's column field, not a column name`. There is no `unit`: `seaglass-cli validate` and `--validate-contracts` refuse it with `unknown parameter 'unit'` (exit 3), while a plain run warns `transformation parameters break their contracts, and this run does not check them: … DateDiff.unit: unknown parameter 'unit'` and still computes days, so a `unit = "weeks"` that a caller expects to scale the result does not.
- Calculates `other_column - column` (end_date - start_date in the example)
- Returns positive values when other_column is later than column
- Returns negative values when other_column is earlier than column
- Both columns must hold dates, datetimes, or ISO 8601 text (`2024-01-15`, `2024-01-15 13:45:30`, or `2024-01-15T13:45:30`); text is read without a separate `ParseDate`, and surrounding whitespace is trimmed. Any other text fails the run with `DateDiff reads text only as ISO 8601 dates (YYYY-MM-DD, optionally followed by a time), but column 'start_date' holds '01/02/2024'; convert the column first with ParseDate and its format`. Without that check the layout was guessed and an ambiguous `01/02/2024` was read day-first, so a month-first column without a day above 12 gave wrong counts with no error
- The time of day is ignored: `2024-01-15 13:45:30` to `2024-01-16 01:00:00` is 1 day, and `2024-01-15 00:00:00` to `2024-01-15 12:00:00` is 0
- A null in either column gives null; an all-null column is accepted and produces an all-null result
- The result is an integer number of days, not a float

### Regular Expression Transformations

#### RegexValidate
Validates if text matches a pattern (returns boolean).
```nickel
{ "type" = "RegexValidate", column = "email", params = { pattern = ":email" } },
```

#### RegexExtract
Extracts text matching a pattern.
```nickel
{
  "type" = "RegexExtract",
  column = "log_line",
  params = { pattern = "ERROR: (.*)", group = "1" },
},
```

In Nickel, `T.regex_extract "email" "@([^.]+)" 1` takes a string pattern
and a non-negative integer capture-group index. The helper emits the runtime's
string `group` parameter; group `0` selects the whole match. Invalid patterns
and negative or fractional group indices fail before execution. A group beyond
the pattern's capture groups also fails, naming how many the pattern has
(`Invalid parameter value '5' for group: the pattern has 1 capture group, so
group must be 0 (the whole match) or 1`, exit 4), and so does a hand-written
`group` that is not a non-negative integer; both used to give an all-empty
column and the whole match, respectively, with exit 0. Both are static, so
`validate` reports `[ERROR] [a] RegexExtract.group: the pattern has 1 capture
group, …` with exit 3, counting groups after `:name` shortcut expansion (a
`:email` pattern has none, so only group 0 is valid there). A row the pattern does
not match gets an empty cell. See
[`test_new_transformations.ncl`](../examples/test_new_transformations.ncl)
for capture group 1 exercised against the exact-output fixture.
By default, the extracted text replaces the source column. To retain `email`
and write the capture to `domain`, use
`(T.regex_extract "email" "@([^.]+)" 1) & { output_mode = { customcolumn = "domain" } }`.
The same output-mode overlay works with `T.conditional_replace`.

#### RegexReplace
Replaces text matching a pattern.
```nickel
{
  "type" = "RegexReplace",
  column = "phone",
  params = { pattern = "[^0-9]", replacement = "" },
},
# "(555) 123-4567" -> "5551234567"

# Replace multiple digits with X
{
  "type" = "RegexReplace",
  column = "text",
  params = { pattern = "\\d+", replacement = "X" },
},
# "Order #12345" -> "Order #X"

# Remove all whitespace
{
  "type" = "RegexReplace",
  column = "code",
  params = { pattern = "\\s+", replacement = "" },
},
# "AB 123 CD" -> "AB123CD"
```

**Implementation Note:** Uses Polars' `map` with Rust's regex engine for proper regex pattern matching and replacement, ensuring all standard regex features work correctly.

### Type Conversion Transformations

`FillNull` fills with the string given by `params.value`. Filling a numeric
column widens that column to text to hold the literal, so fill numeric nulls
with an explicit conversion step when the column must stay numeric.

#### ToInt
Converts values to integer type.
```nickel
{ "type" = "ToInt", column = "string_number" },
# "123" -> 123
# "123.45" -> 123 (truncates decimal)
```

Whole-number text converts exactly, so an id above 2^53 such as
`9007199254740993` keeps every digit. Text with a fraction or an exponent
(`"123.45"`, `"-8.99"`, `"1e3"`) is truncated toward zero, the same rule float
columns follow, giving `123`, `-8`, and `1000`. NaN, infinities, values outside
the `i64` range, and text that is not a number become null. Surrounding
whitespace is trimmed before parsing, so `" 5 "` becomes `5`.

#### ToFloat
Converts values to floating point type.
```nickel
{ "type" = "ToFloat", column = "integer_value" },
# 123 -> 123.0
# "123.45" -> 123.45
```

#### ToString
Converts values to string type.
```nickel
{ "type" = "ToString", column = "numeric_id" },
# 12345 -> "12345"
# 123.45 -> "123.45"
```

#### ToBoolean
Converts text to booleans using the lists in `params.true_values` (default
`true,yes,1,y,t`) and `params.false_values` (default `false,no,0,n,f`). Matching
ignores ASCII case, so `YES` and `Yes` are both true; any other value, including an
empty cell, becomes null, and empty list entries are ignored, so a list left empty
matches nothing. A spelling cannot appear in both lists; that is refused as
ambiguous. Numeric columns use `0` as false and `1` as true (including `0.0` and
`1.0`); other numbers become null. Date, datetime, and time columns are refused
with a message to render them through `FormatDate` first.
```nickel
{ "type" = "ToBoolean", column = "flag" },
# "YES" -> true, "no" -> false, "maybe" -> null

{ "type" = "ToBoolean", column = "flag", params = { true_values = "yes", false_values = "no" } },
```

#### ToDate
Parses string to date with optional format.
```nickel
# Default format
{ "type" = "ToDate", column = "date_string" },

# With custom format
{ "type" = "ToDate", column = "date_string", params = { format = "%Y-%m-%d" } },
```

Temporal extraction, arithmetic, and `FormatDate` also accept an all-null column
and produce an all-null target column.

`ToDate`, `ToDateTime`, and `ParseDate` require a text column. A date column passed
to `ToDate` or `ParseDate` (or a datetime column passed to `ToDateTime`) is refused
with a message naming the redundant step to remove; a date/datetime column passed to
the other conversion, or a numeric column, is refused with the `FormatDate`/`ToString`
step to run first. An all-null column is accepted and produces an all-null date or
datetime column.
`FormatDate` requires a date or datetime column; text is refused with the
`ParseDate`/`ToDate` step to run first instead of Polars' `` `to_string` operation
not supported`` message.
`ToDate`, `ToDateTime`, `ParseDate`, and `FormatDate` also refuse a `format` that is empty
or that chrono cannot parse before any row is read: `%Q` fails with `Invalid parameter
value '%Q' for format: ToDate: not a valid date format: ...` instead of reporting
every value as unconvertible. `validate` and the run both refuse an empty or unreadable
format with `ToDate parameter 'format': Invalid parameter value '%Q' for format: ToDate:
not a valid date format: …` (exit 3). `FormatDate` with an empty format used to write an
empty string for every value. A valid format that simply does not match the data
still fails with `conversion from `str` to `date` failed in column 'v' for N out
of M values: [...]`, which names the values.

### Conditional Transformations

Every conditional transformation takes its test in `params.condition`, which
accepts the same SQL-like syntax as `Filter` (`AND`, `OR`, `NOT`, `IN [...]`,
`LIKE`, `IS NULL`, parentheses). A row whose condition is null does not match.

#### ConditionalReplace
Replaces the column with `if_true` where the condition holds and `if_false`
elsewhere. All three parameters are required.
```nickel
{
  "type" = "ConditionalReplace",
  column = "status",
  params = { condition = "age < 18", if_true = "minor", if_false = "adult" },
},

# Complex conditions use the same parameter; write the result to a new column
{
  "type" = "ConditionalReplace",
  column = "category",
  params = {
    condition = "(age >= 21 AND country = 'US') OR (age >= 18 AND country IN ['CA', 'UK'])",
    if_true = "eligible",
    if_false = "not_eligible",
  },
  output_mode = { customcolumn = "eligibility_status" },
},
```

#### ConditionalTransform
Applies the named `transformation` to the rows where the condition holds and
leaves the other rows unchanged. The inner step must be column-scoped: `Filter`,
`Sort`, `Deduplicate`, `Export`, `SqlQuery`, `Aggregate`, `ComputedColumn`,
`Join`, `ConditionalSplit`, the aggregate helpers (`Sum`, `Count`, `Average`,
`Min`, `Max`, `GroupBy`), `RenameColumn`, `RemoveColumn`, `ReorderColumns`,
`Mapping`, and `ValueMap` reshape rows or the frame and are refused instead of
publishing their marker text as a column value. `transform_params` is an optional JSON object
of that transformation's parameters.
```nickel
{
  "type" = "ConditionalTransform",
  column = "price",
  params = {
    condition = "currency == 'EUR'",
    transformation = "Multiply",
    transform_params = "{\"value\": \"1.1\"}",
  },
},
```

#### ConditionalCast
Casts the rows where the condition holds to `to_type` (`String`, `Int32`,
`Int64`, `Float32`, `Float64`, `Boolean`, or `Date`); a value that does not
convert becomes null. Other rows keep their value, and a column holds one type,
so a mixed result is widened to a type that holds both; use `ToInt`, `ToFloat`,
or `ToString` to retype a whole column. A `Boolean` cast that would combine
with a date, datetime, or time column is refused because the branches have no
common type; render the temporal column with `FormatDate` first or cast the
whole column with `ToBoolean`. Text `true`/`yes`/`1` spellings and their
opposites are parsed.
```nickel
{
  "type" = "ConditionalCast",
  column = "value",
  params = { condition = "type == 'numeric'", to_type = "Float64" },
},
```

#### ConditionalNull
Sets the column to null where the condition holds, for example to turn a
sentinel value into a missing value.
```nickel
{
  "type" = "ConditionalNull",
  column = "temperature",
  params = { condition = "temperature = -999" },
},
```

## Transformation Output Modes

A column-scoped transformation can handle its output in one of three ways.
The dataset-scoped transformations (`Filter`, `Sort`, `Deduplicate`,
`Aggregate`, `GroupBy`, `Join`, `SqlQuery`, and the executor-managed
`Export`, `ConditionalSplit`, `RenameColumn`, `RemoveColumn`,
`ReorderColumns`) take their inputs from `params` or their own field and write
no requested column, so a non-default `output_mode` on them changes nothing and
`seaglass-cli` logs `output_mode is ignored by these transformations, which
write no column: Filter on node 'n1' requests newcolumn, which it does not
write`.

Every other transformation reads one column, so `column = "*"` is refused there
(exit 3): `UpperCase parameter 'column': '*' is the whole-row placeholder of Filter,
Sort, Deduplicate, Aggregate, GroupBy, Join, SqlQuery, ComputedColumn, ValueMapExpr,
Export, ConditionalSplit, RemoveColumn, and ReorderColumns; name the column this step
reads`. Before that check `UpperCase` failed inside Polars and `ToInt` published a
column literally named `*`.

Both binaries print every pipeline-level warning the loader can see (a discarded
branch, a stored-but-unapplied `validate` block or execution setting, an ignored
`column` or `output_mode`, an `Export` that overwrites an input or the output, and a
format/extension mismatch); `seaglass-cli` logs them through tracing and
`seaglass-run` writes them to stderr.

`Count` reads its `column` only with `count_nulls = false`, where it counts that
column's non-null values; the result is a 64-bit integer in both modes, with the default (`true`) it counts rows, so
`{ "type": "Count", "column": "amount" }` logs `Count on node 'a' names column
'amount' but counts rows; set count_nulls = false to count that column's non-null
values` and publishes the row count.

`Sum`, `Count`, `Average`, `Min`, and `Max` write a fixed output name
(`amount_sum`, `count`, ...), so a non-default `output_mode` on them is ignored
with its own message: `output_mode is ignored by these transformations, which name
their own output column: Sum on node 'a' requests a custom column, but it names its
own output column`. Both `seaglass-cli` and `seaglass-run` print it.

A non-empty `column` on them is ignored too, because they read their input from
`params`: `{ "type": "Deduplicate", "column": "id" }` deduplicated on every
column rather than on `id`. `seaglass-cli` logs `column is ignored by these
transformations, which read their input from params: Deduplicate on node 'n1'
names column 'id'`; use `params.columns` (or its `subset` alias) instead. `""`
and `"*"` are the canonical whole-row placeholders and log nothing. A `"*"`
inside a *list* parameter (`Sort.columns`/`by`, `Deduplicate.columns`/`subset`,
`Aggregate.group_by`, `GroupBy.columns`, or a join key list) is refused at load
with `'*' is the whole-row placeholder for a transformation's column field, not
a list entry; name the columns`; an aggregation naming `*` (for example
`{ column = "*", function = "count" }`) keeps its count-all-rows meaning, but a
`*` **output name** — `ComputedColumn.output_column`, `RenameColumn.new_name`,
`output_mode.customcolumn`, or an aggregation `alias` — is refused the same way
(`'*' is the whole-row placeholder, not an output column name`, exit 3), because
the created column could not be named by any column field or list afterwards. `params.column` is only the single-column fallback; setting it beside
`columns` or `by` fails with `Sort parameter 'column': applies only when no
'columns' or 'by' list is given; remove it`.
A `descending` value with no `by`/`columns` list also fails (`applies only
with 'by' or per-key 'columns'; use 'ascending' for a single column`), because
the single-column form reads `ascending` instead.
Directions must come from the same form: `descending` with `columns` fails (`applies only to the older 'by' form; put each direction in 'columns'`) and `ascending` with `by` fails (`applies only to 'columns' or a single sort column; use 'descending' with 'by'`).
When no list form is present, a `params.column` that disagrees with the
transformation's own `column` fails with `Sort parameter 'column': cannot be
combined with the transformation's column '<name>'; set one of them`.
Setting both `Sort.columns` and its older `Sort.by` alias fails the load with
`Sort parameter 'by': cannot be combined with 'columns'; set only one of them`.

`Sort` does
read `column` when `params.columns` (or `by`) is absent; with either list
form, a nonblank `column` is ignored and `seaglass-cli` warns, and `RenameColumn` uses it as the
source name, so neither is reported. A `Sort` with a real `column` and no
`params.columns` passes `validate` and `--validate-contracts` in every format
(`.ncl`, `.json`, `.sg`), because the run sorts by that column; `"*"` and blanks
still fail them, as the run refuses those (`Sort parameter 'columns': is
required`).

### 1. Replace Mode (Default)
The transformation replaces the original column with the transformed value.
```nickel
{ "type" = "UpperCase", column = "name", output_mode = "replace" },  # Optional, this is the default
```

### 2. New Column Mode
Creates a new column with an auto-generated name following the pattern: `{original_column}_{transformation_type}`
```nickel
{
  "type" = "RegexValidate",
  column = "email",
  params = { pattern = ":email" },
  output_mode = "newcolumn",
},
# Creates: email_RegexValidate
```

### 3. Custom Column Mode
Creates a new column with a custom name you specify. The name must not be empty
or only whitespace: `validate` and the run refuse it with `UpperCase parameter
'output_mode': a custom column name must not be empty` (exit 3), because an empty
name reached the sink as `execution sink schema contains an empty column name`. A
name the node's input already has replaces that column, so the original values are
gone.
```nickel
{
  "type" = "Length",
  column = "description",
  output_mode = { customcolumn = "description_length" },
},
# Creates: description_length
```

Pipeline documents preserve custom output-column names such as `replace` and `newcolumn` when saved and reopened. Legacy documents without an explicit output-mode kind still interpret those two strings as built-in modes.

### When to Use Each Mode

**Replace Mode** - Use when:
- Cleaning or standardizing data (UpperCase, Trim, etc.)
- The original value is no longer needed
- Saving memory by not duplicating columns

**New Column Mode** - Use when:
- You need to preserve the original data
- Creating derived columns (Length, RegexValidate, etc.)
- Building feature columns for analysis

**Custom Column Mode** - Use when:
- You need specific column names for downstream processing
- Following a naming convention in your pipeline
- Creating multiple variations of the same column

## Chaining Transformations

You can chain multiple transformations on the same column:

```nickel
{
  id = "clean_email",
  name = "Clean Email Data",
  input_source = "original",
  transformations = [
    # First, lowercase all emails
    { "type" = "LowerCase", column = "email" },

    # Then trim whitespace
    { "type" = "Trim", column = "email" },

    # Finally, validate format
    { "type" = "RegexValidate", column = "email", params = { pattern = ":email" } },
  ],
},
```

## Best Practices

1. **Order matters** - Transformations are applied sequentially
2. **Test incrementally** - Add transformations one at a time
3. **Use appropriate types** - Ensure column data types match transformation requirements
4. **Document complex logic** - Add comments for conditional transformations
5. **Consider performance** - Some transformations are more expensive than others
6. **Validate results** - Use RegexValidate or validations to ensure quality

## Common Patterns

### Data Cleaning Pipeline
```nickel
{
  id = "clean_data",
  name = "Data Cleaning",
  input_source = "original",
  transformations = [
    # Remove extra spaces
    { "type" = "Trim", column = "name" },

    # Standardize case
    { "type" = "Capitalize", column = "name" },

    # Fix missing values
    { "type" = "Replace", column = "status", params = { from = "", to = "Unknown" } },
  ],
},
```

### Data Standardization
```nickel
{
  id = "standardize",
  name = "Standardize Formats",
  input_source = "original",
  transformations = [
    # Standardize phone numbers
    {
      "type" = "RegexReplace",
      column = "phone",
      params = { pattern = "[-.\\s()]", replacement = "" },
    },

    # Standardize dates
    { "type" = "ParseDate", column = "date", params = { format = "%m/%d/%Y" } },

    { "type" = "FormatDate", column = "date", params = { format = "%Y-%m-%d" } },
  ],
},
```

### Data Enrichment with Output Modes
```nickel
{
  id = "enrich",
  name = "Enrich Data",
  input_source = "original",
  transformations = [
    # Add a calculated column from an expression
    {
      "type" = "ComputedColumn",
      column = "total_value",
      params = { expression = "quantity * price", output_column = "total_value" },
    },
    # Creates: total_value

    # Add validation flags preserving original
    {
      "type" = "RegexValidate",
      column = "email",
      params = { pattern = ":email" },
      output_mode = "newcolumn",
    },
    # Creates: email_RegexValidate

    # Create age category in new column
    {
      "type" = "ConditionalReplace",
      column = "age",
      params = {
        condition = "age >= 65",
        if_true = "Senior",
        if_false = "Non-Senior",
      },
      output_mode = { customcolumn = "age_category" },
    },
  ],
},
```

### Complex WHERE Clause Examples
```nickel
{
  id = "complex_conditions",
  name = "Complex Conditional Logic",
  input_source = "original",
  transformations = [
    # Example 1: Business rules with multiple conditions
    {
      "type" = "ConditionalReplace",
      column = "risk_level",
      params = {
        condition = "(credit_score < 600 AND income < 50000) OR (debt_ratio > 0.5 AND payment_history = 'poor')",
        if_true = "high_risk",
        if_false = "normal_risk",
      },
      output_mode = { customcolumn = "risk_assessment" },
    },

    # Example 2: Region-based pricing with nested conditions
    {
      "type" = "ConditionalTransform",
      column = "price",
      params = {
        condition = "((country IN ['US', 'CA'] AND currency = 'USD') OR (country IN ['UK', 'IE'] AND currency = 'GBP')) AND product_type != 'digital'",
        transformation = "Multiply",
        transform_params = "{\"value\": \"1.2\"}",
      },
    },

    # Example 3: Filter with complex eligibility criteria
    {
      "type" = "Filter",
      where_clause = "(age >= 21 AND country = 'US' AND state != 'CA') OR (age >= 18 AND country IN ['CA', 'UK', 'AU']) OR (age >= 16 AND parental_consent = true)",
      description = "Keep only eligible participants",
    },
  ],
  validations = [
    # Example 4: Multi-condition data quality check (a validation's predicate is `expression`)
    {
      name = "valid_contact",
      expression = "email MATCHES '^[^@]+@[^@]+[.][a-z]{2,}$' AND phone MATCHES '^[0-9]{3}-[0-9]{3}-[0-9]{4}$' AND (postal_code MATCHES '^[0-9]{5}$' OR country != 'US')",
      mode = "fail",
      error_message = "Invalid contact information",
    },
  ],
},
```
