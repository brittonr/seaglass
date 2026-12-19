//! Host-authorized process-port auto-discovery and live BLAKE3 binary attestation classification.
//!
//! Deterministically scans authorized roots (sorted, iterative bounded depth <= 2, symlink-safe
//! and containment-checked) for `*.process-port.ncl` and `*.process-port.json` descriptors.

const MAX_DISCOVERY_DEPTH: u8 = 2;
const MAX_DISCOVERED_ENTRIES: usize = 4_096;
const MAX_SCANNED_DIRS: usize = 4_096;
const JSON_DESCRIPTOR_SUFFIX: &str = ".process-port.json";
const NICKEL_DESCRIPTOR_SUFFIX: &str = ".process-port.ncl";

/// Live binary attestation classification for one discovered process-port descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessPortAttestationStatus {
    PinnedMatch,
    PinnedDrift,
    Unpinned,
    MissingBinary,
}

impl ProcessPortAttestationStatus {
    /// Stable lowercase snake_case representation for CLI, daemon, and UI surfaces.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every ProcessPortAttestationStatus variant has a stable snake_case name"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PinnedMatch => "pinned_match",
            Self::PinnedDrift => "pinned_drift",
            Self::Unpinned => "unpinned",
            Self::MissingBinary => "missing_binary",
        }
    }
}

/// Discovered host-authorized process-port descriptor with live BLAKE3 attestation metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessPortDiscoveryEntry {
    pub config_path: std::path::PathBuf,
    pub provider_names: Vec<String>,
    pub executable_blake3_pinned: Option<String>,
    pub executable_blake3_live: Option<String>,
    pub attestation_status: ProcessPortAttestationStatus,
}

/// Deterministically discover `*.process-port.ncl` and `*.process-port.json` descriptors under
/// `authorized_roots` (sorted, bounded depth <= 2, symlink-safe / containment-checked), parse
/// each `ProcessPortHostConfig`, hash each executable via BLAKE3, and classify attestation status.
pub fn discover_authorized_process_ports(
    authorized_roots: &[std::path::PathBuf],
) -> Result<Vec<ProcessPortDiscoveryEntry>, seaglass_registry_model::ProviderHostError> {
    if authorized_roots.is_empty() {
        return Ok(Vec::new());
    }
    let mut canonical_roots = crate::native::canonicalize_authorized_roots(authorized_roots)?;
    canonical_roots.sort();
    canonical_roots.dedup();
    debug_assert!(!canonical_roots.is_empty());
    debug_assert_eq!(MAX_DISCOVERY_DEPTH, 2);

    let mut state = TraversalState::new();
    for root in &canonical_roots {
        collect_root_descriptors(root.as_path(), &mut state)?;
    }
    state.descriptor_paths.sort();

    let mut entries = Vec::with_capacity(state.descriptor_paths.len());
    for config_path in state.descriptor_paths {
        entries.push(inspect_process_port_config_file(config_path.as_path())?);
    }
    debug_assert!(entries.len() <= MAX_DISCOVERED_ENTRIES);
    Ok(entries)
}

/// Parse one process-port descriptor file (`.json` or `.ncl`), hash its configured executable
/// with BLAKE3, and classify its live `ProcessPortAttestationStatus`.
pub fn inspect_process_port_config_file(
    config_path: &std::path::Path,
) -> Result<ProcessPortDiscoveryEntry, seaglass_registry_model::ProviderHostError> {
    let canonical = crate::native::canonicalize_regular_config_file(config_path)?;
    let config = crate::native::load_process_port_config_file(canonical.as_path())?;
    let executable_path = resolve_executable_path(canonical.as_path(), &config.executable);
    let executable_blake3_live = hash_executable_if_regular(executable_path.as_path());
    let executable_blake3_pinned = config.executable_blake3.clone();
    let attestation_status = classify_attestation(
        executable_blake3_pinned.as_deref(),
        executable_blake3_live.as_deref(),
    );
    let provider_names = derive_descriptor_provider_names(canonical.as_path(), &config.executable);
    debug_assert!(
        !matches!(
            attestation_status,
            ProcessPortAttestationStatus::PinnedMatch
        ) || executable_blake3_pinned == executable_blake3_live
    );
    Ok(ProcessPortDiscoveryEntry {
        config_path: canonical,
        provider_names,
        executable_blake3_pinned,
        executable_blake3_live,
        attestation_status,
    })
}

struct TraversalState {
    visited_dirs: std::collections::BTreeSet<std::path::PathBuf>,
    worklist: std::collections::VecDeque<(std::path::PathBuf, u8)>,
    seen_files: std::collections::BTreeSet<std::path::PathBuf>,
    descriptor_paths: Vec<std::path::PathBuf>,
}

impl TraversalState {
    fn new() -> Self {
        Self {
            visited_dirs: std::collections::BTreeSet::new(),
            worklist: std::collections::VecDeque::new(),
            seen_files: std::collections::BTreeSet::new(),
            descriptor_paths: Vec::new(),
        }
    }
}

