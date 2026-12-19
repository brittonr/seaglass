#[cfg(feature = "document-codec")]
pub use crate::binary::AutomergePipelineDocumentCodec;
#[cfg(feature = "nickel-codec")]
pub use crate::configuration::NickelPipelineCodec;

#[derive(Debug, thiserror::Error)]
pub enum PipelineFormatError {
    #[error("Data loading failed: {0}")]
    DataLoading(String),
    #[error("Invalid durable pipeline field: {0}")]
    InvalidDurableField(#[from] seaglass_types::parsed::ParseError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PipelineFormatDetectionError {
    #[error("pipeline format extension must not be empty")]
    EmptyExtension,
    #[error("pipeline format extension must be a single path segment: {0}")]
    InvalidExtension(String),
    #[error("unsupported pipeline format extension: {0}")]
    UnsupportedExtension(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineFormatExtensionRequest<'a> {
    pub extension: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineFormatDetection {
    pub format: PipelineFormat,
    pub normalized_extension: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineFormat {
    Nickel,
    Json,
    SeaglassBinary,
    PreservesText,
    PreservesBinary,
}

pub const DEFAULT_MAX_PIPELINE_DOCUMENT_BYTES: usize = 67_108_864;
pub const DEFAULT_MAX_PIPELINE_DOCUMENT_HEADS: usize = 1_024;
pub const DEFAULT_MAX_PIPELINE_TEXT_NESTING: usize = 256;
pub const DEFAULT_MAX_PIPELINE_TEXT_STRUCTURAL_TOKENS: usize = 1_000_000;

const MISSING_DOCUMENT_CODEC_ERROR: &str = "Seaglass Binary document codec is not installed";
const MISSING_NICKEL_CODEC_ERROR: &str = "Nickel codec is not installed";
const JSON_SERIALIZATION_FAILURE: &str = "JSON serialization failed";
const JSON_DESERIALIZATION_FAILURE: &str = "JSON deserialization failed";
const PRESERVES_PIPELINE_SCHEMA_VERSION: &str = "seaglass.pipeline-spec.v2";
const PRESERVES_PIPELINE_KIND: &str = "pipeline-spec";
const POSIX_PATH_SEPARATOR: char = '/';
const WINDOWS_PATH_SEPARATOR: char = '\\';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineDocumentCodecLimits {
    pub max_bytes: usize,
    pub max_heads: usize,
}

impl PipelineDocumentCodecLimits {
    pub const fn standard() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_PIPELINE_DOCUMENT_BYTES,
            max_heads: DEFAULT_MAX_PIPELINE_DOCUMENT_HEADS,
        }
    }
}

impl Default for PipelineDocumentCodecLimits {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineDeserializeLimits {
    pub max_payload_bytes: usize,
    pub max_text_nesting: usize,
    pub max_text_structural_tokens: usize,
    pub document_codec: PipelineDocumentCodecLimits,
}

impl PipelineDeserializeLimits {
    pub const fn standard() -> Self {
        Self {
            max_payload_bytes: DEFAULT_MAX_PIPELINE_DOCUMENT_BYTES,
            max_text_nesting: DEFAULT_MAX_PIPELINE_TEXT_NESTING,
            max_text_structural_tokens: DEFAULT_MAX_PIPELINE_TEXT_STRUCTURAL_TOKENS,
            document_codec: PipelineDocumentCodecLimits::standard(),
        }
    }
}

impl Default for PipelineDeserializeLimits {
    fn default() -> Self {
        Self::standard()
    }
}

/// Compatibility trait for mutable `Pipeline` document codecs.
///
/// Durable JSON now uses `PipelineSpec` directly; the Automerge `.sg` adapter
/// remains a documented mutable compatibility boundary until that codec is
/// migrated in a later slice.
pub trait PipelineDocumentCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<Vec<u8>, PipelineFormatError>;

    fn decode(
        &self,
        bytes: &[u8],
        limits: PipelineDocumentCodecLimits,
    ) -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError>;
}

/// Compatibility trait for mutable `Pipeline` Nickel codecs.
///
/// Nickel evaluation currently owns mutable pipeline conversion; callers that
/// need the selected durable slice should use the JSON `PipelineSpec` helpers.
pub trait PipelineNickelCodec {
    fn encode(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, PipelineFormatError>;

    fn encode_styled(
        &self,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Result<String, PipelineFormatError>;

    fn decode(&self, text: &str)
        -> Result<seaglass_types::pipeline::Pipeline, PipelineFormatError>;
}

#[derive(Clone, Copy)]
pub struct PipelineCodecSet<'a> {
    document_codec: Option<&'a dyn PipelineDocumentCodec>,
    nickel_codec: Option<&'a dyn PipelineNickelCodec>,
}

impl<'a> PipelineCodecSet<'a> {
    pub const fn empty() -> Self {
        Self {
            document_codec: None,
            nickel_codec: None,
        }
    }

    pub fn new(
        document_codec: &'a dyn PipelineDocumentCodec,
        nickel_codec: &'a dyn PipelineNickelCodec,
    ) -> Self {
        Self {
            document_codec: Some(document_codec),
            nickel_codec: Some(nickel_codec),
        }
    }

    pub fn with_document_codec(document_codec: &'a dyn PipelineDocumentCodec) -> Self {
        Self {
            document_codec: Some(document_codec),
            nickel_codec: None,
        }
    }

    pub fn with_nickel_codec(nickel_codec: &'a dyn PipelineNickelCodec) -> Self {
        Self {
            document_codec: None,
            nickel_codec: Some(nickel_codec),
        }
    }

    pub fn without_document_codec(nickel_codec: &'a dyn PipelineNickelCodec) -> Self {
        Self::with_nickel_codec(nickel_codec)
    }

    pub fn without_nickel_codec(document_codec: &'a dyn PipelineDocumentCodec) -> Self {
        Self::with_document_codec(document_codec)
    }

    fn document_codec(self) -> Result<&'a dyn PipelineDocumentCodec, PipelineFormatError> {
        self.document_codec.ok_or_else(missing_document_codec_error)
    }

    fn nickel_codec(self) -> Result<&'a dyn PipelineNickelCodec, PipelineFormatError> {
        self.nickel_codec.ok_or_else(missing_nickel_codec_error)
    }
}

#[cfg(feature = "document-codec")]
static DEFAULT_DOCUMENT_CODEC: AutomergePipelineDocumentCodec = AutomergePipelineDocumentCodec;
#[cfg(feature = "nickel-codec")]
static DEFAULT_NICKEL_CODEC: NickelPipelineCodec = NickelPipelineCodec;

pub fn default_pipeline_codecs() -> PipelineCodecSet<'static> {
    PipelineCodecSet {
        document_codec: default_document_codec(),
        nickel_codec: default_nickel_codec(),
    }
}

