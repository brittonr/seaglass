# Tabular file I/O support matrix

This matrix describes Seaglass tabular file **source/sink** support for internal dogfooding. It separates extension detection from executable file I/O support: recognizing a filename is not the same as being able to read or write that artifact.

## Status labels

- **supported** — implemented through the runtime/file-I/O source or sink boundary and covered by executable tests or gates.
- **detection-only** — the extension is recognized for routing or user feedback, but the source/sink operation is not implemented.
- **unsupported** — rejected with a structured unsupported-format error before file side effects.
- **not product pipeline I/O** — recognized elsewhere or semantically different, but outside the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix.

## Input path readiness

A file-driven run derives one approved root for each declared input: the input's
parent directory. Every input is canonicalized, and the canonical path must fall
under one of those shared roots. A relative input symlink that resolves outside
every declared input directory is refused: `validate` exits 3 with `Input path
'<file>' is outside approved roots`, and a run exits 4 with the same message. Because the roots are shared, an input symlink into another
declared input's directory is allowed. A broken input symlink is instead reported
as `Input file not found` (exit 2). `validate` makes the same check before
execution; diagnostics name the authored file, not the resolved absolute path.

## Native runtime/file-I/O matrix

| Format | Extensions | Detection | Source/read state | Sink/write state | Notes |
| --- | --- | --- | --- | --- | --- |
| CSV | `.csv` | detected | supported | supported | Default dogfood headless path and runtime matrix fixture format. Native and browser/WASM CSV exports default to formula `Escape`: string-typed data cells **and column-name headers** beginning with `=`, `+`, `-`, or `@` after ASCII whitespace/control receive a leading apostrophe; typed numeric negatives and benign names/strings are unchanged. FileExportService callers can explicitly select `Preserve` (raw header and data) or `Reject` (header-index diagnostic before publication). Escaped header collisions fail rather than merging columns. The primary native or streaming CSV file sink uses fixed `Escape` and records it in receipt `plan.csv_formula_policy`; `ExportSink::export` directly returns typed policy metadata, while successful export-transformation side effects are recorded separately in receipt `export_effects` (including already-published effects on failed runs). |
| Parquet | `.parquet` | detected | supported | supported | Native-only tabular file source/sink support; WASM path-based file I/O remains unsupported. |
| JSON | `.json`, `.jsonl`, `.ndjson` | detected | supported | supported | Native bounded flat-array/NDJSON source and sink. Configure `io.output_format = "json"` for all three extensions; bounded native **pipeline** sinks write an array document for `.json` and one JSON object per line for `.jsonl`/`.ndjson`. Source-bounded streaming supports explicit `.jsonl`/`.ndjson` pairs and writes lines. `FileExportService` follows the same extension shape: `.json` is an array document (`[]` for zero rows), explicit `.jsonl`/`.ndjson` files contain one object per line, and `export_to_string(Json)` returns an array document (including daemon JSON HTTP responses). A non-finite float (`NaN`, `inf`, `-inf`) has no JSON number: the JSON sink writes
`null` for it, so a read-back yields a null cell (the CSV sink keeps the literal).
CSV and Excel sinks refuse a list, array, or struct column before publishing anything (`CSV output cannot store nested data` / `Excel output cannot store nested data`, naming the columns); JSON and Parquet keep nested values. The generated XML sink writes every column as text, so a list appears as its text form. Flat-source schema inference examines all admitted rows (up to 100,000 rows and 256 distinct columns), retaining columns first seen after row 100 while earlier rows remain null. External nested JSON is a bounded source only with `io.json_row_pointer` plus explicit `io.json_column_paths` (JSON Pointers); mapped scalar numbers retain their original JSON digits as text without enabling workspace-wide `serde_json/arbitrary_precision`. Explicit JSON null remains null; missing mapped paths fail closed. Mapped sources run in memory; explicit streaming rejects selectors, and auto-streaming downgrades before reading. No arbitrary flattening or browser/WASM host paths. |
| Excel | `.xlsx`, `.xls` | detected | bounded native `.xlsx` and BIFF8 `.xls` supported | bounded native `.xlsx` and BIFF8 `.xls` supported | Native workbook I/O handles a selected tabular sheet; Excel sheet names match ASCII case-insensitively. `.xls` sink writes real BIFF8 (not renamed XLSX) within cell/input/output budgets; `.xlsm`, macros, formulas, styling, merged-cell fidelity, and multi-sheet orchestration are unsupported. CSV source to `.xlsx` sink supports source-bounded staged streaming; Excel *sources* and `.xls` sinks reject explicit streaming. No browser/WASM host paths or remote Excel grant. |
| XML | `.xml` | detected | generated dataset and explicitly mapped external XML supported | generated dataset supported | Generated-shape `<dataset><data><row>...</row></data></dataset>` round-trips through bounded native sources/sinks and streaming. External XML input requires `io.xml_row_path` plus `io.xml_column_paths` (simple child-element names); external schema inference, namespaces, mixed content and DTD/entities are rejected. Mapped sources are bounded in-memory only: explicit streaming rejects, auto-streaming downgrades. No browser/WASM host paths or remote XML grant. |
| Arrow IPC | `.arrow`, `.ipc`, `.feather` | detected | uncompressed Arrow IPC through Polars `IpcReader`, with whole-file budgets, column projection, and the CSV signature refusal (`set input_format = "arrow"`) | uncompressed Arrow IPC through atomic writes; `Export` accepts `arrow`, `ipc`, and `feather` | Native only: the Polars `ipc` feature links the zstd/lz4 C codecs, so the web build refuses Arrow IPC at read and write time (`Arrow IPC files are not read in the web build; use parquet or csv`). Streaming sinks and streaming sources refuse Arrow with an explicit message; read it without streaming or convert to Parquet. Writes are always uncompressed, and compressed IPC (LZ4/ZSTD) cannot be read because the vendored Polars IPC feature links no compression codec; decompress or re-encode it first. |

