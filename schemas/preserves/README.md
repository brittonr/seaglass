# Seaglass Preserves Schemas

This directory owns reviewable Preserves Schema sources for selected durable interchange boundaries.

- `plugin-abi.prs` covers plugin manifests, provider metadata and capability declarations, operation and endpoint metadata, parameter schemas, table schemas, and sink write semantics.
- `validation-rules.prs` covers explicit rule collections, rule categories and severities, expressions, data-quality rules, cross-pipeline rules, metadata, collections, and dependencies.
- `mapping-document.prs` covers mapping metadata, endpoints, field references, transformation parameters, output modes, and mapping-owned validation configuration.
- `schema-discovery-catalog.prs` covers transformation, produced-table, validation-rule, transcript-example, table-schema, logical-type, identifier, and provenance-status metadata used by the bounded discovery selectors.
- Rust types and validation in `seaglass-registry-model::abi`, the rule/mapping owners, and `seaglass-types::pipeline::schema_type_discovery` remain authoritative for version acceptance, limits, domain facts, capabilities, endpoint rules, sink policy, and selector admission.
- `seaglass-preserves` owns bounded text/packed parsing, explicit versioned envelopes, and canonical packed bytes.

The schemas are not evidence that untrusted plugins are safe, arbitrary schemas are compatible, catalog provenance is fresh, discovery results are executable, or `.pr`/`.prb` values are supported as arbitrary tabular sources or sinks. Consumers must use the bounded adapters and retain the existing Rust admission checks. Native and browser tabular requests using Preserves extensions fail before materialization or file effects; [`docs/preserves-tabular-data-io.md`](../../docs/preserves-tabular-data-io.md) records the separate support matrix and the schema, projection, type, limit, platform, atomicity, and evidence gates required for any future table pilot. `preserves-schemac` is unavailable in the current validation environment, so checked-in source coverage uses deterministic selected-token conformance fixtures rather than a source-to-metaschema compilation claim.
