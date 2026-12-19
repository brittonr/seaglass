# CLI output publication

Seaglass uses product-owned classes for selected CLI file outputs. The pure planner selects the payload limit, replacement policy, final mode, and required durability. The CLI shell performs the file-system work.

## Active classes

| Class | Current callers | Replacement | Final mode | Payload bound | Required completion |
| --- | --- | --- | --- | --- | --- |
| Private receipt | CLI and headless audit receipts | Replace | `0600` | 64 MiB | File and parent directory synchronized |
| User export | `generate-data` CSV and optional JSON summary; `convert` file output with `--overwrite` | Replace | `0644` | 1 GiB | File and parent directory synchronized |
| New user export | `new` templates; `convert` file output without `--overwrite` | Refuse an existing destination atomically | `0644` | 1 GiB | File and parent directory synchronized |

The shell stages complete bytes in the destination directory. It applies the class mode, synchronizes the stage, renames it, and synchronizes the parent directory. A required synchronization failure is an error. The error states whether this attempt committed the destination and whether durability is unknown.

The Linux and Android policy uses the pinned `durable-file-publication` revision. Other platforms fail before mutation because they do not have a reviewed CLI output policy.

## Deferred output paths

The following output paths keep their existing behavior until a separate migration proves byte and error compatibility:

- `.sg` save output uses command-specific errors.
- mapping templates and converted mappings share mapping-specific output contracts.
- headless status reports need a separate visibility and permission decision.
- executor and `DataWriter` outputs can stream large data and are not one-buffer CLI publications.

Private application state continues to use `seaglass-platform` private-state publication. It is not a user-export policy.

## Destination admission

One command can publish several files. `seaglass-cli` accepts `--output`, `--save-sg`, `--validation-report`, `--validation-csv`, `--audit-receipt`, and `--log-file`; `seaglass-run` accepts `--output`, `--report-json`, and `--audit-receipt`; `generate-data` accepts `--out` and `--summary-json`. Each command rejects two requests that name the same destination entry with exit 3, naming both, instead of letting the later writer replace the earlier file. Dry runs reject the same aliases because they preview the real invocation. `seaglass-run --report-json -` writes stdout and takes part in no comparison.
`-` means stdin/stdout only for `convert` and `seaglass-run --report-json`; every
other file flag
(`--output`, `--save-sg`, `--validation-report`, `--validation-csv`,
`--audit-receipt`, `--log-file`, `--input`, `generate-data --out`/`--summary-json`)
refuses it with exit 3 (`--output '-' is not stdin/stdout here; pass a file
path`) instead of creating a file named `-` while the operator watches stdout.

`--save-sg` writes the pipeline that ran: `--input` and `--output` overrides are
recorded in the document, and the file is also written after a failed execution and
during `--dry-run`, because the pipeline artifact does not depend on execution
results. A run that stops before the pipeline loads writes no `.sg`: a missing
pipeline file (exit 2), a parse error (exit 3), or a missing input file (exit 2)
leaves the destination untouched. The bytes are deterministic for the same pipeline. The flag always writes
packed Preserves, so a target whose extension names another pipeline format is
warned about: `--save-sg saved.ncl` logs `--save-sg 'saved.ncl' writes an Automerge
.sg document, but the loader reads '.ncl' as another format; name the file
'saved.ncl.sg' or end it in '.sg'`, because that file then fails to load as Nickel
(and a `.json` target fails to parse as JSON).

`convert` refuses an existing destination with exit 3 unless `--overwrite` is
passed, and the refusal is atomic (the create-only class), not a check followed by
a write. `convert` and `new` also refuse a destination that is an existing
directory, or a path under a parent that is a file, before reading or
serializing; `convert` reports a directory or file-parent input the same way. The run's artifact flags do not: `--save-sg`, `--validation-report`,
`--validation-csv`, `--audit-receipt`, and `seaglass-run --report-json` replace an
existing file on every run (measured: each rewrote a seeded file and exited 0),
while `--log-file` appends. Name them as per-run artifacts, not as files that
must be kept.