Excel output formats (`excel`, `xlsx`, `xls`) use the `.xlsx` or `.xls` suffix to choose OOXML
or BIFF8; any other suffix, including `.xlsm` or none, fails validation (exit 3).
`-o/--output` replaces the declared output path but not `io.output_format`, so the sink
still writes the declared format: `-o override.csv` on a JSON pipeline writes a JSON
array into `override.csv`. `seaglass-cli` and `seaglass-run` warn about that disagreement
(`output_format 'json' disagrees with the '-o' output file 'override.csv', which names
csv; writing json data`) and about a `-o` path that names a pipeline document, the same
way they warn about the declared path.

Pipeline sources do not infer a format from the file extension: `io.input_format`
defaults to `csv` and must name `json`, `parquet`, `excel`, or `xml` explicitly.
A JSON, JSONL, NDJSON, or XML path declared as CSV is refused while the pipeline
loads (exit 3, `CSV input '<file>' is a JSON document; set input_format = "json"`
or the XML form), because all of them are plain text the CSV reader would accept
as one column of raw document text; a misnamed binary format is refused by its
signature instead. Rename the file when it really holds CSV rows. `seaglass-cli validate` checks that every declared input is a regular file it can open and is not empty, so a permission failure or an empty file is reported with exit 3 before a run reaches execution. A CSV whose prefix is only a UTF-8 BOM and whitespace counts as empty. It also sniffs a declared CSV input's prefix, so binary bytes such as a Parquet or ZIP signature are refused with exit 3 instead of failing the run, checks a declared Parquet input's header and footer markers, and checks a declared Excel input's supported extension and workbook container signature (ZIP for `.xlsx`, OLE for `.xls`). A declared JSON input must start with `[` or `{` (after an optional BOM/whitespace), a declared XML input must start with `<`, and a declared input Excel sheet name must satisfy the worksheet-name rules (a syntactically valid sheet the workbook lacks stays an execution-time failure).

Explicit streaming to a `.json` sink uses a staged streaming writer but a
chunked-output compatibility plan: the input and result are materialized in
memory, then the sink publishes one JSON array (`[]` for zero rows). Only
explicit `.jsonl`/`.ndjson` source-and-sink pairs run source-bounded JSON
streaming; their output remains one object per line.

A streamed XML sink writes `<metadata><schema>...</schema></metadata>` without
the `<column_count>` and `<row_count>` elements the in-memory sink adds, because
those totals are unknown when the metadata is written; the schema and every row
are unchanged.

With `-v`, a source-bounded run also logs `Processed chunk <n>, total rows:
<m>` after each chunk; without it the run stays quiet until the summary.

