//! Schema/type discovery contracts for runtime-facing pipeline surfaces.
//!
//! The records in this module are pure searchable metadata. Runtime shells may
//! build indexes from them, but validation and filtering here do not inspect
//! files, query registries, load artifacts, or execute transformations.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[path = "discovery/preserves.rs"]
mod preserves;
pub use preserves::*;

/// Schema version for schema/type discovery records.
pub const SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION: u32 = 1;

/// Stable description of a table-like schema used for discovery filters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryTableSchema {
    /// Stable schema fingerprint when available.
    pub schema_fingerprint: Option<String>,
    /// Ordered columns that make up the table schema.
    pub columns: Vec<DiscoveryColumn>,
}

impl DiscoveryTableSchema {
    fn validate(&self, field: &'static str) -> Result<(), SchemaTypeDiscoveryError> {
        if self.columns.is_empty() {
            return Err(SchemaTypeDiscoveryError::EmptySchema { field });
        }

        let mut seen_columns = BTreeSet::new();
        for column in &self.columns {
            column.validate()?;
            if !seen_columns.insert(column.name.as_str()) {
                return Err(SchemaTypeDiscoveryError::DuplicateColumn {
                    column: column.name.clone(),
                });
            }
        }

        Ok(())
    }

    /// Validate an explicit query schema before using it as a selector.
    pub fn validate_query_schema(&self) -> Result<(), SchemaTypeDiscoveryError> {
        self.validate("query.schema")
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "nested slice iteration is not const on the pinned compiler"
        )
    )]
    fn contains_required_columns(&self, required: &DiscoveryTableSchema) -> bool {
        required.columns.iter().all(|required_column| {
            self.columns.iter().any(|candidate| {
                candidate.name == required_column.name
                    && candidate.data_type == required_column.data_type
            })
        })
    }
}

/// Stable column descriptor for schema/type discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryColumn {
    /// Column name exposed to users and tools.
    pub name: String,
    /// Stable logical type name, such as `utf8`, `int64`, `date`, or `decimal`.
    pub data_type: String,
    /// Whether null values are accepted.
    pub nullable: bool,
}

impl DiscoveryColumn {
    fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        if self.name.is_empty() {
            return Err(SchemaTypeDiscoveryError::MissingColumnName);
        }
        if self.data_type.is_empty() {
            return Err(SchemaTypeDiscoveryError::MissingColumnType {
                column: self.name.clone(),
            });
        }
        if !is_valid_logical_type(&self.data_type) {
            return Err(SchemaTypeDiscoveryError::InvalidColumnType {
                column: self.name.clone(),
                data_type: self.data_type.clone(),
            });
        }
        Ok(())
    }
}

fn is_valid_logical_type(data_type: &str) -> bool {
    let mut bytes = data_type.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    bytes.all(|byte| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'_' | b'-' | b'.' | b':')
    })
}

/// Schema compatibility used by discovery filters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscoverySchemaCompatibility {
    /// Input schema must contain every required column with matching logical type.
    RequiresColumns(DiscoveryTableSchema),
    /// Record is broadly applicable; caller or runner owns detailed validation.
    AnyTable,
}

impl DiscoverySchemaCompatibility {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "schema validation allocates typed diagnostics through non-const stable APIs"
        )
    )]
    fn validate(&self, field: &'static str) -> Result<(), SchemaTypeDiscoveryError> {
        match self {
            DiscoverySchemaCompatibility::RequiresColumns(schema) => schema.validate(field),
            DiscoverySchemaCompatibility::AnyTable => Ok(()),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "schema compatibility uses nested slice iteration that is not const"
        )
    )]
    fn matches(&self, input_schema: &DiscoveryTableSchema) -> bool {
        match self {
            DiscoverySchemaCompatibility::RequiresColumns(required) => {
                input_schema.contains_required_columns(required)
            }
            DiscoverySchemaCompatibility::AnyTable => true,
        }
    }
}

/// Transformation metadata that can be searched by input/output schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransformationDiscoveryRecord {
    /// Stable registry or built-in transformation identifier.
    pub transformation_id: String,
    /// Human-facing transformation name.
    pub display_name: String,
    /// Input schema compatibility contract.
    pub input: DiscoverySchemaCompatibility,
    /// Expected output schema, if known without executing the transformation.
    pub output_schema: Option<DiscoveryTableSchema>,
    /// Behavior fingerprint for the transformation definition, when available.
    pub transformation_fingerprint: Option<String>,
}