#[cfg(feature = "document-codec")]
fn default_document_codec() -> Option<&'static dyn PipelineDocumentCodec> {
    Some(&DEFAULT_DOCUMENT_CODEC)
}

#[cfg(not(feature = "document-codec"))]
fn default_document_codec() -> Option<&'static dyn PipelineDocumentCodec> {
    None
}

#[cfg(feature = "nickel-codec")]
fn default_nickel_codec() -> Option<&'static dyn PipelineNickelCodec> {
    Some(&DEFAULT_NICKEL_CODEC)
}

#[cfg(not(feature = "nickel-codec"))]
fn default_nickel_codec() -> Option<&'static dyn PipelineNickelCodec> {
    None
}

fn missing_document_codec_error() -> PipelineFormatError {
    PipelineFormatError::DataLoading(MISSING_DOCUMENT_CODEC_ERROR.to_string())
}

fn missing_nickel_codec_error() -> PipelineFormatError {
    PipelineFormatError::DataLoading(MISSING_NICKEL_CODEC_ERROR.to_string())
}

fn codecs_with_document_and_default_nickel(
    document_codec: &dyn PipelineDocumentCodec,
) -> PipelineCodecSet<'_> {
    PipelineCodecSet {
        document_codec: Some(document_codec),
        nickel_codec: default_nickel_codec(),
    }
}
