/// Declared result contract for a Steel evaluation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SteelOutputContract {
    /// A single scalar value.
    Scalar(SteelScalarType),
    /// A single row with named scalar columns.
    Row(std::collections::BTreeMap<String, SteelScalarType>),
    /// A table with named scalar columns.
    Table(std::collections::BTreeMap<String, SteelScalarType>),
}

impl SteelOutputContract {
    /// Return the declared output shape without requiring Steel engine types.
    pub fn shape(&self) -> SteelOutputShape {
        match self {
            Self::Scalar(_) => SteelOutputShape::Scalar,
            Self::Row(_) => SteelOutputShape::Row,
            Self::Table(_) => SteelOutputShape::Table,
        }
    }

    fn canonical_bytes(&self) -> String {
        match self {
            Self::Scalar(kind) => format!("scalar:{}", kind.as_str()),
            Self::Row(columns) => canonical_columns("row", columns),
            Self::Table(columns) => canonical_columns("table", columns),
        }
    }
}

/// Backend-neutral Steel output shape classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SteelOutputShape {
    /// A single scalar value.
    Scalar,
    /// A single named row.
    Row,
    /// A table of named rows.
    Table,
}

/// Scalar types supported by the initial Steel boundary contract.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum SteelScalarType {
    /// Boolean value.
    Boolean,
    /// Signed integer value.
    Integer,
    /// Floating-point value.
    Float,
    /// UTF-8 string value.
    String,
    /// Explicit null value.
    Null,
}

impl SteelScalarType {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new scalar types must fail compilation until their stable contract label is defined"
        )
    )]
    const fn as_str(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Integer => "integer",
            Self::Float => "float",
            Self::String => "string",
            Self::Null => "null",
        }
    }
}

/// Backend-neutral Steel boundary value.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SteelValue {
    /// Boolean value.
    Boolean(bool),
    /// Signed integer value.
    Integer(i64),
    /// Floating-point value.
    Float(f64),
    /// UTF-8 string value.
    String(String),
    /// Explicit null value.
    Null,
    /// Ordered list value.
    List(Vec<SteelValue>),
    /// Named row/object value.
    Row(std::collections::BTreeMap<String, SteelValue>),
}

impl Eq for SteelValue {}

/// Result returned by the bounded Steel boundary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SteelEvalResult {
    /// Evaluated value.
    pub value: SteelValue,
    /// Stable metadata for provenance and diagnostics.
    pub metadata: SteelEvalMetadata,
}

/// Durable Steel-backed transformation specification.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SteelTransformationSpec {
    /// Stable transformation identifier from the durable pipeline spec.
    pub id: String,
    /// Scripted evaluator request with explicit script, input schema, output
    /// schema, evaluator version, and capability policy.
    pub request: SteelEvalRequest,
}

impl SteelTransformationSpec {
    /// Construct a durable Steel transformation spec.
    pub fn new(id: impl Into<String>, request: SteelEvalRequest) -> Self {
        Self {
            id: id.into(),
            request,
        }
    }

    /// Validate the durable spec without executing it.
    pub fn validate(&self) -> Result<(), SteelBoundaryError> {
        validate_identifier(IdentifierKind::TransformationId, &self.id)?;
        self.request.validate()
    }

    /// Deterministic fingerprint for pipeline/cache provenance.
    pub fn fingerprint(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update("steel-transformation-v1".as_bytes());
        hasher.update(&[0]);
        hasher.update(self.id.as_bytes());
        hasher.update(&[0]);
        hasher.update(self.request.fingerprint().as_bytes());
        hasher.finalize().to_hex().to_string()
    }
}

/// Evaluation metadata that can be recorded without leaking Steel internals.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SteelEvalMetadata {
    /// Script fingerprint used for provenance/cache identity.
    pub script_fingerprint: String,
    /// Evaluator implementation identity used for provenance/cache identity.
    pub evaluator_version: String,
    /// Allowlisted prelude version used during validation/evaluation.
    pub prelude_version: String,
    /// Non-fatal diagnostics emitted during validation/evaluation.
    pub diagnostics: Vec<SteelDiagnostic>,
}

/// Structured diagnostic for Steel boundary failures and warnings.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SteelDiagnostic {
    /// Machine-readable diagnostic kind.
    pub kind: SteelDiagnosticKind,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// Machine-readable Steel diagnostic categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SteelDiagnosticKind {
    /// Script failed parsing or compilation.
    Parse,
    /// Script or data exceeded a configured budget.
    Budget,
    /// Script requested a forbidden host capability.
    ForbiddenCapability,
    /// Script input or output type did not match its contract.
    Type,
    /// Runtime evaluation failed.
    Runtime,
    /// Requested policy is not supported by this boundary.
    UnsupportedPolicy,
}

/// Error wrapper for fallible boundary operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteelBoundaryError {
    /// Structured diagnostic for rejected or failed Steel evaluation.
    Diagnostic(SteelDiagnostic),
}

impl std::fmt::Display for SteelBoundaryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(diagnostic) => {
                write!(formatter, "Steel boundary rejected request: {diagnostic:?}")
            }
        }
    }
}

impl std::error::Error for SteelBoundaryError {}
