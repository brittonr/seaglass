//! Typed durable artifact provenance for persisted Seaglass execution data.
//!
//! This module is a pure functional core. Callers provide already-computed
//! content identities, input/output hashes, and table schemas; the module builds
//! deterministic metadata records that cache and persistence shells can store
//! beside durable artifacts.

use polars::prelude::DataFrame;
use seaglass_types::pipeline::ContentFingerprint;
use serde::{Deserialize, Serialize};

/// Canonicalization namespace for typed durable artifact provenance records.
pub const ARTIFACT_PROVENANCE_CANONICALIZATION: &str = "seaglass.typed-artifact-provenance.v1";
/// Digest algorithm used for schema and provenance record identities.
pub const ARTIFACT_PROVENANCE_DIGEST_ALGORITHM: &str = "blake3-256";

/// Durable artifact category. The kind is intentionally explicit so consumers
/// can reject a validation report loaded where a table output was expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypedArtifactKind {
    /// Final user-visible table output.
    OutputTable,
    /// Intermediate node materialization or cache replay payload.
    IntermediateTable,
    /// Validation report produced by a node or pipeline validation pass.
    ValidationReport,
    /// Cache entry metadata for replayable node output.
    CacheEntry,
}

/// Stable schema/type summary for a durable artifact payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSchemaProvenance {
    /// Human-readable schema type, for example `polars.dataframe`.
    pub type_name: String,
    /// Canonicalization version used for `fingerprint`.
    pub canonicalization: String,
    /// Digest algorithm used for `fingerprint`.
    pub algorithm: String,
    /// Stable digest over sorted field names and datatypes.
    pub fingerprint: String,
    /// Stable field list used to produce `fingerprint`.
    pub fields: Vec<ArtifactSchemaField>,
}

/// One field in a typed artifact schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSchemaField {
    /// Field/column name.
    pub name: String,
    /// Durable textual datatype representation.
    pub data_type: String,
}

/// Typed provenance record attached to persisted outputs, reports,
/// intermediates, and cache entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedArtifactProvenance {
    /// Provenance schema version for compatibility checks.
    pub schema_version: u32,
    /// Artifact category expected by the loader/replayer.
    pub kind: TypedArtifactKind,
    /// Pipeline behavior identity that produced this artifact.
    pub pipeline_fingerprint: ProvenanceFingerprint,
    /// Node behavior identity when the artifact is node-scoped.
    pub node_fingerprint: Option<ProvenanceFingerprint>,
    /// Input/content hash observed at the producer boundary.
    pub input_fingerprint: ProvenanceHash,
    /// Output data hash when the artifact has a concrete payload digest.
    pub output_fingerprint: Option<ProvenanceHash>,
    /// Schema/type metadata for the artifact payload.
    pub schema: ArtifactSchemaProvenance,
    /// Validation/report type identity for validation artifacts.
    pub report_type: Option<String>,
    /// Execution-option behavior identity that affected observable output.
    pub execution_options_fingerprint: ProvenanceFingerprint,
    /// Producer/version metadata for diagnostics and compatibility.
    pub producer: ArtifactProducer,
}

/// Fingerprint copied from behavior identity records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceFingerprint {
    /// Canonicalization version used before hashing.
    pub canonicalization: String,
    /// Digest algorithm.
    pub algorithm: String,
    /// Lowercase hexadecimal full-width digest.
    pub hex: String,
}

/// Full-width replay digest plus the existing numeric cache lookup hint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceHash {
    /// Digest algorithm for replay validation.
    pub digest_algorithm: String,
    /// Full-width lowercase hexadecimal replay digest.
    pub digest_hex: String,
    /// Compatibility lookup-hint algorithm or source label.
    pub algorithm: String,
    /// Compatibility lookup-hint value recorded by the current cache boundary.
    pub value: u64,
}

/// Artifact producer metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactProducer {
    /// Producer component name.
    pub name: String,
    /// Producer semantic version or crate version.
    pub version: String,
}