Source-bounded streaming writes rows straight to the sink and returns no result
table, so the run summary says `Final rows: unknown (streaming sink wrote rows
incrementally)` and `--show-data-preview` and `--profile` print nothing: each
logs `... needs executed rows; source-bounded streaming writes rows
incrementally` instead of an empty table. Chunked-output compatibility keeps the
complete result, so its summary reports the real row count and both options
work.

A float column whose data makes the mean non-finite still profiles: the mean
prints as `NaN`, `inf`, or `-inf` instead of failing the run. `Min`/`Max` keep a
real infinity (`inf`, `-inf`) and print `NaN` for a column whose values are all
NaN; `-` means there is no value to show (no rows, an all-null column, or a type
without an ordering). `Min`/`Max` of an integer-valued
float print their exact integer digits (`1e15` shows `1000000000000000`), while a
fractional value and the `Mean` use two decimals, switching to scientific notation
where plain decimals stop being readable: a nonzero magnitude below `0.01`
(`1.00e-7`) or at or above `1e15` (`1.00e308`, which used to print a 309-digit integer
part). `Top Value` breaks a frequency
tie by the lexicographically smallest value, so the same data in a different row
order profiles identically (`true`/`false` once each reports `"false" (x1)`), and
it prints `-` without scanning once a column has more than 100,000 distinct
values (a top value is not informative there and the scan would dominate the
profile).

`--streaming-threshold-mb` starts an automatic stream when the input reaches that
size even without `--enable-streaming` (a 1.3 MB CSV streams at `--streaming-threshold-mb 1`
and runs in memory at `1000`); `--streaming-chunk-size` sizes the chunks of whatever
stream runs. Without `--enable-streaming`, `seaglass-cli` warns that the chunk size
applies only to an automatic stream and that the threshold decides whether one
starts, instead of claiming the flags have no effect.

A streaming run creates its output and cannot replace one: an existing
destination stops it with `a streaming sink cannot replace an existing output;
remove the file first (a missing output is created without --overwrite)`.
`--overwrite` is accepted when the destination does not exist yet, because there
is nothing to replace; with an existing destination the streaming planner still
refuses the overwrite authority. A `--dry-run` publishes nothing, so it plans over
an existing output (with or without `--overwrite`) and leaves the file as it was.

A requested stream that the planner cannot run for a source or sink reason falls
back instead of failing, so the run says which mode it used: after execution the
CLI (and `seaglass-run`) logs `--enable-streaming did not stream this run:
<reason>` when the plan chose chunked-output compatibility or in-memory execution,
for example `source-bounded streaming requires exactly one file input` or
`source-bounded streaming does not yet support cache replay`. The decision report
and the audit receipt record the mode that actually ran (`source_bounded`,
`chunked_output_compatibility`, or `memory`).

`--track-memory` also prevents source-bounded streaming (the chunked path keeps no
per-node frames), so the run logs `--enable-streaming did not stream this run:
source-bounded streaming does not yet support memory tracking` and reports per-node
statistics for the single in-memory run.

A transformation that needs the whole table stops the run instead of falling back.
An enabled `Export` publishes one file per run, so an explicit `--enable-streaming`
stops with `Transformation 'Export' is not compatible with streaming mode` before
any file is written. The same refusal covers `Sort`, `Deduplicate`, `GroupBy`,
`Aggregate`, and the whole-table aggregates `Sum`, `Count`, `Average`, `Min`, and
`Max` (`Transformation '<name>' is not compatible with streaming mode`); when
several steps need the whole table, one message names them all, for example
`Transformations [Sort, Deduplicate] are not compatible with streaming mode`.
Graph routing that needs the whole table stops the same way: an enabled `Join`
that reads a `join_source` reports `Unsupported feature: streaming execution does
not yet preserve join_source semantics`, and a node reading a `ConditionalSplit`
node's unmatched output reports `... streaming execution does not yet preserve
ConditionalSplit unmatched routing`; both add `Hint: run without --enable-streaming
to process the whole input in memory`. A disabled `Join` keeps its stored
`join_source` without stopping the stream, because the graph does not read it.

JSON and XML sources are read whole, so the native loader refuses a file larger
than the 64 MiB whole-file read limit with `Whole-file read limit exceeded for
'<file>': <size> bytes > <limit> bytes`. There is no flag to raise it; convert a
large input to CSV, which the default loader reads without that limit. `seaglass-cli
validate` checks the same size bound for a declared JSON or XML input and refuses
an oversized file with exit 3. A refused file is named by its file name even when
the pipeline gives an absolute path.

A generated-shape XML source reads every column as text, and the XML sink declares `type="String"` for every column it writes, with numbers in their display form (a float `1e-7` becomes `0.0000001` and `1000000.0` becomes `1000000`). Cast numeric columns with `ToInt` or `ToFloat` before comparing them (a `Filter` of `n < 0` on a text column fails with `cannot compare string with numeric type`) or writing CSV. Left as text, a negative number is a string cell that begins with `-`, so the CSV formula policy writes it as `'-2.5`; after `ToFloat` it is a typed numeric negative and stays `-2.5`.

