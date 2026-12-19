//! Product-owned policy and shell for durable user-visible output publication.

use std::path::Path;
#[cfg(any(target_os = "linux", target_os = "android"))]
use std::sync::atomic::{AtomicU64, Ordering};

const STAGE_COLLISION_ATTEMPT_LIMIT: usize = 16;
const PRIVATE_RECEIPT_FILE_MODE: u32 = 0o600;
const USER_EXPORT_FILE_MODE: u32 = 0o644;
const PRIVATE_RECEIPT_MAXIMUM_PAYLOAD_BYTES: usize = 67_108_864;
const USER_EXPORT_MAXIMUM_PAYLOAD_BYTES: usize = 1_073_741_824;

#[cfg(any(target_os = "linux", target_os = "android"))]
static STAGE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Product-owned CLI output classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputPublicationClass {
    /// A receipt that can contain private execution details.
    PrivateReceipt,
    /// A user-requested data or summary export.
    UserExport,
    /// A user export that must not replace an existing destination entry.
    NewUserExport,
}

/// Platform capability used by the pure planner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputPublicationPlatform {
    /// Linux-style directory capabilities are available.
    LinuxLike,
    /// No reviewed publication policy exists for this platform.
    Unsupported,
}

/// Product replacement policy selected by an output class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputReplacementPolicy {
    /// Replace an existing non-directory destination.
    Replace,
    /// Atomically refuse replacement of any existing destination entry.
    NoReplace,
}

/// Pure planner input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutputPublicationFacts<'a> {
    /// One destination leaf, without path separators.
    pub destination_leaf: &'a str,
    /// Exact payload size.
    pub payload_bytes: usize,
    /// Product-owned output class.
    pub class: OutputPublicationClass,
    /// Reviewed platform capability.
    pub platform: OutputPublicationPlatform,
}

/// Admitted publication plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutputPublicationPlan {
    /// One destination leaf under an already-opened parent directory.
    pub destination_leaf: String,
    /// Exact payload size.
    pub payload_bytes: usize,
    /// Maximum payload size for this class.
    pub maximum_payload_bytes: usize,
    /// Exact final Unix permission bits.
    pub final_mode: u32,
    /// Product replacement policy.
    pub replacement: OutputReplacementPolicy,
    /// Product-owned output class.
    pub class: OutputPublicationClass,
}

/// Stable planner rejection.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum OutputPublicationPlanError {
    /// The destination does not name one safe leaf.
    #[error("output publication target must include one safe UTF-8 file name")]
    InvalidDestinationLeaf,
    /// The class-specific payload bound was exceeded.
    #[error("{class:?} payload has {actual} bytes, above the {maximum}-byte bound")]
    PayloadLimitExceeded {
        /// Product output class.
        class: OutputPublicationClass,
        /// Reviewed maximum.
        maximum: usize,
        /// Supplied payload size.
        actual: usize,
    },
    /// No reviewed policy exists for the target platform.
    #[error("output publication has no reviewed policy for this platform")]
    UnsupportedPlatform,
}

/// Destination state after a failed publication attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputCommitState {
    /// The destination was not committed by this attempt.
    NotCommitted,
    /// The destination was committed, but required durability is unknown.
    CommittedDurabilityUnknown,
}

/// Successful durable publication receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutputPublicationReceipt {
    /// Product output class.
    pub class: OutputPublicationClass,
    /// Exact committed payload size.
    pub payload_bytes: usize,
    /// Required parent synchronization completed.
    pub parent_synchronized: bool,
}

/// Publication failure with explicit commit state.
#[derive(Debug, thiserror::Error)]
#[error("output publication failed ({commit_state:?}): {reason}")]
pub struct OutputPublicationError {
    /// Whether this attempt committed the destination.
    pub commit_state: OutputCommitState,
    /// I/O category; only clean destination conflicts use `AlreadyExists`.
    pub kind: std::io::ErrorKind,
    /// Stable diagnostic text.
    pub reason: String,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Unicode control-character iteration is not available through stable const APIs"
    )
)]
fn valid_leaf(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && !value.contains('/')
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new publication classes must fail compilation until limits, permissions, and replacement policy are defined"
    )
)]
const fn class_policy(class: OutputPublicationClass) -> (usize, u32, OutputReplacementPolicy) {
    match class {
        OutputPublicationClass::PrivateReceipt => (
            PRIVATE_RECEIPT_MAXIMUM_PAYLOAD_BYTES,
            PRIVATE_RECEIPT_FILE_MODE,
            OutputReplacementPolicy::Replace,
        ),
        OutputPublicationClass::UserExport => (
            USER_EXPORT_MAXIMUM_PAYLOAD_BYTES,
            USER_EXPORT_FILE_MODE,
            OutputReplacementPolicy::Replace,
        ),
        OutputPublicationClass::NewUserExport => (
            USER_EXPORT_MAXIMUM_PAYLOAD_BYTES,
            USER_EXPORT_FILE_MODE,
            OutputReplacementPolicy::NoReplace,
        ),
    }
}