impl TransformationDiscoveryRecord {
    fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        validate_required("transformation_id", &self.transformation_id)?;
        validate_required("display_name", &self.display_name)?;
        self.input.validate("transformation.input")?;
        if let Some(output_schema) = &self.output_schema {
            output_schema.validate("transformation.output_schema")?;
        }
        Ok(())
    }
}

/// Produced table/artifact metadata that can be searched by schema/type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProducedTableDiscoveryRecord {
    /// Stable artifact identifier or content-addressed reference.
    pub artifact_id: String,
    /// Pipeline fingerprint that produced the artifact.
    pub pipeline_fingerprint: String,
    /// Node fingerprint that produced the table, when node-scoped.
    pub node_fingerprint: Option<String>,
    /// Produced output schema.
    pub output_schema: DiscoveryTableSchema,
    /// Validation report type carried by this artifact, when it is a report.
    pub validation_report_type: Option<String>,
    /// Freshness or provenance status exposed by the artifact index.
    pub provenance_status: String,
}

impl ProducedTableDiscoveryRecord {
    fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        validate_required("artifact_id", &self.artifact_id)?;
        validate_required("pipeline_fingerprint", &self.pipeline_fingerprint)?;
        validate_required("provenance_status", &self.provenance_status)?;
        self.output_schema.validate("artifact.output_schema")
    }
}

/// Validation rule metadata that can be searched by validation target type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationRuleDiscoveryRecord {
    /// Stable validation rule identifier.
    pub validation_rule_id: String,
    /// Target type, such as `table`, `column`, `row`, or a domain-specific target.
    pub target_type: String,
    /// Optional schema required by the validation rule.
    pub required_schema: Option<DiscoveryTableSchema>,
    /// Validation rule fingerprint, when available.
    pub validation_fingerprint: Option<String>,
}

impl ValidationRuleDiscoveryRecord {
    fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        validate_required("validation_rule_id", &self.validation_rule_id)?;
        validate_required("target_type", &self.target_type)?;
        if let Some(required_schema) = &self.required_schema {
            required_schema.validate("validation.required_schema")?;
        }
        Ok(())
    }
}

/// Transcript example metadata addressable by schema/type and pipeline artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranscriptExampleDiscoveryRecord {
    /// Stable transcript example identifier.
    pub transcript_id: String,
    /// Pipeline artifact fingerprint exercised by the transcript.
    pub pipeline_artifact_fingerprint: String,
    /// Input schema demonstrated by the transcript.
    pub input_schema: Option<DiscoveryTableSchema>,
    /// Output schema demonstrated by the transcript.
    pub output_schema: Option<DiscoveryTableSchema>,
}

impl TranscriptExampleDiscoveryRecord {
    fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        validate_required("transcript_id", &self.transcript_id)?;
        validate_required(
            "pipeline_artifact_fingerprint",
            &self.pipeline_artifact_fingerprint,
        )?;
        if let Some(input_schema) = &self.input_schema {
            input_schema.validate("transcript.input_schema")?;
        }
        if let Some(output_schema) = &self.output_schema {
            output_schema.validate("transcript.output_schema")?;
        }
        Ok(())
    }
}

/// Pure discovery catalog assembled by a runtime or tooling shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaTypeDiscoveryCatalog {
    /// Durable record schema version.
    pub schema_version: u32,
    /// Searchable transformation records.
    pub transformations: Vec<TransformationDiscoveryRecord>,
    /// Searchable produced table/artifact records.
    pub produced_tables: Vec<ProducedTableDiscoveryRecord>,
    /// Searchable validation rule records.
    pub validation_rules: Vec<ValidationRuleDiscoveryRecord>,
    /// Searchable transcript example records.
    pub transcript_examples: Vec<TranscriptExampleDiscoveryRecord>,
}