The configured Excel source's explicit-streaming restriction does not apply
when a caller explicitly supplies a DataFrame. With a CSV sink, execution and
supplied-input preflight use chunked-output compatibility. Without an explicitly
supplied frame, existing Excel-source checks remain unchanged.

Excel buffer and path imports preserve blank and absent cells as nulls and
infer each column's type from its nonblank cells. All-blank columns remain
nullable strings; explicit empty strings and whitespace remain text. Integral
numeric cells infer `Int64` only within `[-2^63, 2^63)`; other numeric columns
use `Float64` rather than clamping values to the integer range. A column whose
nonblank cells are all booleans infers `Boolean`; all typed Excel dates,
date-times, or times of day (including ISO 8601 date cells) infer `Date`,
`Datetime` (microseconds), or `Time` in both the 1900 and 1904 date systems; all
elapsed times (an `[h]:mm:ss`-style number format or an
ISO 8601 duration) infer `Duration` (microseconds, rounded to the millisecond).
Only a column mixing these kinds of value (numbers with booleans, dates with
times, durations with numbers, any of them with text) loads as text; typed
dates in a text column or the header row read as calendar text.
Error cells (`#DIV/0!`, `#N/A`, ...) load as nulls in every column type and do
not affect inference; each import logs a warning naming every column with
error cells and its count, and `read_excel_from_buffer_with_report` /
`read_excel_to_dataframe_with_report` return the same per-column counts as an
`ExcelImportReport`. Pipeline Excel sources read through the same importer.
Both APIs accept single-column worksheets and share one header policy: they
skip single-cell title rows in wider worksheets before selecting the tabular
headers, then build columns through the same inference and materialization code.
Empty and header-only worksheets return import errors in both APIs, including
builds with debug assertions enabled.

CSV sources are read as UTF-8, and a UTF-8 byte order mark is skipped. Input that
opens with a UTF-16 or UTF-32 byte order mark fails with a message to convert it
to UTF-8 first, in the eager, async, and streaming readers, instead of loading as
NUL-padded text under a replacement-character header.

Other encodings are not detected. A Latin-1 or Windows-1252 CSV fails in every reader (eager, `--no-lazy`, cached, and streaming) with `invalid utf-8 sequence`, names no row or byte offset, and publishes nothing; `seaglass-cli` appends a `Hint:` with an `iconv -f WINDOWS-1252 -t UTF-8` command. Re-encode the file to UTF-8 before the run.

A file read as CSV that starts with a binary signature is refused by kind in the same readers: a Parquet file (`set input_format = "parquet"`), a ZIP container such as an `.xlsx` workbook or an `.xls` workbook (`set input_format = "excel"`), an Arrow IPC file (`set input_format = "arrow"`), and gzip, zstd, bzip2, or xz compression (decompress it first), for example `CSV input is not CSV text: it is a Parquet file; set input_format = "parquet"`. A Parquet or `.xlsx` file read as CSV used to publish its bytes as column names and cells with exit 0, which is easy to hit when `--input` swaps in a file of another format. A signature counts only when the start of the file is binary, so a text header such as `PAR1,PAR2` still loads.