/// Plan output publication without filesystem effects.
// r[impl durable-publication.cli-output-publication]
pub fn plan_output_publication(
    facts: OutputPublicationFacts<'_>,
) -> Result<OutputPublicationPlan, OutputPublicationPlanError> {
    validate_publication_destination(&facts)?;
    let (maximum_payload_bytes, final_mode, replacement) = class_policy(facts.class);
    validate_publication_payload(&facts, maximum_payload_bytes)?;
    Ok(OutputPublicationPlan {
        destination_leaf: facts.destination_leaf.to_string(),
        payload_bytes: facts.payload_bytes,
        maximum_payload_bytes,
        final_mode,
        replacement,
        class: facts.class,
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "destination validation delegates to Unicode leaf checks that are not const"
    )
)]
fn validate_publication_destination(
    facts: &OutputPublicationFacts<'_>,
) -> Result<(), OutputPublicationPlanError> {
    if facts.platform == OutputPublicationPlatform::Unsupported {
        return Err(OutputPublicationPlanError::UnsupportedPlatform);
    }
    if !valid_leaf(facts.destination_leaf) {
        return Err(OutputPublicationPlanError::InvalidDestinationLeaf);
    }
    Ok(())
}

const fn validate_publication_payload(
    facts: &OutputPublicationFacts<'_>,
    maximum_payload_bytes: usize,
) -> Result<(), OutputPublicationPlanError> {
    if facts.payload_bytes > maximum_payload_bytes {
        return Err(OutputPublicationPlanError::PayloadLimitExceeded {
            class: facts.class,
            maximum: maximum_payload_bytes,
            actual: facts.payload_bytes,
        });
    }
    Ok(())
}

fn publication_parent(path: &Path) -> &Path {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    }
}

fn destination_leaf(path: &Path) -> Result<&str, OutputPublicationPlanError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or(OutputPublicationPlanError::InvalidDestinationLeaf)
}

fn current_platform() -> OutputPublicationPlatform {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        OutputPublicationPlatform::LinuxLike
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        OutputPublicationPlatform::Unsupported
    }
}

fn plan_error(error: OutputPublicationPlanError) -> OutputPublicationError {
    OutputPublicationError {
        commit_state: OutputCommitState::NotCommitted,
        kind: std::io::ErrorKind::Other,
        reason: error.to_string(),
    }
}

/// Publish complete bytes with class-specific replacement, permission, and durability policy.
// r[impl durable-publication.cli-output-publication]
pub fn publish_output(
    path: &Path,
    bytes: &[u8],
    class: OutputPublicationClass,
) -> Result<OutputPublicationReceipt, OutputPublicationError> {
    let leaf = destination_leaf(path).map_err(plan_error)?;
    let plan = plan_output_publication(OutputPublicationFacts {
        destination_leaf: leaf,
        payload_bytes: bytes.len(),
        class,
        platform: current_platform(),
    })
    .map_err(plan_error)?;
    publish_planned_output(path, bytes, &plan)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
struct OutputStageNames<'a> {
    destination_leaf: &'a str,
    process_id: u32,
}

