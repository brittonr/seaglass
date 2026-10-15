//! Automerge key constants for MappingSchemaDocument.

pub const METADATA: &str = "metadata";
pub const SOURCE: &str = "source";
pub const TARGET: &str = "target";
pub const MAPPINGS: &str = "mappings";
pub const VALIDATION: &str = "validation";

// Metadata keys
pub const NAME: &str = "name";
pub const VERSION: &str = "version";
pub const DESCRIPTION: &str = "description";
pub const AUTHOR: &str = "author";
pub const CREATED_AT: &str = "created_at";

// Endpoint keys
pub const FORMAT: &str = "format";
pub const SCHEMA_PATH: &str = "schema";
pub const OPTIONS: &str = "options";

// FieldMapping keys
pub const SOURCE_FIELD: &str = "source_field";
pub const TARGET_FIELD: &str = "target_field";
pub const TRANSFORMATION_TYPE: &str = "transformation_type";
pub const PARAMS: &str = "params";
pub const WHERE_CLAUSE: &str = "where_clause";
pub const OUTPUT_MODE: &str = "output_mode";

// ValidationConfig keys
pub const ON_ERROR: &str = "on_error";
pub const VALIDATION_RULES: &str = "validation_rules";

// Mapping stored as JSON blob for full fidelity
pub const MAPPING_JSON: &str = "mapping_json";