CSV records end in LF or CRLF. A file whose first record ends in a bare carriage
return (CR-only, as Excel for Mac's "CSV (Macintosh)" writes) fails with a message
to convert the line endings, in the same readers, instead of loading as one long
header line with no rows. A carriage return inside a quoted field is data and does
not trigger this check.

Blank lines after the last record are not records: an extra final newline adds
no rows, in memory or streamed. A blank line between records still loads as a
row with every value null (a `,` line is a record of empty values either way), so
remove such lines, or filter the rows out, when they are not data. Every CSV
reader now warns when a physical blank record is present, including the
streaming source, and `validate` scans the input for the same condition; a
newline inside a quoted field is data and does not warn.

An empty `io.input_files` entry (`[""]`) fails before execution with
`Input file path must not be empty` (exit 3), and a blank `io.output_file`
counts as absent: the headless CLI and runner require a non-empty output path or
a `sink_endpoint` and stop with `file-driven runtime requires an output file in
the pipeline or request overrides`.

`io.input_files` and `io.output_file` are resolved against the process working
directory, not the pipeline file's directory (measured: a pipeline in `sub/` that
declares `input_files = ["in2.csv"]` loads the file only when the command runs
from `sub/`; running it from the parent with `-p sub/pipeline.ncl` reports
`Input file not found: 'in2.csv'`). `--input` and `--output` follow the same rule,
because they are command-line paths. Nickel imports use a different base: a
sibling `import "lib.ncl"` resolves relative to the pipeline file, and
`--lib-path`/`SEAGLASS_LIB_PATH` add directories for everything else.

Every `io.input_files` entry must be a local path. An `http://` or `https://` entry
is refused before execution with `Input file '<url>' is a URL; file inputs must be
local paths (remote sources use the pipeline's source_endpoint provider)` (exit 3);
remote sources belong in `io.source_endpoint`. (The entry used to pass the input
check and fail later with `audit receipt contains non-redacted material: raw URL is
present`, because the URL was published as a receipt artifact identity.)

When `io.input_files` lists several files, they are read in declaration order and
stacked into one input when they have the same column names (in any order) and
the same column types; otherwise the run fails with `Input schema mismatch in
'b.csv' at column 'v': expected Int64, found Float64` and publishes nothing. A
later file with a column the earlier files lack reports `expected no such column,
found Int64`, and one missing an earlier column reports `expected Int64, found no
such column`. Each
file infers its own types, so a column of integers in one file and decimals in
another is a mismatch. A file with no rows (a header-only CSV, whose columns would
all read as text) takes the other files' column types, so an empty export in the
list adds no rows instead of failing the run. A lone header-only CSV has no other
file to take types from, so its columns read as text and the CLI and `validate`
warn `CSV input '<file>' has no data rows; its columns read as text, so numeric
aggregations (sum, mean) and numeric comparisons fail — populate the file or
convert the column first`; `count`/`min` still work on the text columns. The warning is suppressed
when another file in the list has rows (the header-only file adopts its types),
and returns when every file in the list is header-only. A source-bounded streamed
run reads the same file through the chunked source and warns the same way.

`--input <FILE>` names the input, so it replaces the whole `input_files` list
rather than its first entry: with `input_files = ["a.csv", "b.csv"]`,
`seaglass-cli -p p.ncl --input c.csv` reads `c.csv` only. The override is read
with the declared `io.input_format` and is not re-sniffed: a CSV-declared
pipeline refuses a JSON override with the CSV/JSON message (exit 3), while a
Parquet-declared pipeline given a CSV or JSON override fails in the Parquet
reader (`Failed to read Parquet: ... A Parquet file must contain a header and
footer with at least 12 bytes`, exit 4) and publishes nothing. (It used to swap in
`c.csv` for `a.csv` and still concatenate `b.csv`, with no message.) The
override keeps the declared `io.input_format`: `--input data.json` on a CSV
pipeline is refused with `CSV input 'data.json' is a JSON document; set
input_format = "json"` (exit 3) instead of loading the document as one column.

`io.has_header` is a reading setting; with a non-CSV input the CLI warns `io.has_header =
false is ignored because the input format is not CSV` (adding `; the CSV sink always
writes a header anyway` when the output is CSV). `io.has_header = false` makes the CSV source name its columns `column_1`,
`column_2`, ... in file order; steps and rules address those names. The native CSV
sink always writes a header row, so a headerless input reads back with the
synthetic names as its header (a headerless output is not available from the
pipeline sink).