#[cfg(any(target_os = "linux", target_os = "android"))]
impl durable_file_publication::shell::StageNameSource for OutputStageNames<'_> {
    fn next_stage_leaf(&mut self) -> String {
        let sequence = STAGE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        format!(
            ".{}.seaglass-output-{}-{}.tmp",
            self.destination_leaf, self.process_id, sequence
        )
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn publish_planned_output(
    path: &Path,
    bytes: &[u8],
    plan: &OutputPublicationPlan,
) -> Result<OutputPublicationReceipt, OutputPublicationError> {
    let mut names = OutputStageNames {
        destination_leaf: &plan.destination_leaf,
        process_id: std::process::id(),
    };
    publish_with_names(path, bytes, plan, &mut names)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn publish_with_names<N>(
    path: &Path,
    bytes: &[u8],
    plan: &OutputPublicationPlan,
    names: &mut N,
) -> Result<OutputPublicationReceipt, OutputPublicationError>
where
    N: durable_file_publication::shell::StageNameSource,
{
    let mut publication = open_publication_directory(path)?;
    let request = publication_request(plan);
    let classification =
        durable_file_publication::shell::publish_one_file(&mut publication, names, &request, bytes)
            .map_err(|error| {
                publication_error(format!(
                    "invalid durable publication classification: {error:?}"
                ))
            })?;
    map_disposition(classification.disposition, plan)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn open_publication_directory(
    path: &Path,
) -> Result<durable_file_publication::shell::LinuxDirectory, OutputPublicationError> {
    let directory = std::fs::File::open(publication_parent(path)).map_err(|error| {
        publication_error(format!("cannot open output parent directory: {error}"))
    })?;
    durable_file_publication::shell::LinuxDirectory::from_open_directory(directory).map_err(
        |error| publication_error(format!("cannot acquire output parent capability: {error}")),
    )
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "publication requests clone owned paths and new replacement policies require explicit durable mapping"
    )
)]
fn publication_request(
    plan: &OutputPublicationPlan,
) -> durable_file_publication::core::PublicationRequest {
    use durable_file_publication::core::{DurabilityMode, PublicationRequest, ReplacementMode};

    let replacement = match plan.replacement {
        OutputReplacementPolicy::Replace => ReplacementMode::Replace,
        OutputReplacementPolicy::NoReplace => ReplacementMode::NoReplace,
    };
    PublicationRequest {
        destination_leaf: plan.destination_leaf.clone(),
        payload_bytes: plan.payload_bytes,
        maximum_payload_bytes: plan.maximum_payload_bytes,
        collision_attempt_limit: STAGE_COLLISION_ATTEMPT_LIMIT,
        final_mode: plan.final_mode,
        replacement,
        durability: DurabilityMode::DurabilityRequired,
    }
}

fn publication_error(reason: String) -> OutputPublicationError {
    OutputPublicationError {
        commit_state: OutputCommitState::NotCommitted,
        kind: std::io::ErrorKind::Other,
        reason,
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn map_disposition(
    disposition: durable_file_publication::core::PublicationDisposition,
    plan: &OutputPublicationPlan,
) -> Result<OutputPublicationReceipt, OutputPublicationError> {
    use durable_file_publication::core::PublicationDisposition;

    match disposition {
        PublicationDisposition::CommittedAndParentSynchronized => Ok(committed_receipt(plan)),
        PublicationDisposition::CommittedDurabilityUnknown => Err(durability_error(
            "destination committed, but required parent durability is unknown",
        )),
        PublicationDisposition::NotCommitted { failure, cleanup } => Err(publication_error(
            format!("destination not committed: {failure:?}; stage cleanup: {cleanup:?}"),
        )),
        PublicationDisposition::DestinationExists { cleanup } => {
            Err(destination_exists_error(cleanup))
        }
        PublicationDisposition::CommittedVisibilityOnly => Err(durability_error(
            "destination committed without required parent synchronization",
        )),
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn destination_exists_error(
    cleanup: durable_file_publication::core::CleanupDisposition,
) -> OutputPublicationError {
    use durable_file_publication::core::CleanupDisposition;

    OutputPublicationError {
        commit_state: OutputCommitState::NotCommitted,
        kind: match cleanup {
            CleanupDisposition::Failed => std::io::ErrorKind::Other,
            CleanupDisposition::NotNeeded | CleanupDisposition::Removed => {
                std::io::ErrorKind::AlreadyExists
            }
        },
        reason: format!("destination exists; stage cleanup: {cleanup:?}"),
    }
}

fn committed_receipt(plan: &OutputPublicationPlan) -> OutputPublicationReceipt {
    OutputPublicationReceipt {
        class: plan.class,
        payload_bytes: plan.payload_bytes,
        parent_synchronized: true,
    }
}

fn durability_error(reason: &'static str) -> OutputPublicationError {
    OutputPublicationError {
        commit_state: OutputCommitState::CommittedDurabilityUnknown,
        kind: std::io::ErrorKind::Other,
        reason: reason.to_string(),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn publish_planned_output(
    _path: &Path,
    _bytes: &[u8],
    _plan: &OutputPublicationPlan,
) -> Result<OutputPublicationReceipt, OutputPublicationError> {
    Err(plan_error(OutputPublicationPlanError::UnsupportedPlatform))
}

#[cfg(test)]
mod tests;
