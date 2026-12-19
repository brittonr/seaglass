# Schema/type discovery

This document defines the local metadata contract for searching Seaglass runtime surfaces by schema, target type, and content-addressed pipeline artifacts.

The executable contract lives in `seaglass-types::pipeline::schema_type_discovery`.

## Scope

Schema/type discovery is pure metadata over already-known runtime surfaces. A shell may build a catalog from registries, artifact indexes, transcript fixtures, or validation libraries, but the discovery contract itself does not:

- execute transformations,
- load persisted artifacts,
- query connector catalogs,
- inspect credentials,
- perform network I/O,
- decide artifact freshness by itself.

## Catalog records

`SchemaTypeDiscoveryCatalog` groups four searchable families:

1. `transformations` — transformation id, display name, input compatibility, optional output schema, and optional transformation fingerprint.
2. `produced_tables` — artifact id, pipeline fingerprint, optional node fingerprint, output schema, optional validation report type, and provenance/freshness status.
3. `validation_rules` — validation rule id, target type, optional required schema, and optional validation fingerprint.
4. `transcript_examples` — transcript id, pipeline artifact fingerprint, optional input schema, and optional output schema.

All table schemas use stable logical column types. Logical type names are lowercase identifiers beginning with an ASCII letter and may continue with lowercase letters, digits, `_`, `-`, `.`, or `:`. The catalog supports two transformation input compatibility forms:

- `RequiresColumns(schema)` — the candidate input schema must contain each required column with the same logical type.
- `AnyTable` — the record is broadly applicable and detailed validation remains runner-owned.

## Required validation

`SchemaTypeDiscoveryCatalog::validate()` rejects:

- unsupported catalog schema versions,
- duplicate transformation, artifact, validation, or transcript ids,
- missing record ids/names/status fields,
- empty table schemas,
- missing or malformed logical type identifiers,
- duplicate column names within a schema,
- unknown DTO fields in JSON or Preserves projections.

## Search behavior

Pure helper methods provide the release-facing search contract:

- `transformations_for_input_schema(...)` filters compatible transformations.
- `produced_tables_for_output_schema(...)` filters artifacts whose output schema contains the requested columns/types.
- `produced_artifacts_for_validation_report_type(...)` filters artifacts carrying a requested validation report type.
- `validation_rules_for_target_type(...)` filters validation rules by stable target type.
- `transcript_examples_for_pipeline_artifact_fingerprint(...)` filters executable transcript examples by pipeline artifact fingerprint.

Transcript examples are validated as catalog members so tools can include executable examples alongside transformation, artifact, and validation-rule search results.

## Operator index CLI

`seaglass-cli schema-discovery` exposes the catalog as a metadata-only operator index. It reads one bounded `SchemaTypeDiscoveryCatalog` file as JSON (`.json`), Preserves text (`.pr`), or canonical packed Preserves (`.prb`), converts it to the same in-memory DTO, validates it with the pure catalog rules above, runs exactly one query selector, and prints deterministic JSON with:

- `schema_version` — operator-index report schema version,
- `query_kind` — the selector used,
- `match_count` — number of matching catalog records,
- `matches` — matching transformation, artifact, validation-rule, or transcript records.

Supported selectors:

```sh
seaglass-cli schema-discovery --catalog catalog.json --input-schema input-schema.json
seaglass-cli schema-discovery --catalog catalog.json --output-schema output-schema.json
seaglass-cli schema-discovery --catalog catalog.pr --validation-report-type quality-report
seaglass-cli schema-discovery --catalog catalog.prb --validation-target-type table
seaglass-cli schema-discovery --catalog catalog.json --pipeline-artifact-fingerprint blake3:pipeline
```

Exactly one selector is required. `--input-schema` and `--output-schema` read a bounded, validated `DiscoveryTableSchema` JSON file; the other selectors match string fields already present in the catalog. JSON remains the compatibility default for catalog paths without a Preserves extension, and report output remains JSON for every input encoding. One leading UTF-8 BOM is ignored for JSON catalogs, table-schema files, and Preserves text catalogs; packed Preserves bytes are unchanged.

The checked-in contract is `schemas/preserves/schema-discovery-catalog.prs`. `seaglass-types::pipeline::schema_type_discovery` owns pure bounded text/packed adapters; encoding returns in-memory text and canonical packed bytes and performs no implicit writes. `seaglass-preserves` supplies the shared explicit parser budgets and canonical packed codec. The official schema compiler is not available in this environment, so conformance is checked deterministically against the selected Rust-owned DTO tokens with both positive and stale-schema fixtures; this is not claimed as source-to-metaschema compilation.