fn collect_root_descriptors(
    canonical_root: &std::path::Path,
    state: &mut TraversalState,
) -> Result<(), seaglass_registry_model::ProviderHostError> {
    debug_assert!(canonical_root.is_dir());
    debug_assert!(MAX_SCANNED_DIRS > 0);
    state.visited_dirs.clear();
    state.worklist.clear();
    state.visited_dirs.insert(canonical_root.to_path_buf());
    state
        .worklist
        .push_back((canonical_root.to_path_buf(), 0_u8));
    let mut scanned_dirs = 0_usize;
    while let Some((dir, depth)) = state.worklist.pop_front() {
        if scanned_dirs >= MAX_SCANNED_DIRS
            || state.descriptor_paths.len() >= MAX_DISCOVERED_ENTRIES
        {
            break;
        }
        scanned_dirs = scanned_dirs.saturating_add(1);
        for child in sorted_directory_children(dir.as_path())? {
            if state.descriptor_paths.len() >= MAX_DISCOVERED_ENTRIES {
                break;
            }
            process_directory_child(canonical_root, child.as_path(), depth, state);
        }
    }
    Ok(())
}

fn sorted_directory_children(
    dir: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, seaglass_registry_model::ProviderHostError> {
    let read_dir = std::fs::read_dir(dir).map_err(|_| {
        seaglass_registry_model::ProviderHostError::Configuration(
            "host-authorized process-port directory could not be read".to_string(),
        )
    })?;
    let mut children = Vec::with_capacity(MAX_DISCOVERED_ENTRIES.min(64));
    for entry in read_dir {
        if children.len() >= MAX_DISCOVERED_ENTRIES {
            break;
        }
        if let Ok(item) = entry {
            children.push(item.path());
        }
    }
    children.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    Ok(children)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "canonicalizes filesystem paths and updates traversal state at runtime"
    )
)]
fn process_directory_child(
    canonical_root: &std::path::Path,
    child: &std::path::Path,
    depth: u8,
    state: &mut TraversalState,
) {
    debug_assert!(depth <= MAX_DISCOVERY_DEPTH);
    debug_assert!(canonical_root.is_dir());
    let Ok(canonical_child) = std::fs::canonicalize(child) else {
        return;
    };
    if !canonical_child.starts_with(canonical_root) {
        return;
    }
    if canonical_child.is_dir() {
        if depth < MAX_DISCOVERY_DEPTH && state.visited_dirs.insert(canonical_child.clone()) {
            state
                .worklist
                .push_back((canonical_child, depth.saturating_add(1)));
        }
        return;
    }
    if canonical_child.is_file()
        && is_process_port_descriptor(child)
        && state.seen_files.insert(canonical_child.clone())
    {
        state.descriptor_paths.push(canonical_child);
    }
}

fn is_process_port_descriptor(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|name| {
            let lower = name.to_ascii_lowercase();
            lower.ends_with(JSON_DESCRIPTOR_SUFFIX) || lower.ends_with(NICKEL_DESCRIPTOR_SUFFIX)
        })
}

fn resolve_executable_path(config_path: &std::path::Path, executable: &str) -> std::path::PathBuf {
    let candidate = std::path::Path::new(executable);
    if !candidate.is_absolute() {
        if let Some(joined) = config_path.parent().map(|dir| dir.join(candidate)) {
            if joined.exists() {
                return joined;
            }
        }
    }
    candidate.to_path_buf()
}

fn hash_executable_if_regular(executable_path: &std::path::Path) -> Option<String> {
    let mut file = std::fs::File::open(executable_path).ok()?;
    file.metadata()
        .ok()
        .filter(std::fs::Metadata::is_file)
        .and_then(|_| seaglass_registry_model::process_port_blake3_reader(&mut file).ok())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "str equality comparison is not const fn on stable Rust"
    )
)]
fn classify_attestation(pinned: Option<&str>, live: Option<&str>) -> ProcessPortAttestationStatus {
    let Some(live_digest) = live else {
        return ProcessPortAttestationStatus::MissingBinary;
    };
    match pinned {
        None => ProcessPortAttestationStatus::Unpinned,
        Some(expected) if expected == live_digest => ProcessPortAttestationStatus::PinnedMatch,
        Some(_) => ProcessPortAttestationStatus::PinnedDrift,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "allocates provider name strings from filesystem path stems at runtime"
    )
)]
fn derive_descriptor_provider_names(
    config_path: &std::path::Path,
    executable: &str,
) -> Vec<String> {
    debug_assert!(!JSON_DESCRIPTOR_SUFFIX.is_empty());
    debug_assert!(!NICKEL_DESCRIPTOR_SUFFIX.is_empty());
    if let Some(name) = config_path.file_name().and_then(std::ffi::OsStr::to_str) {
        let lower = name.to_ascii_lowercase();
        let suffix_len = if lower.ends_with(JSON_DESCRIPTOR_SUFFIX) {
            JSON_DESCRIPTOR_SUFFIX.len()
        } else if lower.ends_with(NICKEL_DESCRIPTOR_SUFFIX) {
            NICKEL_DESCRIPTOR_SUFFIX.len()
        } else {
            0
        };
        if suffix_len > 0 && name.len() > suffix_len {
            let stem = &name[..name.len().saturating_sub(suffix_len)];
            if !stem.trim().is_empty() {
                return vec![stem.to_string()];
            }
        }
    }
    std::path::Path::new(executable)
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .filter(|stem| !stem.trim().is_empty())
        .map(|stem| vec![stem.to_string()])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