Quoted CSV header names are decoded with CSV's doubled-quote escape, so a header `"a""b"` names the column `a"b` and a copy writes it unchanged in both the in-memory and source-bounded streaming paths. Repeated decoded names use Polars' `_duplicated_<n>` suffix. CSV column types are inferred from the first 100 records. A later value that
contradicts the sampled type, such as `?` or `n/a` in a numeric column or a
fraction in an integer column, re-reads the input inferring every column from all
records, so the column widens to float or text instead of failing the load.
Source-bounded streaming keeps the sampled types and rejects such a value with a
message to rerun without `--enable-streaming`.

A column whose sampled records hold a number written with leading zeros (`01234`,
`007`, `-05.5`) is read as text, so ZIP codes, account numbers, and phone numbers
keep their zeros through a pass-through; `ToInt` or `ToFloat` converts such a
column when numbers are wanted. Only the sampled records are checked, as with type
inference, so a zero-padded value that first appears later still reads as a number.

`seaglass-cli validate` decodes a declared CSV header and refuses an empty column name
(exit 3): every sink rejects an empty output name, and a transformation cannot address an
empty column to rename or remove it. A header that repeats a column name loads the repeat
under a new name: the
second `id` becomes `id_duplicated_0` (the third `id_duplicated_1`), so steps,
rules, and the output name the first `id` only. Pipeline runs log `CSV input
'orders.csv' repeats the column name 'id'; the repeat loads as
'id_duplicated_0' ...` in both the in-memory and source-bounded streaming
paths; rename the column in the file to keep both under meaningful names.

Headers that differ only by surrounding whitespace are preserved verbatim; `seaglass-cli`
warns with both names so transformations can address them exactly as written.

A file that already has columns `id` and `id_duplicated_0` is not a duplicate: the
warning compares the raw header names before Polars renames anything, so a deliberately
suffixed column is left alone.

A pipeline run refuses a CSV record with more fields than the header, usually a
value with an unquoted delimiter such as `3,Elm St, Apt 9`, and names its line:
`Failed to read CSV: line 5 has 3 fields but the header has 2; quote values that
contain the delimiter ',', or set io.delimiter to the file's separator`. Lines
count from 1 at the header and include the line breaks inside quoted values.
Source-bounded streaming names the line when the record is among the sampled
first records and otherwise reports the same text without a line. (The
`FileImportService` detection described below tolerates such records instead.)

`ExcelImportLimits.max_rows` includes header rows. Zero row or column budgets
reject nonempty worksheets with import errors, including in debug builds.

BIFF8 `.xls` containers are validated before parsing: a truncated upload, or one
whose DIFAT/FAT/directory/stream chains point outside the file, returns an import
error instead of reaching calamine. The path API also honors `sheet_name` for
`.xls`; an unknown sheet name is an error rather than a silent first-sheet read.

A mapped JSON source (`json_row_pointer` plus `json_column_paths`) reports a bad
pointer as a dotted path — `JSON row pointer must select an array: data.rows`,
`Missing mapped JSON column path for column 'id': profile.name` — because audit
receipts withhold any diagnostic that looks like it holds an absolute path, and a
pointer written as `/data/rows` hid the cause behind
`redacted:sensitive_diagnostic`.

`io.excel_sheet_name` names the tabular sheet in both directions. A `.xlsx` sink
writes that sheet name — on the in-memory path and the source-bounded streaming
path alike (an empty name means the default `Sheet1`) — and a BIFF8 `.xls` sink
names its single sheet the same way, keeping its historical default `Data` when
none is set. `validate` refuses a name Excel cannot store — longer than 31
characters or containing any of `[]:*?/\` — with `Invalid Excel sheet name: ...`
before the run starts. An import whose `io.excel_sheet_name` is not in the
workbook fails with `Worksheet 'Nope' not found; available sheets: 'Data'` (the
BIFF8 reader says `Sheet 'Nope' not found; ...`), so the typo and the real names
appear together. The `Export` transformation writes its default sheet
(`Sheet1` for `.xlsx`, `Data` for `.xls`); it has no sheet-name parameter.

CSV auto-detection (`detect_csv_format`, `read_csv_with_auto_detection`) chooses
the separator, quote, and escape jointly, as CleverCSV does: each candidate
(separators `,` `;` tab `|` `:` space; quotes `"`, `'`, or none; a backslash
escape when the sample contains one) parses the first 100 nonblank logical
records (within the first MiB) with a quote-aware parser, and scores row-length
consistency times the share of cells that read as numbers, booleans, dates,
times, URLs, e-mail addresses, plain text, or cleanly quoted fields. A
separator or newline inside a quoted field therefore never adds a column or a
row, and header detection, column type metadata, `rows_analyzed`, and
`characteristics` read the chosen dialect's parsed records. A quote that never
opens a field in the sample is reported as `None`. The separator and quote
confidences are the winner's margin over the best differently parsing
alternative, so an ambiguous sample reports an overall `confidence` of at most
0.5; the separator confidence is zero when no record has a second field.
Polars has no escape character, so a detected backslash escape only shapes
detection.