Destination parents differ. `--log-file` and `generate-data`'s `--out` and
`--summary-json` create a missing parent directory; every other destination
(`--output`, `--save-sg`, `--validation-report`, `--validation-csv`,
`--audit-receipt`, `--report-json`, `new`'s output, and `convert`'s output)
requires the parent to exist. `seaglass-cli validate` resolves an existing output parent and reports a symlink that escapes the working directory as `Output path rejected by policy: output path escapes the allowed output root` (exit 3), matching the sink; it also reports an output leaf that is a directory, including a symlink to one, as `output path is a directory`, and an existing output parent that is not a directory as `Output parent is not a directory: '<output>'`. A `--dry-run` reaches the same leaf refusal (after writing `--save-sg`, as a failed run does) instead of reporting a clean preflight. A non-dry run reports an existing output parent that is a file, or a parent symlink escaping the working directory, before executing rows with the same messages and hint. A missing parent stays an execution-time refusal. `--output` is refused before execution with `output parent is
unavailable inside policy root` (exit 4), while a report, receipt, or `.sg`
parent that is missing is discovered after the rows ran: the command exits 1
with the primary output already published. Create the directory first when
scripting those artifacts.

A published file also may not replace a file the same invocation reads. `seaglass-cli` and `seaglass-run` protect `--input`, `--pipeline`, and the loaded pipeline's declared input files; `generate-data` protects `--schema` and `--pipeline`; `convert` protects its input file when both paths are files. A request such as `--validation-csv input.csv` exits 3 with a diagnostic naming the writer and the protected file, because a report, receipt, `.sg` document, summary, or log line would otherwise destroy the data or definition it was produced from. `--output` is the exception for input *data*: replacing a declared input file in place stays possible, but only with the explicit `--overwrite` the output sink already requires. A run that does this warns that the source data is being replaced; relative, `..`, and symlinked spellings of the same path compare canonically, so the warning follows the file rather than the spelling. `--input` replaces the declared list before admission, so a path that only the un-overridden document named is not a protected source for that invocation (`--save-sg in.csv` beside `--input other.csv` is allowed and writes the document over `in.csv`); the file named by `--input` is protected. The pipeline file itself is never replaceable — `-o p.json --overwrite` exits 3 with `--output must not replace the --pipeline file 'p.json'`, because writing rows over the definition would destroy it mid-run. `seaglass-run` rejects before writing its failure report or receipt, since those would be published to the colliding path.

Enabled `Export` transformations are checked at the same boundary once the pipeline loads: an `output_path` that resolves to the pipeline definition or to a CLI artifact (`--save-sg`, validation reports, the audit receipt/report JSON, or `--log-file`) is refused with exit 3 before execution. An Export over a declared input data file warns; an Export over the primary output is allowed because the sink replaces the copy the Export just wrote.

Explicit flags are compared before anything is created, including the log file. A pipeline's own `output_file` and input files are compared once the pipeline loads, and its output only when `--output` is absent. A `--log-file` that aliases one of them is already open by then, so the rejection also restores the file to the bytes it held before this run opened it: a rejected invocation leaves the input (or any pre-existing log) exactly as it was.

Identical paths collide without touching the filesystem. Otherwise parent directories resolve (relative paths, `..`, symlinked directories) while the final name stays unresolved, because publication replaces the leaf entry instead of following its symlink: distinct leaf names remain valid even when one is a symlink to the other. An artifact flag whose path ends in a separator (`--save-sg x/`) is refused with
`--save-sg must name a file, not a directory 'x/'`: `Path::file_name` ignores the
trailing slash, so the writer used to create a file named `x` (or fail with `Is a
directory`).

An artifact flag that names an existing directory is refused before anything runs
(`--save-sg must name a file, not a directory 'reports'`, exit 3), instead of
failing later with `destination not committed: Rename`; `--output` keeps the sink's
own `output path is a directory` refusal (exit 4).

The writers that open the existing file in place instead of replacing its leaf entry resolve the leaf: `--log-file` (appends) and `--validation-report`/`--validation-csv` (truncate), so a leaf symlink writes through to its target and the admission compares the target. A log file or report symlinked to the input or the pipeline is refused (`--log-file must not replace the pipeline input file 'in.csv'`), and the log file's target is restored to its earlier bytes. A symlinked destination outside the run's files still receives the write. The check is a point-in-time admission. It does not lock the filesystem or detect hard links.

## Claims

One successful publication proves complete final bytes and successful file and parent synchronization for that destination attempt. It does not prove multi-file atomicity, unrelated-process exclusion, portable behavior on unsupported platforms, or universal power-loss safety.
