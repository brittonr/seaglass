# Seaglass Mapping Feature Usage Guide

## Overview

Mappings describe source fields, target fields, transformations, parameters, output intent, and optional validation. Author mapping documents in Nickel. The mapping parser and runtime are separate from pipeline I/O and from the CLI shell.

No standalone customer mappings, sample rows, or mapping demonstrations are distributed. The snippets below describe API syntax and caller-owned files.

## CLI boundary

The public CLI does not expose `mapping validate`, `mapping generate`, `mapping execute`, or `mapping convert` subcommands. It declares a `--mapping` file option, but the current execution shell does not consume that option; passing it is not proof that a mapping has been applied. Use the mapping APIs or explicit pipeline transformations instead.

For an authored Nickel pipeline, the supported commands are:

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- validate --pipeline pipeline.ncl

cargo run -p seaglass-cli --bin seaglass-cli -- \
  --pipeline pipeline.ncl --input input.csv --output output.csv

# Executes the pipeline without saving output; this is not parse-only validation.
cargo run -p seaglass-cli --bin seaglass-cli -- \
  --pipeline pipeline.ncl --input input.csv --dry-run
```

Row previews require explicit `--show-data-preview` opt-in. Top-level `convert` converts pipeline formats; it is not a mapping-document conversion API.

## Authoring and parsing

`seaglass_mapping::MappingParser` provides these operations:

- `parse(content)` evaluates Nickel and validates the resulting document against the transformation registry.
- `parse_file(path)` reads and parses a caller-owned file on native targets.
- `parse_with_catalog(content, catalog)` uses an explicit transformation catalog.
- `parse_with_evaluator_and_catalog(content, evaluator, catalog)` makes both boundaries explicit.
- `generate_template(source_fields, target_fields)` returns Nickel source with the canonical mapping stdlib. Matched fields receive rename mappings; unmatched fields require author review.

The pipeline-free `seaglass_mapping_core::MappingCoreParser` supports explicit evaluator and metadata inputs. Use that boundary when a host must not initialize the global transformation registry.

A generated document has this shape:

```nickel
{
  metadata = {
    name = "My Mapping",
    version = "1.0",
    description = "Source-to-target field mapping",
  },
  source = { format = "csv" },
  target = { format = "csv" },
  mappings = [],
}
```

Populate `mappings` with the canonical stdlib returned by `generate_template`, or typed field mappings. A field mapping records `source_field`, `target_field`, and the registered transformation type, plus optional parameters, output mode, and `where_clause`. Do not assume lowercase aliases such as `upper` or `date_format` identify registered transformations. Query the actual registry:

```bash
cargo run -p seaglass-cli --bin seaglass-cli -- list-transformations
cargo run -p seaglass-cli --bin seaglass-cli -- contracts UpperCase
cargo run -p seaglass-cli --bin seaglass-cli -- contracts Mapping
```

## Planning and execution

`MappingTransformPlanner` translates typed field mappings into backend-neutral transformation intents or pipeline transformations. It preserves parameters, conditional scope, and output intent. Multiple source fields are restricted to the supported concatenation transformation; other transformations fail with a structured planning error.

`seaglass-mapping-runtime` owns runtime planning and execution. Keep parsing, validation, planning, and backend execution errors separate in the host's failure handoff. Schema format declarations do not grant host filesystem or connector authority.

The registered `Mapping` transformation has these parameter contracts:

| Parameter | Contract |
| --- | --- |
| `mapping_source` | `file` or `inline` |
| `mapping_path` | Required for `file`; the transformation core consumes resolved mapping content, not arbitrary filesystem authority |
| `mapping_content` | Required for `inline`; JSON serialization of the typed mapping document |
| `field` | Optional field selection; omit to apply the document mapping |

Inline JSON is a programmatic boundary, not the Nickel authoring format. Do not embed a path and assume the pure transformation core will open it. Resolve file I/O through the host-owned mapping loader/parser before executing the transformation.

## Validation and error handling

Validate source/target fields and registry parameter contracts before execution. Validate output types and conditional behavior against bounded caller-owned inputs. Include nulls, absent fields, invalid parameter types, multiple-source restrictions, and unsupported transformations in the failure checks.

For mapping validation policy and supported UI designs, see [Mapping feature design](MAPPING_FEATURE_DESIGN.md) and [Mapping UI design](MAPPING_UI_DESIGN.md). Those design documents are not promises that every proposed UI or CLI workflow is implemented.

## Troubleshooting

- **Unknown transformation:** query `list-transformations` and use the registered name.
- **Missing/invalid parameter:** query `contracts <Transformation>` and preserve the structured parameter error.
- **Missing field or type mismatch:** inspect the input schema and target/output intent before running.
- **Multiple source fields rejected:** use the supported concatenation contract rather than assuming all transforms accept lists.
- **CLI mapping apparently ignored:** `--mapping` is not wired to execution; use the explicit mapping API or authored pipeline transformation.

Use `--verbose` for console diagnostics and `--dry-run` for execution without output publication. A dry run can still process input; it is not parse-only validation. Keep exact revision, mapping source, pipeline configuration, redacted diagnostics, and platform information in a failure report. Avoid copying sensitive row payloads into logs.

## Performance and maintenance

Parse and validate a mapping once when reusing it. Keep transformation catalogs explicit in hosts with multiple registries. Prefer existing lazy backend execution and native format support; do not infer cost or format breadth from a mapping schema alone. Version metadata and document parameter/output changes so a later host can reproduce the same transformation intent.