Ragged CSV records are tolerated. A textual first record stays the header when a
later record carries extra fields, a candidate delimiter with no occurrence in
the sample cannot outrank the separator that does appear, and the returned
detection result describes the DataFrame actually read: `columns_detected` and
`column_types` always match the frame width, with type entries derived from the
materialized dtypes for columns the sample never saw.

Native `FileImportService::import_file` uses that same detection for `.csv`
paths, so semicolon, tab, and pipe files import with their real separator
instead of arriving as a single column.

`FileExportService` retains atomic file publication for both JSON layouts.
Native `FileImportService::import_file(path, None)` detects `.json`, `.jsonl`,
and `.ndjson` case-insensitively, then reads either exported array documents or
record streams by their content. An empty `.json` array imports as zero rows;
its source column schema cannot be recovered from `[]`.

The CLI `--validation-csv` report, validation-summary CSV export, and
`generate-data` CSV outputs also neutralize formula-leading text before CSV
encoding. Generated numeric columns retain negative numeric values. Report
columns use fixed headers; generated-data headers and backend-neutral runtime
table CSV headers use the same shared escape classifier as text cells. Original
DataFrame, generated spec, and runtime table/plan names remain unchanged.

When `FileExportService` is configured with `include_header = false`, it
applies the chosen policy to string cells only: an omitted hostile header does
not trigger `Reject` or an escaped-header collision.

The public `DataFrameConversions::to_csv_export` and
`BatchConverter::to_csv_exports` helpers return `Exported<String>` with
`csv_formula_policy = Some(Escape)`; the `seaglass-types` facade preserves the
same result. `FileExportService` file and string results carry the selected
`Escape`, `Preserve`, or `Reject` policy on successful CSV exports (a rejected
export has no successful result). The platform-core `serialize_csv_download`
result and `plan_download_payload(Csv)` plan expose the fixed `Escape` policy.
Generated CSV bytes also carry `Escape`; the CLI writes that value into
`--summary-json`. Validation report payloads, validation-summary exports, and
the web export results expose their policy; the CLI `--validation-csv` success
message reports it. The daemon's CSV HTTP response includes
`x-seaglass-csv-formula-policy: escape`. Non-CSV export results use `None`.

Direct pipeline CSV helpers (`dataframe_to_csv[_with_delimiter]`,
`write_csv_file`, `save_output_async`, and
`ExportOperations::export_as_csv`) return `Exported<String>` or `Exported<()>`
with the successful CSV policy. Generic pipeline wrappers (`save_output`,
`write_dataframe_to_file`, and `write_planned_dataframe_to_file`) propagate
`Some(Escape)` for CSV and `None` for other formats; runtime's Polars adapter
forwards that result too. The async mixed-format writer reports `None` for
non-CSV outputs. Native lazy Parquet export reports `None`; its browser
fallback writes CSV and reports `Escape`, matching the emitted bytes. The
backend-neutral runtime `render_runtime_table_csv` and
`save_runtime_table_output` also return this metadata; the runtime renderer
escapes text cells before bounded encoding, but keeps typed negative numbers.
`ExportSink::export` returns `Result<Exported<()>, ExecutorError>`; successful
direct CSV calls expose their `csv_formula_policy`, but do not create an
execution receipt. Native/browser download effect adapters that return only
`Result<()>` still cannot pass policy metadata back directly. An execution
receipt's `plan.csv_formula_policy` records `Escape` only when the **primary**
planned sink is a native or streaming CSV file sink. Successful CSV
export-transformation side effects are separately recorded in `export_effects`
on success and on failure after prior publication. Do not infer their
provenance from the primary plan policy.

CSV bytes themselves have no embedded policy comment: callers retaining only a
file, raw bytes, or an API's content field cannot infer the applied policy.
Native download adapters returning only `Result<()>` do not return a plan;
inspect `DownloadPayloadPlan` before handing it to an effect-only adapter.