impl SchemaTypeDiscoveryCatalog {
    /// Validate that discovery records are complete and have stable identifiers.
    pub fn validate(&self) -> Result<(), SchemaTypeDiscoveryError> {
        if self.schema_version != SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION {
            return Err(SchemaTypeDiscoveryError::UnsupportedSchemaVersion {
                expected: SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }

        validate_unique(
            "transformation_id",
            self.transformations
                .iter()
                .map(|record| record.transformation_id.as_str()),
        )?;
        validate_unique(
            "artifact_id",
            self.produced_tables
                .iter()
                .map(|record| record.artifact_id.as_str()),
        )?;
        validate_unique(
            "validation_rule_id",
            self.validation_rules
                .iter()
                .map(|record| record.validation_rule_id.as_str()),
        )?;
        validate_unique(
            "transcript_id",
            self.transcript_examples
                .iter()
                .map(|record| record.transcript_id.as_str()),
        )?;

        for record in &self.transformations {
            record.validate()?;
        }
        for record in &self.produced_tables {
            record.validate()?;
        }
        for record in &self.validation_rules {
            record.validate()?;
        }
        for record in &self.transcript_examples {
            record.validate()?;
        }

        Ok(())
    }

    /// Search transformations compatible with an input schema.
    pub fn transformations_for_input_schema<'catalog>(
        &'catalog self,
        input_schema: &DiscoveryTableSchema,
    ) -> Vec<&'catalog TransformationDiscoveryRecord> {
        self.transformations
            .iter()
            .filter(|record| record.input.matches(input_schema))
            .collect()
    }

    /// Search produced tables that provide at least the requested output schema.
    pub fn produced_tables_for_output_schema<'catalog>(
        &'catalog self,
        requested_schema: &DiscoveryTableSchema,
    ) -> Vec<&'catalog ProducedTableDiscoveryRecord> {
        self.produced_tables
            .iter()
            .filter(|record| {
                record
                    .output_schema
                    .contains_required_columns(requested_schema)
            })
            .collect()
    }

    /// Search validation rules by stable validation target type.
    pub fn validation_rules_for_target_type<'catalog>(
        &'catalog self,
        target_type: &str,
    ) -> Vec<&'catalog ValidationRuleDiscoveryRecord> {
        self.validation_rules
            .iter()
            .filter(|record| record.target_type == target_type)
            .collect()
    }

    /// Search produced artifacts by validation report type.
    pub fn produced_artifacts_for_validation_report_type<'catalog>(
        &'catalog self,
        validation_report_type: &str,
    ) -> Vec<&'catalog ProducedTableDiscoveryRecord> {
        self.produced_tables
            .iter()
            .filter(|record| {
                record.validation_report_type.as_deref() == Some(validation_report_type)
            })
            .collect()
    }

    /// Search executable transcript examples by pipeline artifact fingerprint.
    pub fn transcript_examples_for_pipeline_artifact_fingerprint<'catalog>(
        &'catalog self,
        pipeline_artifact_fingerprint: &str,
    ) -> Vec<&'catalog TranscriptExampleDiscoveryRecord> {
        self.transcript_examples
            .iter()
            .filter(|record| record.pipeline_artifact_fingerprint == pipeline_artifact_fingerprint)
            .collect()
    }
}

fn validate_required(field: &'static str, value: &str) -> Result<(), SchemaTypeDiscoveryError> {
    if value.is_empty() {
        return Err(SchemaTypeDiscoveryError::MissingField { field });
    }
    Ok(())
}

fn validate_unique<'a>(
    field: &'static str,
    values: impl IntoIterator<Item = &'a str>,
) -> Result<(), SchemaTypeDiscoveryError> {
    let mut seen = BTreeSet::new();
    for value in values {
        if value.is_empty() {
            continue;
        }
        if !seen.insert(value) {
            return Err(SchemaTypeDiscoveryError::DuplicateId {
                field,
                value: value.to_string(),
            });
        }
    }
    Ok(())
}

