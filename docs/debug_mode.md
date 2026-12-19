# Debug and logging controls

What `seaglass-cli` offers for seeing more, or less, of a run. Each control below was exercised against the built binary.

## Console log

The CLI prints `tracing` events to **standard output**. The level comes from, in order:

| Setting | Console level |
| --- | --- |
| `RUST_LOG=<filter>`, when it parses | Whatever the filter says: `RUST_LOG=warn` hides the info events, `RUST_LOG=seaglass_pipeline=debug` shows debug events from one crate. It replaces the level `-v` would choose |
| `-v`, `--verbose` | `debug` |
| neither | `info` |

`validate` installs the same console logger from its own `-v`, so `validate -v` shows its debug
events. `-d`/`--debug` is separate: it emits the `Debug mode enabled via CLI flag` line and does
not raise the level on either the run or `validate`; use `-v` (or `RUST_LOG`) for debug events.

A `RUST_LOG` value that does not parse is ignored (the level then comes from `-v` or the default).
A value that parses as a target directive is honored even when no Seaglass target matches it, so
`RUST_LOG=not-a-filter` silences the Seaglass events instead of being ignored. The Nix dev shell exports `RUST_LOG=info,seaglass=debug,...`, and `.cargo/config.toml` sets the same kind of value for `cargo run` when the variable is unset, so inside either one debug events from the Seaglass crates are always shown and `-v` changes nothing. Run `env -u RUST_LOG seaglass-cli ...` for the default levels.

Not every line is a log event. The `[FAST] ...` line, `Pipeline executed successfully`, the `Output shape: R rows x C columns -> file` line that `-v` adds, and the `--show-data-preview` table are printed directly, so a filter does not hide them.

At `info` a run logs the pipeline summary, one block per node, the `Execution plan: ...` line, row counts, and the first three output rows (columns whose names look like credentials print as `[REDACTED]`). A plain run emits a single debug event, `Pipeline execution started`, so that line and the `Output shape` line are all `-v` adds. `--track-memory` prints
`=== Pipeline Memory Report ===` with `Total memory usage:` and `Peak memory usage:` and one
`Memory:` line per node, also directly. A `--dry-run` executes no rows, so it prints no memory
report and says `--track-memory needs executed rows; --dry-run only plans, so no memory
report is printed`. A run that fails after execution still printed the report, because the
executor builds it. A source-bounded streamed run
returns no result table, so its `-v` line reads `Output shape: unknown rows x unknown
columns -> <file>`, matching the `Final rows: unknown (streaming sink wrote rows
incrementally)` summary; chunked-output compatibility keeps the real counts.

## Log file

`--show-data-preview` and `--profile` redact every cell of a column whose name looks
like a credential: the preview prints `[REDACTED]`, and the profile's `Min`, `Max`,
and `Top Value` do too while its `Nulls` and `Uniq` counts stay visible. The check is
a case-insensitive substring match on the column name against `password`, `passwd`,
`token`, `secret`, `api_key`, `apikey`, `private_key`, `authorization`, `cookie`,
`ssn`, `social_security`, `credit_card`, `card_number`, `cvv`, `cvc`, `pin_code`,
`pin_number`, `passport`, `iban`, `account_number`, `routing_number`, `national_id`,
and `bank_account`, so `user_passwd` and `apikey` match. ASCII separators are
read as `_`, so `Credit Card Number`, `credit-card`, and `API Key` match too. For the same reason a sensitive column's `Mean` is withheld and prints
`-` (a one-row mean is the value itself), so `-` there means "withheld", not
"no value". The short names `pin`, `otp`,
and `dob` match only as the whole column name (`mapping` and `shipping` stay visible
because a substring `pin` would hit them; `hotpot` stays visible for `otp`). Rename any
other short credential column to a recognized marker if it must be masked. The
executor's cast/parse diagnostics use the same list. A preview cell longer than 120 characters is
cut and ends with `…`, and control characters print as Rust-style escapes (`\u{1b}`,
`\n`) instead of reaching the terminal. A list or array cell prints as
`["a", "b"]` (the profile's `Top Value` form, with text quoted and nulls as
`null`), not Polars' internal `List(shape: ...)` dump. A profile's `-` means there is no value to show
(no rows, an all-null column, or a type without an ordering); a non-finite minimum,
maximum, or mean prints as `inf`, `-inf`, or `NaN` instead of disappearing.

`-l FILE`, `--log-file FILE` also writes the log to FILE, without colors, and keeps printing to the console. The validation summary (including each finding and its redacted value) is mirrored into the file under the `seaglass_cli::validation_summary` target, which the console leaves out so the summary is not printed twice; the final `Error: ...` line that ends a failed run is mirrored the same way under `seaglass_cli::error`. The mirror targets stay off the console even when `RUST_LOG` names them, so `RUST_LOG=debug` does
not print the summary twice. The final `Error:` line is mirrored only after the pipeline's artifact
admission runs; a failure before it (a missing `--pipeline` or `--input` file, a parse error) leaves
just the console line, because the log destination might alias an input the loader has not named yet.
The file therefore holds the failures the help text promises after admission: the first line is written
before the run, so a destination that cannot take it (for example `/dev/full`) stops the
run with exit 1 (`Error: Failed to setup logging to '<file>': No space left on device`)
and publishes nothing, and a failure that starts mid-run ends an otherwise successful run
with exit 1 (`Error: Failed to write the log file '<file>': <reason>`) instead of
reporting success with lines missing. The file's level is `RUST_LOG` or `info`; `-v` does not raise it. The two mirror
targets are the exception: they are written to the file at their own levels even when
`RUST_LOG=warn` or `off` filters ordinary events, so a quiet run still leaves the
validation summary and the final `Error:` line in the file. Each run **appends** to FILE; the file is never truncated, so a batch loop that reuses one path keeps every run's lines (each starts with its own timestamp). Delete the file to start a new log.

## `--debug`

`-d`, `--debug` on a pipeline run logs one event, `Debug mode enabled via CLI flag`, and changes nothing else. `validate --debug` prints nothing, because the `validate` command never installs the log subscriber that would show the event.

## `SEAGLASS_DEBUG`

When a command fails, the CLI adds `Debug info: category=<category>, recoverable=<true|false>` after the error and its suggestions if `SEAGLASS_DEBUG` is set. Only presence matters: `SEAGLASS_DEBUG=false` and an empty `SEAGLASS_DEBUG=` enable it too.

## What is not there

- No per-node trace of rows, memory, cache hits, or timings, and no before/after data samples.
- No behavior behind `--features cli-debug`: the feature is declared, and no code is conditional on it. The `debug` hooks in `seaglass-pipeline/src/debug.rs` are no-ops.
- No web debug panel. The `seaglass-web` `debug` feature makes the web shell emit render, command-failure, and state-observation events through `tracing`. `component-styles.css` still carries `.debug-overlay` rules, but no component renders them, and `SEAGLASS_ENABLE_DEBUG_OVERLAYS` sets a flag that nothing reads.
