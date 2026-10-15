# Executable Seaglass Transcripts

Seaglass transcripts are executable Markdown fixtures for examples, bug reports, and regression tests. They are intentionally a small workflow grammar, not a shell escape hatch or a new programming language.

## Markdown grammar

A transcript is an ordinary Markdown document with one or more fenced code blocks whose info string starts with `seaglass`:

````markdown
```seaglass[:modifier...]
command arg=value ...
assert.command expected-value
```
````

The runner ignores non-`seaglass` Markdown. `seaglass` stanzas execute in document order against one fresh transcript workspace, so pipeline state created in one stanza is visible to later stanzas. Re-running the same transcript with fixed inputs and capabilities must produce the same structured result.

## Modifiers

Modifiers are colon-separated in the fence info string:

- `:error` — the stanza is expected to return a structured error. The run records the expected failure and continues. If the stanza succeeds, the transcript fails.
- `:bug` — the stanza documents an acknowledged bug fixture. The failure is visible in results and may be excluded from release gates only by an explicit allowlist.
- `:hide` — successful command output may be omitted from the rendered transcript output. Failures, structured errors, assertion failures, and provenance mismatches remain visible.

Modifiers may be combined, for example `seaglass:error:hide`. Unknown, empty, or duplicate modifiers are grammar errors.

## Supported commands and assertions

The first token on each non-empty, non-comment line selects the command. This grammar validation is token-level: it rejects unsupported commands before execution, while argument parsing and semantic validation belong to the transcript runner. The initial supported set is intentionally narrow:

| Token | Argument form | Purpose |
| --- | --- | --- |
| `pipeline.new` | `<pipeline-id>` | Create/reset a named transcript pipeline in the workspace. |
| `input.csv` | `<input-id> <path> [schema=<schema-id>]` | Register a CSV input fixture by logical id and path. |
| `transform.add` | `<node-id> <transform-kind> [key=value...]` | Add a transformation node with deterministic arguments. |
| `validation.add` | `<target-id> <rule-kind> [key=value...]` | Add a validation rule to a node or pipeline. |
| `run` | `[key=value...]` | Execute the current pipeline and record receipt/fingerprint/provenance output. |
| `assert.output-schema` | `<target-id> <schema-expression>` | Assert a node or output schema. |
| `assert.rows` | `<target-id> <expected-count>` | Assert the row count for a node or output. |
| `assert.contains` | `<target-id> <stable-text>` | Assert rendered output or diagnostics contain stable text. |
| `assert.provenance` | `<field-path> <expected-fingerprint-or-value>` | Assert a provenance field such as pipeline, node, input, schema, report type, or execution-option fingerprint. |
| `assert.error` | `<code-or-field>` | Assert the structured error code/field from a `:error` stanza. |

Lines beginning with `#` inside a stanza are comments. Unsupported command tokens fail grammar validation before execution.

## Example

````markdown
```seaglass
pipeline.new customer-cleanup
input.csv customers data/customers.csv
transform.add normalize ToString column=name
run
assert.output-schema normalize name:string
assert.rows normalize 3
assert.provenance schema.fingerprint blake3:...
```

```seaglass:error:hide
transform.add bad MissingTransform column=name
run
assert.error unsupported-transformation
```
````

## Execution contract

A transcript runner must:

1. Parse and validate all `seaglass` fences before running side effects.
2. Execute stanzas in order against one fresh workspace.
3. Preserve deterministic state between stanzas.
4. Record command results, assertions, fingerprints, and artifact provenance.
5. Fail closed on unsupported modifiers, unsupported commands, unexpected success in `:error` stanzas, assertion failures, and provenance mismatches.
6. Keep `:hide` cosmetic only: it may hide successful noise but never hides failures.

## Runner fixture coverage

`seaglass-script-tools::transcript_runner` provides a deterministic fixture runner for the transcript contract before the full runtime-backed runner exists. Its unit fixtures cover:

- successful workflow execution with output, assertion, and provenance events;
- `:error` stanzas that record expected structured failures and continue;
- wrong `assert.error` expectations as closed failures;
- unexpected success in a `:error` stanza as a closed failure;
- `:bug` stanzas that keep failures visible without counting as passing release behavior;
- `:hide` stanzas that suppress only successful noise while preserving failures;
- state carried across ordered stanzas and deterministic replay from a fresh workspace;
- the user-facing example at `docs/fixtures/executable-transcripts/customer-cleanup.md`;
- the bug-report-style regression fixture at `seaglass-script-tools/fixtures/transcripts/unsupported-transform-bug-report.md`.
