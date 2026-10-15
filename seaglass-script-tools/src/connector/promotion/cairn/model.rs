#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defaults {
    pub production_supported: bool,
    pub eligible_for_promotion: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub proposal: bool,
    pub design: bool,
    pub tasks: bool,
    pub spec: bool,
    pub blocker: bool,
    pub review_index: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub connector_id: String,
    pub promotion_schema: String,
    pub checker_command: String,
    pub evidence_families: Vec<String>,
    pub unsupported_boundaries: Vec<String>,
    pub owner_input_fields: Vec<String>,
    pub non_promotion_defaults: Defaults,
    pub artifacts: Coverage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub template_path: &'static str,
    pub connector_count: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("missing connector promotion template at {path}")]
    MissingTemplate { path: String },
    #[error("failed to read {path}: {message}")]
    Read { path: String, message: String },
    #[error("template missing required marker: {marker}")]
    MissingTemplateMarker { marker: String },
    #[error("{connector_id} template missing field: {field}")]
    MissingField {
        connector_id: String,
        field: &'static str,
    },
    #[error("{connector_id} template missing evidence family: {family}")]
    MissingEvidenceFamily {
        connector_id: String,
        family: &'static str,
    },
    #[error("{connector_id} template contains premature support defaults")]
    PrematureSupportDefaults { connector_id: String },
    #[error("{connector_id} template missing artifact coverage: {artifact}")]
    MissingArtifactCoverage {
        connector_id: String,
        artifact: &'static str,
    },
}