The command does not execute transformations, load produced artifacts, query connectors, inspect credentials, decide freshness, or schedule remote work. Artifact freshness is displayed only through the catalog-provided `provenance_status` value. Free-form Preserves Path queries are not supported; selectors remain the five documented deterministic query forms.

## Catalog and report example

A catalog file is one JSON object with `schema_version` and the four record
families. Every table schema is a `columns` list of
`{ "name", "data_type", "nullable" }` records (the logical type names are lower
case, as in `utf8`), and `input` is either `{ "RequiresColumns": <schema> }` or
`"AnyTable"`:

```json
{
  "schema_version": 1,
  "transformations": [
    {
      "transformation_id": "normalize-email",
      "display_name": "Normalize email",
      "input": {
        "RequiresColumns": {
          "schema_fingerprint": null,
          "columns": [{ "name": "email", "data_type": "utf8", "nullable": false }]
        }
      },
      "output_schema": {
        "schema_fingerprint": null,
        "columns": [{ "name": "email_normalized", "data_type": "utf8", "nullable": false }]
      },
      "transformation_fingerprint": "blake3:transform"
    }
  ],
  "produced_tables": [
    {
      "artifact_id": "artifact.customers-normalized",
      "pipeline_fingerprint": "blake3:pipeline",
      "node_fingerprint": "blake3:node",
      "output_schema": {
        "schema_fingerprint": null,
        "columns": [{ "name": "email_normalized", "data_type": "utf8", "nullable": false }]
      },
      "validation_report_type": "quality-report",
      "provenance_status": "fresh"
    }
  ],
  "validation_rules": [
    {
      "validation_rule_id": "validation.required-email",
      "target_type": "table",
      "required_schema": {
        "schema_fingerprint": null,
        "columns": [{ "name": "email", "data_type": "utf8", "nullable": false }]
      },
      "validation_fingerprint": "blake3:validation"
    }
  ],
  "transcript_examples": [
    {
      "transcript_id": "transcript.customer-cleanup",
      "pipeline_artifact_fingerprint": "blake3:pipeline",
      "input_schema": {
        "schema_fingerprint": null,
        "columns": [{ "name": "email", "data_type": "utf8", "nullable": false }]
      },
      "output_schema": {
        "schema_fingerprint": null,
        "columns": [{ "name": "email_normalized", "data_type": "utf8", "nullable": false }]
      }
    }
  ]
}
```

`seaglass-cli schema-discovery --catalog catalog.json --validation-report-type
quality-report` prints one JSON report (`match_count` and `records` trimmed here):

```json
{
  "schema_version": 1,
  "query_kind": "validation_report_type",
  "match_count": 1,
  "matches": {
    "record_kind": "ProducedArtifacts",
    "records": [
      {
        "artifact_id": "artifact.customers-normalized",
        "pipeline_fingerprint": "blake3:pipeline",
        "node_fingerprint": "blake3:node",
        "validation_report_type": "quality-report",
        "provenance_status": "fresh"
      }
    ]
  }
}
```

The other selectors report `query_kind` `input_schema` / `output_schema`
(`record_kind: "Transformations"` / `"ProducedArtifacts"`), `validation_target_type`
(`"ValidationRules"`), and `pipeline_artifact_fingerprint` (`"TranscriptExamples"`).
A selector that matches nothing still exits 0 with `"match_count": 0` and an
empty `records` list.

## Connector operator guidance boundary

Connector schema discovery guidance is published through the connector readiness summary, not through this metadata-only CLI. S3, HTTP/webhook, and Postgres guidance names the accepted bounded shape, unsupported breadth, drift-denial class, and hash-only receipt fields for their connector-local support slices. Denied connector discovery requests must fail before live clients read or write external state, and diagnostics must use hashes or redacted labels rather than raw credentials, URLs, DSNs, SQL, object keys, headers, bodies, cookies, page tokens, private endpoints, or table data.

## Relationship to provenance

Produced table records must include the pipeline fingerprint and, when node-scoped, the node fingerprint that produced the artifact. The `provenance_status` field is shell-supplied display metadata; it must not override typed artifact provenance validation. A stale artifact can appear in search results only if the shell marks that status explicitly.