/// Input used to build a typed artifact provenance record.
pub struct TypedArtifactProvenanceInput<'a> {
    pub kind: TypedArtifactKind,
    pub pipeline_fingerprint: &'a ContentFingerprint,
    pub node_fingerprint: Option<&'a ContentFingerprint>,
    pub input_hash: u64,
    pub output_hash: Option<u64>,
    pub schema: ArtifactSchemaProvenance,
    pub report_type: Option<String>,
    pub execution_options_fingerprint: &'a ContentFingerprint,
    pub producer: ArtifactProducer,
}

impl From<&ContentFingerprint> for ProvenanceFingerprint {
    fn from(value: &ContentFingerprint) -> Self {
        Self {
            canonicalization: value.canonicalization.clone(),
            algorithm: value.algorithm.clone(),
            hex: value.hex.clone(),
        }
    }
}

impl ProvenanceHash {
    pub fn executor_u64(value: u64) -> Self {
        let digest_hex = digest_executor_lookup_hint(value);
        Self {
            digest_algorithm: ARTIFACT_PROVENANCE_DIGEST_ALGORITHM.to_string(),
            digest_hex,
            algorithm: "seaglass-executor-u64".to_string(),
            value,
        }
    }
}

impl ArtifactProducer {
    pub fn seaglass_pipeline() -> Self {
        Self {
            name: "seaglass-pipeline".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

impl TypedArtifactProvenance {
    /// Build a deterministic typed provenance record from explicit inputs.
    pub fn new(input: TypedArtifactProvenanceInput<'_>) -> Self {
        Self {
            schema_version: 1,
            kind: input.kind,
            pipeline_fingerprint: input.pipeline_fingerprint.into(),
            node_fingerprint: input.node_fingerprint.map(Into::into),
            input_fingerprint: ProvenanceHash::executor_u64(input.input_hash),
            output_fingerprint: input.output_hash.map(ProvenanceHash::executor_u64),
            schema: input.schema,
            report_type: input.report_type,
            execution_options_fingerprint: input.execution_options_fingerprint.into(),
            producer: input.producer,
        }
    }

    /// Stable digest of this provenance record for receipts/indexes.
    pub fn digest_hex(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        blake3::hash(&bytes).to_hex().to_string()
    }

    /// Validate that a durable artifact/cache replay matches the caller's expected context.
    pub fn validate_replay(
        &self,
        expected: &TypedArtifactProvenance,
    ) -> Result<(), ArtifactProvenanceMismatch> {
        compare_u32(
            "schema_version",
            expected.schema_version,
            self.schema_version,
        )?;
        compare_field(
            "kind",
            &format!("{:?}", expected.kind),
            &format!("{:?}", self.kind),
        )?;
        compare_fingerprint(
            "pipeline_fingerprint",
            &expected.pipeline_fingerprint,
            &self.pipeline_fingerprint,
        )?;
        compare_optional_fingerprint(
            "node_fingerprint",
            expected.node_fingerprint.as_ref(),
            self.node_fingerprint.as_ref(),
        )?;
        compare_hash(
            "input_fingerprint",
            &expected.input_fingerprint,
            &self.input_fingerprint,
        )?;
        compare_optional_hash(
            "output_fingerprint",
            expected.output_fingerprint.as_ref(),
            self.output_fingerprint.as_ref(),
        )?;
        compare_schema("schema", &expected.schema, &self.schema)?;
        compare_optional_string(
            "report_type",
            expected.report_type.as_deref(),
            self.report_type.as_deref(),
        )?;
        compare_fingerprint(
            "execution_options_fingerprint",
            &expected.execution_options_fingerprint,
            &self.execution_options_fingerprint,
        )?;
        compare_producer("producer", &expected.producer, &self.producer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactProvenanceMismatch {
    pub field: &'static str,
    pub expected: String,
    pub actual: String,
}

impl std::fmt::Display for ArtifactProvenanceMismatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "artifact provenance mismatch for {}: expected {}, actual {}",
            self.field, self.expected, self.actual
        )
    }
}

impl std::error::Error for ArtifactProvenanceMismatch {}

fn compare_field(
    field: &'static str,
    expected: &str,
    actual: &str,
) -> Result<(), ArtifactProvenanceMismatch> {
    if expected == actual {
        return Ok(());
    }
    Err(ArtifactProvenanceMismatch {
        field,
        expected: expected.to_string(),
        actual: actual.to_string(),
    })
}

fn compare_u32(
    field: &'static str,
    expected: u32,
    actual: u32,
) -> Result<(), ArtifactProvenanceMismatch> {
    compare_field(field, &expected.to_string(), &actual.to_string())
}

fn compare_fingerprint(
    field: &'static str,
    expected: &ProvenanceFingerprint,
    actual: &ProvenanceFingerprint,
) -> Result<(), ArtifactProvenanceMismatch> {
    compare_field(
        field_with_suffix(field, "canonicalization"),
        &expected.canonicalization,
        &actual.canonicalization,
    )?;
    compare_field(
        field_with_suffix(field, "algorithm"),
        &expected.algorithm,
        &actual.algorithm,
    )?;
    compare_field(field_with_suffix(field, "hex"), &expected.hex, &actual.hex)
}

fn compare_hash(
    field: &'static str,
    expected: &ProvenanceHash,
    actual: &ProvenanceHash,
) -> Result<(), ArtifactProvenanceMismatch> {
    compare_field(
        field_with_suffix(field, "digest_algorithm"),
        &expected.digest_algorithm,
        &actual.digest_algorithm,
    )?;
    compare_field(
        field_with_suffix(field, "digest_hex"),
        &expected.digest_hex,
        &actual.digest_hex,
    )?;
    compare_field(
        field_with_suffix(field, "algorithm"),
        &expected.algorithm,
        &actual.algorithm,
    )?;
    compare_field(
        field_with_suffix(field, "value"),
        &expected.value.to_string(),
        &actual.value.to_string(),
    )
}

fn compare_schema(
    field: &'static str,
    expected: &ArtifactSchemaProvenance,
    actual: &ArtifactSchemaProvenance,
) -> Result<(), ArtifactProvenanceMismatch> {
    compare_field(
        field_with_suffix(field, "type_name"),
        &expected.type_name,
        &actual.type_name,
    )?;
    compare_field(
        field_with_suffix(field, "canonicalization"),
        &expected.canonicalization,
        &actual.canonicalization,
    )?;
    compare_field(
        field_with_suffix(field, "algorithm"),
        &expected.algorithm,
        &actual.algorithm,
    )?;
    compare_field(
        field_with_suffix(field, "fingerprint"),
        &expected.fingerprint,
        &actual.fingerprint,
    )
}

fn compare_producer(
    field: &'static str,
    expected: &ArtifactProducer,
    actual: &ArtifactProducer,
) -> Result<(), ArtifactProvenanceMismatch> {
    compare_field(
        field_with_suffix(field, "name"),
        &expected.name,
        &actual.name,
    )?;
    compare_field(
        field_with_suffix(field, "version"),
        &expected.version,
        &actual.version,
    )
}

fn compare_optional_fingerprint(
    field: &'static str,
    expected: Option<&ProvenanceFingerprint>,
    actual: Option<&ProvenanceFingerprint>,
) -> Result<(), ArtifactProvenanceMismatch> {
    match (expected, actual) {
        (Some(expected), Some(actual)) => compare_fingerprint(field, expected, actual),
        (None, None) => Ok(()),
        (expected, actual) => Err(optional_mismatch(
            field,
            expected.map(fingerprint_label),
            actual.map(fingerprint_label),
        )),
    }
}

fn compare_optional_hash(
    field: &'static str,
    expected: Option<&ProvenanceHash>,
    actual: Option<&ProvenanceHash>,
) -> Result<(), ArtifactProvenanceMismatch> {
    match (expected, actual) {
        (Some(expected), Some(actual)) => compare_hash(field, expected, actual),
        (None, None) => Ok(()),
        (expected, actual) => Err(optional_mismatch(
            field,
            expected.map(hash_label),
            actual.map(hash_label),
        )),
    }
}

fn optional_mismatch(
    field: &'static str,
    expected: Option<String>,
    actual: Option<String>,
) -> ArtifactProvenanceMismatch {
    ArtifactProvenanceMismatch {
        field,
        expected: expected.unwrap_or_else(|| "<none>".to_string()),
        actual: actual.unwrap_or_else(|| "<none>".to_string()),
    }
}

fn fingerprint_label(fingerprint: &ProvenanceFingerprint) -> String {
    format!(
        "{}:{}:{}",
        fingerprint.canonicalization, fingerprint.algorithm, fingerprint.hex
    )
}

fn hash_label(hash: &ProvenanceHash) -> String {
    format!(
        "{}:{} (lookup {}:{})",
        hash.digest_algorithm, hash.digest_hex, hash.algorithm, hash.value
    )
}

fn field_with_suffix(field: &'static str, suffix: &'static str) -> &'static str {
    match (field, suffix) {
        ("pipeline_fingerprint", "canonicalization") => "pipeline_fingerprint.canonicalization",
        ("pipeline_fingerprint", "algorithm") => "pipeline_fingerprint.algorithm",
        ("pipeline_fingerprint", "hex") => "pipeline_fingerprint.hex",
        ("node_fingerprint", "canonicalization") => "node_fingerprint.canonicalization",
        ("node_fingerprint", "algorithm") => "node_fingerprint.algorithm",
        ("node_fingerprint", "hex") => "node_fingerprint.hex",
        ("input_fingerprint", "digest_algorithm") => "input_fingerprint.digest_algorithm",
        ("input_fingerprint", "digest_hex") => "input_fingerprint.digest_hex",
        ("input_fingerprint", "algorithm") => "input_fingerprint.algorithm",
        ("input_fingerprint", "value") => "input_fingerprint.value",
        ("output_fingerprint", "digest_algorithm") => "output_fingerprint.digest_algorithm",
        ("output_fingerprint", "digest_hex") => "output_fingerprint.digest_hex",
        ("output_fingerprint", "algorithm") => "output_fingerprint.algorithm",
        ("output_fingerprint", "value") => "output_fingerprint.value",
        ("schema", "type_name") => "schema.type_name",
        ("schema", "canonicalization") => "schema.canonicalization",
        ("schema", "algorithm") => "schema.algorithm",
        ("schema", "fingerprint") => "schema.fingerprint",
        ("execution_options_fingerprint", "canonicalization") => {
            "execution_options_fingerprint.canonicalization"
        }
        ("execution_options_fingerprint", "algorithm") => "execution_options_fingerprint.algorithm",
        ("execution_options_fingerprint", "hex") => "execution_options_fingerprint.hex",
        ("producer", "name") => "producer.name",
        ("producer", "version") => "producer.version",
        _ => field,
    }
}

fn compare_optional_string(
    field: &'static str,
    expected: Option<&str>,
    actual: Option<&str>,
) -> Result<(), ArtifactProvenanceMismatch> {
    match (expected, actual) {
        (Some(expected), Some(actual)) => compare_field(field, expected, actual),
        (None, None) => Ok(()),
        (expected, actual) => Err(ArtifactProvenanceMismatch {
            field,
            expected: expected.unwrap_or("<none>").to_string(),
            actual: actual.unwrap_or("<none>").to_string(),
        }),
    }
}

/// Build stable schema provenance for a Polars dataframe.
pub fn dataframe_schema_provenance(dataframe: &DataFrame) -> ArtifactSchemaProvenance {
    let mut fields: Vec<_> = dataframe
        .columns()
        .iter()
        .map(|column| ArtifactSchemaField {
            name: column.name().to_string(),
            data_type: format!("{:?}", column.dtype()),
        })
        .collect();
    fields
        .sort_by(|left, right| (&left.name, &left.data_type).cmp(&(&right.name, &right.data_type)));
    let schema_fingerprint = schema_fingerprint(&fields);
    ArtifactSchemaProvenance {
        type_name: "polars.dataframe".to_string(),
        canonicalization: ARTIFACT_PROVENANCE_CANONICALIZATION.to_string(),
        algorithm: ARTIFACT_PROVENANCE_DIGEST_ALGORITHM.to_string(),
        fingerprint: schema_fingerprint,
        fields,
    }
}

fn schema_fingerprint(fields: &[ArtifactSchemaField]) -> String {
    let bytes = serde_json::to_vec(fields).unwrap_or_default();
    blake3::hash(&bytes).to_hex().to_string()
}

fn digest_executor_lookup_hint(value: u64) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"seaglass.typed-artifact-provenance.lookup-hint.v1");
    hasher.update(&value.to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::df;

    fn fingerprint(hex: &str) -> ContentFingerprint {
        ContentFingerprint {
            canonicalization: "test.behavior.v1".to_string(),
            algorithm: "blake3-256".to_string(),
            hex: hex.to_string(),
        }
    }

    #[test]
    fn dataframe_schema_provenance_is_column_order_stable() {
        let left = df!("name" => &["ada"], "count" => &[1_i64]).unwrap();
        let right = df!("count" => &[1_i64], "name" => &["ada"]).unwrap();

        let left_schema = dataframe_schema_provenance(&left);
        let right_schema = dataframe_schema_provenance(&right);

        assert_eq!(left_schema.fingerprint, right_schema.fingerprint);
        assert_eq!(left_schema.fields[0].name, "count");
        assert_eq!(left_schema.fields[1].name, "name");
    }

    #[test]
    fn dataframe_schema_provenance_changes_when_type_changes() {
        let integer = df!("count" => &[1_i64]).unwrap();
        let text = df!("count" => &["1"]).unwrap();

        assert_ne!(
            dataframe_schema_provenance(&integer).fingerprint,
            dataframe_schema_provenance(&text).fingerprint
        );
    }

    #[test]
    fn typed_artifact_provenance_records_behavior_and_schema_identities() {
        let dataframe = df!("name" => &["ada"]).unwrap();
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");

        let provenance = TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
            kind: TypedArtifactKind::CacheEntry,
            pipeline_fingerprint: &pipeline,
            node_fingerprint: Some(&node),
            input_hash: 11,
            output_hash: Some(17),
            schema: dataframe_schema_provenance(&dataframe),
            report_type: None,
            execution_options_fingerprint: &options,
            producer: ArtifactProducer::seaglass_pipeline(),
        });

