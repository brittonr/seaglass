//! Application-owned mapping source contracts and pure preparation logic.

pub const DEFAULT_LIMIT_BYTES: u64 = 1_048_576;
pub const MAX_LIMIT_BYTES: u64 = 16_777_216;

#[cfg(test)]
const TRANSFORMATION_NAME: &str = "Mapping";
#[cfg(test)]
const SOURCE_PARAMETER: &str = "mapping_source";
const PATH_PARAMETER: &str = "mapping_path";
#[cfg(test)]
const FILE_KIND: &str = "file";

/// Validated byte limit for one source observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    max_bytes: u64,
}

impl Limit {
    pub fn new(max_bytes: u64) -> Result<Self, Error> {
        if max_bytes == 0 || max_bytes > MAX_LIMIT_BYTES {
            return Err(Error::InvalidLimit {
                requested_bytes: max_bytes,
                maximum_bytes: MAX_LIMIT_BYTES,
            });
        }
        Ok(Self { max_bytes })
    }

    pub const fn max_bytes(self) -> u64 {
        self.max_bytes
    }
}

impl Default for Limit {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_LIMIT_BYTES,
        }
    }
}

/// Explicit request for one external mapping source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub reference: String,
    pub limit: Limit,
}

/// Bounded mapping source facts returned by an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub reference: String,
    pub content: String,
    pub byte_count: u64,
}

/// Application-owned capability for mapping source observations.
pub trait Port {
    fn resolve(&mut self, request: &Request) -> Result<Observation, Error>;
}

/// Structured source failures without raw I/O or browser types.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("mapping source limit must be between 1 and {maximum_bytes} bytes: {requested_bytes}")]
    InvalidLimit {
        requested_bytes: u64,
        maximum_bytes: u64,
    },
    #[error("mapping source reference is empty")]
    EmptyReference,
    #[error("mapping source is unavailable: {reference}")]
    Unavailable { reference: String },
    #[error("mapping source access was denied: {reference}")]
    Denied { reference: String },
    #[error(
        "mapping source exceeds its byte limit: {reference} ({observed_bytes} > {maximum_bytes})"
    )]
    Oversized {
        reference: String,
        observed_bytes: u64,
        maximum_bytes: u64,
    },
    #[error("mapping source is not valid UTF-8: {reference}")]
    InvalidUtf8 { reference: String },
    #[error("mapping source is malformed: {reference}: {reason}")]
    Malformed { reference: String, reason: String },
    #[error("mapping source adapter is unsupported on this platform: {reference}")]
    Unsupported { reference: String },
    #[error("mapping source content was required for: {reference}")]
    ObservationRequired { reference: String },
    #[error(
        "mapping source observation reference mismatch: expected {expected}, observed {observed}"
    )]
    ReferenceMismatch { expected: String, observed: String },
}

impl Error {
    /// Return the source reference attached to this failure, when present.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every new source failure requires an explicit redacted reference policy"
        )
    )]
    pub fn reference(&self) -> &str {
        match self {
            Self::Unavailable { reference }
            | Self::Denied { reference }
            | Self::InvalidUtf8 { reference }
            | Self::Unsupported { reference }
            | Self::ObservationRequired { reference }
            | Self::Malformed { reference, .. }
            | Self::Oversized { reference, .. } => reference,
            Self::ReferenceMismatch { expected, .. } => expected,
            Self::EmptyReference | Self::InvalidLimit { .. } => "",
        }
    }
}

/// Return the file reference that requires an adapter observation.
pub fn request(
    type_name: &str,
    params: &std::collections::HashMap<String, String>,
    limit: Limit,
) -> Result<Option<Request>, Error> {
    debug_assert!(limit.max_bytes() > 0);
    debug_assert!(limit.max_bytes() <= MAX_LIMIT_BYTES);
    Ok(file_reference(type_name, params)?.map(|reference| Request {
        reference: reference.to_string(),
        limit,
    }))
}

/// Whether a transformation resolves external mapping content at execution.
/// Errors are retained so callers can reject reuse before execution reports them.
pub fn needs_observation(
    type_name: &str,
    params: &std::collections::HashMap<String, String>,
) -> Result<bool, Error> {
    file_reference(type_name, params).map(|reference| reference.is_some())
}

fn file_reference<'a>(
    type_name: &str,
    params: &'a std::collections::HashMap<String, String>,
) -> Result<Option<&'a str>, Error> {
    seaglass_command_model::execution::mapping_file_reference(type_name, params).map_err(
        |seaglass_command_model::execution::MappingSourceError::EmptyReference| {
            Error::EmptyReference
        },
    )
}

/// Deterministically prepare parameters from supplied source facts.
pub fn prepare_params(
    type_name: &str,
    params: &std::collections::HashMap<String, String>,
    observation: Option<&Observation>,
    limit: Limit,
) -> Result<std::collections::HashMap<String, String>, Error> {
    debug_assert!(limit.max_bytes() > 0);
    debug_assert!(limit.max_bytes() <= MAX_LIMIT_BYTES);
    let Some(source_request) = request(type_name, params, limit)? else {
        return Ok(params.clone());
    };
    let observation = observation.ok_or_else(|| Error::ObservationRequired {
        reference: source_request.reference.clone(),
    })?;
    if observation.reference != source_request.reference {
        return Err(Error::ReferenceMismatch {
            expected: source_request.reference,
            observed: observation.reference.clone(),
        });
    }
    validate_observation(observation, source_request.limit)?;

    let mut prepared = params.clone();
    prepared.insert(PATH_PARAMETER.to_string(), observation.content.clone());
    Ok(prepared)
}

/// Validate bounded source facts before transformation dispatch.
pub fn validate_observation(observation: &Observation, limit: Limit) -> Result<(), Error> {
    debug_assert!(!observation.reference.contains('\0'));
    debug_assert!(limit.max_bytes() > 0);
    let actual_bytes = u64::try_from(observation.content.len()).map_err(|_| Error::Malformed {
        reference: observation.reference.clone(),
        reason: "UTF-8 content length exceeds the portable byte-count range".to_string(),
    })?;
    if observation.byte_count != actual_bytes {
        return Err(Error::Malformed {
            reference: observation.reference.clone(),
            reason: "reported byte count does not match UTF-8 content".to_string(),
        });
    }
    if observation.byte_count > limit.max_bytes() {
        return Err(Error::Oversized {
            reference: observation.reference.clone(),
            observed_bytes: observation.byte_count,
            maximum_bytes: limit.max_bytes(),
        });
    }
    if observation.content.trim().is_empty() {
        return Err(Error::Malformed {
            reference: observation.reference.clone(),
            reason: "content is empty".to_string(),
        });
    }
    if observation.content.contains('\0') {
        return Err(Error::Malformed {
            reference: observation.reference.clone(),
            reason: "content contains a NUL character".to_string(),
        });
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Adapter;

/// Adapter used by shells that cannot access native files.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnsupportedAdapter;

impl Port for UnsupportedAdapter {
    fn resolve(&mut self, request: &Request) -> Result<Observation, Error> {
        Err(Error::Unsupported {
            reference: request.reference.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