/// Validation failures for schema/type discovery catalogs.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SchemaTypeDiscoveryError {
    /// The record schema version is unsupported.
    #[error(
        "unsupported schema/type discovery schema version: expected {expected}, actual {actual}"
    )]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },
    /// A required string field is empty.
    #[error("schema/type discovery field {field} is required")]
    MissingField { field: &'static str },
    /// A table schema has no columns.
    #[error("schema/type discovery table schema {field} must include at least one column")]
    EmptySchema { field: &'static str },
    /// A column name is empty.
    #[error("schema/type discovery column name is required")]
    MissingColumnName,
    /// A column type is empty.
    #[error("schema/type discovery column {column} is missing a logical type")]
    MissingColumnType { column: String },
    /// A column logical type is not a stable lowercase identifier.
    #[error("schema/type discovery column {column} has invalid logical type {data_type:?}")]
    InvalidColumnType { column: String, data_type: String },
    /// A table schema repeats a column name.
    #[error("schema/type discovery schema repeats column {column}")]
    DuplicateColumn { column: String },
    /// A record identifier is duplicated.
    #[error("schema/type discovery field {field} repeats id {value}")]
    DuplicateId { field: &'static str, value: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transformation_search_filters_by_required_input_schema() -> Result<(), String> {
        let catalog = sample_catalog();
        catalog.validate().map_err(|error| error.to_string())?;

        let compatible = catalog.transformations_for_input_schema(&customers_schema());
        let ids: Vec<&str> = compatible
            .iter()
            .map(|record| record.transformation_id.as_str())
            .collect();

        assert_eq!(ids, vec!["normalize-email", "profile-any-table"]);
        Ok(())
    }

    #[test]
    fn produced_table_search_filters_by_requested_output_schema() -> Result<(), String> {
        let catalog = sample_catalog();
        let matches = catalog
            .produced_tables_for_output_schema(&schema(vec![column("email_normalized", "utf8")]));
        let artifact_ids: Vec<&str> = matches
            .iter()
            .map(|record| record.artifact_id.as_str())
            .collect();

        assert_eq!(artifact_ids, vec!["artifact.customers-normalized"]);
        Ok(())
    }

    #[test]
    fn validation_rule_search_filters_by_target_type() -> Result<(), String> {
        let catalog = sample_catalog();
        let table_rules = catalog.validation_rules_for_target_type("table");
        let rule_ids: Vec<&str> = table_rules
            .iter()
            .map(|record| record.validation_rule_id.as_str())
            .collect();

        assert_eq!(rule_ids, vec!["validation.required-email"]);
        Ok(())
    }

    #[test]
    fn artifact_and_transcript_search_cover_report_type_and_pipeline_fingerprint(
    ) -> Result<(), String> {
        let catalog = sample_catalog();

        let report_artifacts =
            catalog.produced_artifacts_for_validation_report_type("quality-report");
        let artifact_ids: Vec<&str> = report_artifacts
            .iter()
            .map(|record| record.artifact_id.as_str())
            .collect();
        assert_eq!(artifact_ids, vec!["artifact.customers-normalized"]);

        let transcripts =
            catalog.transcript_examples_for_pipeline_artifact_fingerprint("blake3:pipeline");
        let transcript_ids: Vec<&str> = transcripts
            .iter()
            .map(|record| record.transcript_id.as_str())
            .collect();
        assert_eq!(transcript_ids, vec!["transcript.customer-cleanup"]);
        Ok(())
    }

    #[test]
    fn discovery_catalog_rejects_duplicate_ids_and_bad_schemas() -> Result<(), String> {
        let mut duplicate = sample_catalog();
        duplicate
            .transformations
            .push(duplicate.transformations[0].clone());
        assert_discovery_error(
            duplicate.validate(),
            SchemaTypeDiscoveryError::DuplicateId {
                field: "transformation_id",
                value: "normalize-email".to_string(),
            },
        )?;

        let mut empty_schema = sample_catalog();
        empty_schema.produced_tables[0]
            .output_schema
            .columns
            .clear();
        assert_discovery_error(
            empty_schema.validate(),
            SchemaTypeDiscoveryError::EmptySchema {
                field: "artifact.output_schema",
            },
        )
    }

    #[test]
    fn discovery_catalog_rejects_each_required_record_family_field() -> Result<(), String> {
        let mut bad_version = sample_catalog();
        bad_version.schema_version = 99;
        assert_discovery_error(
            bad_version.validate(),
            SchemaTypeDiscoveryError::UnsupportedSchemaVersion {
                expected: SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
                actual: 99,
            },
        )?;

        let mut missing_transformation_name = sample_catalog();
        missing_transformation_name.transformations[0]
            .display_name
            .clear();
        assert_discovery_error(
            missing_transformation_name.validate(),
            SchemaTypeDiscoveryError::MissingField {
                field: "display_name",
            },
        )?;

        let mut missing_pipeline_fingerprint = sample_catalog();
        missing_pipeline_fingerprint.produced_tables[0]
            .pipeline_fingerprint
            .clear();
        assert_discovery_error(
            missing_pipeline_fingerprint.validate(),
            SchemaTypeDiscoveryError::MissingField {
                field: "pipeline_fingerprint",
            },
        )?;

        let mut missing_validation_target = sample_catalog();
        missing_validation_target.validation_rules[0]
            .target_type
            .clear();
        assert_discovery_error(
            missing_validation_target.validate(),
            SchemaTypeDiscoveryError::MissingField {
                field: "target_type",
            },
        )?;

        let mut missing_transcript_pipeline = sample_catalog();
        missing_transcript_pipeline.transcript_examples[0]
            .pipeline_artifact_fingerprint
            .clear();
        assert_discovery_error(
            missing_transcript_pipeline.validate(),
            SchemaTypeDiscoveryError::MissingField {
                field: "pipeline_artifact_fingerprint",
            },
        )?;

        let mut duplicate_column = sample_catalog();
        duplicate_column.produced_tables[0]
            .output_schema
            .columns
            .push(column("email_normalized", "utf8"));
        assert_discovery_error(
            duplicate_column.validate(),
            SchemaTypeDiscoveryError::DuplicateColumn {
                column: "email_normalized".to_string(),
            },
        )?;

        let mut invalid_logical_type = sample_catalog();
        invalid_logical_type.produced_tables[0]
            .output_schema
            .columns[0]
            .data_type = "UTF 8".to_string();
        assert_discovery_error(
            invalid_logical_type.validate(),
            SchemaTypeDiscoveryError::InvalidColumnType {
                column: "customer_id".to_string(),
                data_type: "UTF 8".to_string(),
            },
        )
    }

    fn sample_catalog() -> SchemaTypeDiscoveryCatalog {
        SchemaTypeDiscoveryCatalog {
            schema_version: SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
            transformations: vec![
                TransformationDiscoveryRecord {
                    transformation_id: "normalize-email".to_string(),
                    display_name: "Normalize email".to_string(),
                    input: DiscoverySchemaCompatibility::RequiresColumns(schema(vec![column(
                        "email", "utf8",
                    )])),
                    output_schema: Some(schema(vec![column("email_normalized", "utf8")])),
                    transformation_fingerprint: Some("blake3:normalize-email".to_string()),
                },
                TransformationDiscoveryRecord {
                    transformation_id: "profile-any-table".to_string(),
                    display_name: "Profile any table".to_string(),
                    input: DiscoverySchemaCompatibility::AnyTable,
                    output_schema: None,
                    transformation_fingerprint: Some("blake3:profile".to_string()),
                },
                TransformationDiscoveryRecord {
                    transformation_id: "parse-amount".to_string(),
                    display_name: "Parse amount".to_string(),
                    input: DiscoverySchemaCompatibility::RequiresColumns(schema(vec![column(
                        "amount", "utf8",
                    )])),
                    output_schema: Some(schema(vec![column("amount_decimal", "decimal")])),
                    transformation_fingerprint: Some("blake3:parse-amount".to_string()),
                },
            ],
            produced_tables: vec![ProducedTableDiscoveryRecord {
                artifact_id: "artifact.customers-normalized".to_string(),
                pipeline_fingerprint: "blake3:pipeline".to_string(),
                node_fingerprint: Some("blake3:node".to_string()),
                output_schema: schema(vec![
                    column("customer_id", "utf8"),
                    column("email_normalized", "utf8"),
                ]),
                validation_report_type: Some("quality-report".to_string()),
                provenance_status: "fresh".to_string(),
            }],
            validation_rules: vec![ValidationRuleDiscoveryRecord {
                validation_rule_id: "validation.required-email".to_string(),
                target_type: "table".to_string(),
                required_schema: Some(schema(vec![column("email_normalized", "utf8")])),
                validation_fingerprint: Some("blake3:validation".to_string()),
            }],
            transcript_examples: vec![TranscriptExampleDiscoveryRecord {
                transcript_id: "transcript.customer-cleanup".to_string(),
                pipeline_artifact_fingerprint: "blake3:pipeline".to_string(),
                input_schema: Some(customers_schema()),
                output_schema: Some(schema(vec![column("email_normalized", "utf8")])),
            }],
        }
    }

    fn customers_schema() -> DiscoveryTableSchema {
        schema(vec![column("customer_id", "utf8"), column("email", "utf8")])
    }

    fn schema(columns: Vec<DiscoveryColumn>) -> DiscoveryTableSchema {
        DiscoveryTableSchema {
            schema_fingerprint: Some("blake3:schema".to_string()),
            columns,
        }
    }

    fn column(name: &str, data_type: &str) -> DiscoveryColumn {
        DiscoveryColumn {
            name: name.to_string(),
            data_type: data_type.to_string(),
            nullable: false,
        }
    }

    fn assert_discovery_error(
        result: Result<(), SchemaTypeDiscoveryError>,
        expected: SchemaTypeDiscoveryError,
    ) -> Result<(), String> {
        match result {
            Ok(()) => Err(format!("expected {expected:?}, got Ok")),
            Err(actual) if actual == expected => Ok(()),
            Err(actual) => Err(format!("expected {expected:?}, got {actual:?}")),
        }
    }
}