        assert_eq!(provenance.kind, TypedArtifactKind::CacheEntry);
        assert_eq!(provenance.pipeline_fingerprint.hex, pipeline.hex);
        assert_eq!(provenance.node_fingerprint.as_ref().unwrap().hex, node.hex);
        assert_eq!(provenance.input_fingerprint.value, 11);
        assert_eq!(provenance.input_fingerprint.digest_algorithm, "blake3-256");
        assert_eq!(provenance.input_fingerprint.digest_hex.len(), 64);
        assert_eq!(provenance.output_fingerprint.as_ref().unwrap().value, 17);
        assert_eq!(
            provenance
                .output_fingerprint
                .as_ref()
                .unwrap()
                .digest_hex
                .len(),
            64
        );
        assert_eq!(provenance.schema.fields[0].name, "name");
        assert_eq!(provenance.digest_hex().len(), 64);
    }

    #[test]
    fn replay_validation_rejects_mismatched_schema_fingerprint() {
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        let integer = df!("count" => &[1_i64]).unwrap();
        let text = df!("count" => &["1"]).unwrap();
        let actual = sample_provenance(&integer, &pipeline, &node, &options);
        let expected = sample_provenance(&text, &pipeline, &node, &options);

        let mismatch = actual.validate_replay(&expected).unwrap_err();
        assert_eq!(mismatch.field, "schema.fingerprint");
    }

    #[test]
    fn replay_validation_rejects_stale_cache_entry_by_full_digest_before_lookup_hint() {
        let dataframe = df!("name" => &["ada"]).unwrap();
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        let expected = sample_provenance(&dataframe, &pipeline, &node, &options);
        let actual = sample_provenance_with_hashes(&dataframe, &pipeline, &node, &options, 99, 17);

        let mismatch = actual.validate_replay(&expected).unwrap_err();

        assert_eq!(mismatch.field, "input_fingerprint.digest_hex");
        assert!(mismatch.expected.len() >= 64);
        assert!(mismatch.actual.len() >= 64);
    }

    #[test]
    fn replay_validation_rejects_all_identity_metadata_mismatches() {
        let dataframe = df!("name" => &["ada"]).unwrap();
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        let baseline = sample_provenance(&dataframe, &pipeline, &node, &options);

        for (field, mutate) in replay_mismatch_cases() {
            let mut actual = baseline.clone();
            mutate(&mut actual);
            let mismatch = actual.validate_replay(&baseline).unwrap_err();
            assert_eq!(mismatch.field, field);
        }
    }

    #[test]
    fn typed_artifact_provenance_can_represent_all_durable_artifact_kinds() {
        let dataframe = df!("name" => &["ada"]).unwrap();
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        let schema = dataframe_schema_provenance(&dataframe);

        let output = sample_kind(TypedArtifactKind::OutputTable, schema.clone(), None);
        let intermediate = sample_kind(TypedArtifactKind::IntermediateTable, schema.clone(), None);
        let report = sample_kind(
            TypedArtifactKind::ValidationReport,
            schema.clone(),
            Some("validation.summary.v1".to_string()),
        );
        let cache = TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
            kind: TypedArtifactKind::CacheEntry,
            pipeline_fingerprint: &pipeline,
            node_fingerprint: Some(&node),
            input_hash: 11,
            output_hash: Some(17),
            schema,
            report_type: None,
            execution_options_fingerprint: &options,
            producer: ArtifactProducer::seaglass_pipeline(),
        });

        assert_eq!(output.kind, TypedArtifactKind::OutputTable);
        assert_eq!(intermediate.kind, TypedArtifactKind::IntermediateTable);
        assert_eq!(report.report_type.as_deref(), Some("validation.summary.v1"));
        assert_eq!(cache.kind, TypedArtifactKind::CacheEntry);
    }

    #[test]
    fn replay_validation_accepts_matching_provenance() {
        let dataframe = df!("name" => &["ada"]).unwrap();
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        let actual = sample_provenance(&dataframe, &pipeline, &node, &options);
        let expected = sample_provenance(&dataframe, &pipeline, &node, &options);

        actual.validate_replay(&expected).unwrap();
    }

    type ProvenanceMutator = fn(&mut TypedArtifactProvenance);

    fn replay_mismatch_cases() -> Vec<(&'static str, ProvenanceMutator)> {
        vec![
            ("schema_version", mutate_schema_version),
            ("kind", mutate_kind),
            (
                "pipeline_fingerprint.canonicalization",
                mutate_pipeline_canonicalization,
            ),
            ("pipeline_fingerprint.algorithm", mutate_pipeline_algorithm),
            ("pipeline_fingerprint.hex", mutate_pipeline_hex),
            ("node_fingerprint.hex", mutate_node_hex),
            (
                "input_fingerprint.digest_algorithm",
                mutate_input_digest_algorithm,
            ),
            ("input_fingerprint.digest_hex", mutate_input_digest_hex),
            ("input_fingerprint.algorithm", mutate_input_algorithm),
            ("input_fingerprint.value", mutate_input_value),
            ("output_fingerprint.digest_hex", mutate_output_digest_hex),
            ("output_fingerprint.value", mutate_output_value),
            ("schema.type_name", mutate_schema_type_name),
            ("schema.canonicalization", mutate_schema_canonicalization),
            ("schema.algorithm", mutate_schema_algorithm),
            ("schema.fingerprint", mutate_schema_fingerprint),
            ("report_type", mutate_report_type),
            (
                "execution_options_fingerprint.hex",
                mutate_execution_options_hex,
            ),
            ("producer.name", mutate_producer_name),
            ("producer.version", mutate_producer_version),
        ]
    }

    fn mutate_schema_version(provenance: &mut TypedArtifactProvenance) {
        provenance.schema_version += 1;
    }

    fn mutate_kind(provenance: &mut TypedArtifactProvenance) {
        provenance.kind = TypedArtifactKind::OutputTable;
    }

    fn mutate_pipeline_canonicalization(provenance: &mut TypedArtifactProvenance) {
        provenance.pipeline_fingerprint.canonicalization = "test.behavior.v2".to_string();
    }

    fn mutate_pipeline_algorithm(provenance: &mut TypedArtifactProvenance) {
        provenance.pipeline_fingerprint.algorithm = "sha256".to_string();
    }

    fn mutate_pipeline_hex(provenance: &mut TypedArtifactProvenance) {
        provenance.pipeline_fingerprint.hex =
            "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_string();
    }

    fn mutate_node_hex(provenance: &mut TypedArtifactProvenance) {
        provenance.node_fingerprint.as_mut().unwrap().hex =
            "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_string();
    }

    fn mutate_input_digest_algorithm(provenance: &mut TypedArtifactProvenance) {
        provenance.input_fingerprint.digest_algorithm = "sha256".to_string();
    }

    fn mutate_input_digest_hex(provenance: &mut TypedArtifactProvenance) {
        provenance.input_fingerprint.digest_hex =
            "1212121212121212121212121212121212121212121212121212121212121212".to_string();
    }

    fn mutate_input_algorithm(provenance: &mut TypedArtifactProvenance) {
        provenance.input_fingerprint.algorithm = "legacy-u64".to_string();
    }

    fn mutate_input_value(provenance: &mut TypedArtifactProvenance) {
        provenance.input_fingerprint.value += 1;
    }

    fn mutate_output_digest_hex(provenance: &mut TypedArtifactProvenance) {
        provenance.output_fingerprint.as_mut().unwrap().digest_hex =
            "3434343434343434343434343434343434343434343434343434343434343434".to_string();
    }

    fn mutate_output_value(provenance: &mut TypedArtifactProvenance) {
        provenance.output_fingerprint.as_mut().unwrap().value += 1;
    }

    fn mutate_schema_type_name(provenance: &mut TypedArtifactProvenance) {
        provenance.schema.type_name = "legacy.dataframe".to_string();
    }

    fn mutate_schema_canonicalization(provenance: &mut TypedArtifactProvenance) {
        provenance.schema.canonicalization = "seaglass.typed-artifact-provenance.v2".to_string();
    }

    fn mutate_schema_algorithm(provenance: &mut TypedArtifactProvenance) {
        provenance.schema.algorithm = "sha256".to_string();
    }

    fn mutate_schema_fingerprint(provenance: &mut TypedArtifactProvenance) {
        provenance.schema.fingerprint =
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff".to_string();
    }

    fn mutate_report_type(provenance: &mut TypedArtifactProvenance) {
        provenance.report_type = Some("validation.summary.v2".to_string());
    }

    fn mutate_execution_options_hex(provenance: &mut TypedArtifactProvenance) {
        provenance.execution_options_fingerprint.hex =
            "9999999999999999999999999999999999999999999999999999999999999999".to_string();
    }

    fn mutate_producer_name(provenance: &mut TypedArtifactProvenance) {
        provenance.producer.name = "legacy-pipeline".to_string();
    }

    fn mutate_producer_version(provenance: &mut TypedArtifactProvenance) {
        provenance.producer.version = "0.0.0".to_string();
    }

    fn sample_kind(
        kind: TypedArtifactKind,
        schema: ArtifactSchemaProvenance,
        report_type: Option<String>,
    ) -> TypedArtifactProvenance {
        let pipeline =
            fingerprint("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let node = fingerprint("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb");
        let options =
            fingerprint("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
        TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
            kind,
            pipeline_fingerprint: &pipeline,
            node_fingerprint: Some(&node),
            input_hash: 11,
            output_hash: Some(17),
            schema,
            report_type,
            execution_options_fingerprint: &options,
            producer: ArtifactProducer::seaglass_pipeline(),
        })
    }

    fn sample_provenance(
        dataframe: &DataFrame,
        pipeline: &ContentFingerprint,
        node: &ContentFingerprint,
        options: &ContentFingerprint,
    ) -> TypedArtifactProvenance {
        sample_provenance_with_hashes(dataframe, pipeline, node, options, 11, 17)
    }

    fn sample_provenance_with_hashes(
        dataframe: &DataFrame,
        pipeline: &ContentFingerprint,
        node: &ContentFingerprint,
        options: &ContentFingerprint,
        input_hash: u64,
        output_hash: u64,
    ) -> TypedArtifactProvenance {
        TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
            kind: TypedArtifactKind::CacheEntry,
            pipeline_fingerprint: pipeline,
            node_fingerprint: Some(node),
            input_hash,
            output_hash: Some(output_hash),
            schema: dataframe_schema_provenance(dataframe),
            report_type: None,
            execution_options_fingerprint: options,
            producer: ArtifactProducer::seaglass_pipeline(),
        })
    }
}