## Explicit non-tabular boundaries

YAML and TOML are not product pipeline I/O formats for this matrix. External nested JSON and XML require explicit paired selectors; there is no implicit document flattening or arbitrary XML schema discovery.

Mapped-source details: a mapped JSON pointer that is absent from a row fails
closed and names the 1-based data row (`Missing mapped JSON column path for
column 'id': id (data row 2)`), and an explicit JSON `null` stays null. A mapped
XML row maps only the simple child elements named in `xml_column_paths`: child
text keeps its whitespace, a self-closing child maps to `""`, and a missing child
maps to null. Attributes, namespaces, nested content, duplicate mapped children,
and unmapped child elements are refused (`XML attributes and namespaces are not
supported`; `XML row contains nested, duplicate or unmapped content`).

## Browser and host authority

The browser file picker consumes user-granted `File`/`Blob` bytes (16 MiB
limit), not a filesystem path. Its accept list includes CSV, flat `.json`,
`.jsonl`, and `.ndjson`, generated or explicitly mapped XML, and bounded
XLS/XLSX imports. Flat JSON record files use the shared format detector and
byte parser; browser JSON row-pointer/column mappings are offered only for
`.json` documents. Parquet browser imports and browser path-based file sinks
are not available. Browser file bytes are loaded through the undoable
file-load command.

Headless `seaglass-run --provider-root <directory>` can authorize a native local-file `io.source_endpoint` / `io.sink_endpoint` with provider `seaglass-local-file`, endpoint `read_local_artifact` / `write_local_artifact`, and relative `path` plus `format = "parquet"` parameters. The pipeline only requests an endpoint; it cannot grant a root. Sources read bounded inline Parquet, sinks publish new Parquet artifacts without overwriting. The headless host bounds each local-provider artifact at 64 MiB and 1,000,000 rows
with a path of at most 512 bytes: a larger file is denied before parsing (`artifact
exceeds max_payload_bytes`), and a Parquet file declaring more rows fails with
`provider Parquet declared rows or decoded expansion exceed host policy`.

A sink whose artifact already exists is refused with `local provider sink refuses an existing artifact; it publishes new files only` (it used to surface the bare `File exists (os error 17)` from the publishing hard link). Provider streaming, arbitrary network/credential authority, and public-production connector claims are not implied. Receipts bind content digests to redacted endpoint identities.

Both endpoint receipts must match the canonical digest of the requested parameters. Sink
receipts must report canonical BLAKE3 digests for submitted and published bytes; the
local-file sink must attest that the published digest equals the submitted bytes.
A receipt rejected after dispatch prevents a successful execution/audit claim, but
cannot undo an artifact the provider already published.

On Unix, successful local-file publication syncs new parent directory entries,
the staged file, and its containing directory before the provider acknowledges
the write. A directory sync failure after linking can leave the artifact
visible without a success receipt; create-only writes must not be retried
blindly.

Grant only operator-trusted roots. Parquet footer-size preflight is not a hard decompression-memory sandbox against forged metadata; same-UID mutation of a granted directory and bind mounts also remain outside the local adapter's path-confinement guarantee.

## Evidence and checks

- Runtime matrix tests: `cargo test -p seaglass-pipeline --test pipeline_io_matrix`
- Bounded native JSON sink shape/readback: `cargo test -p seaglass-pipeline --test data_format native_json_sink_shape_follows_output_extension`
- File-export service JSON document/line shape and readback: `cargo test -p seaglass-data-io --lib services::operations::sink::tests::`
- Native JSON file-export/import auto-detection, string, and zero-row round-trip: `cargo test -p seaglass-data-io --lib exported_json_paths_and_strings_import_with_null_scalar_cells`
- Daemon JSON HTTP array response: `cargo test -p seaglass-daemon --lib json_http_response_is_one_array_document`
- Explicit streaming JSON shape/readback: `cargo test -p seaglass-pipeline --test streaming streaming_json`
- File-format dogfood gate: `scripts/check-dogfood-file-format-matrix.sh`
- Tabular source/sink Cairn change: `.cairn/archive/2026-05-22-promote-native-excel-tabular-io`

When updating support claims, update this matrix, the executable runtime matrix, and any dogfood support row in the same change.
