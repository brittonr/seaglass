//! Pure input path policy, structured selector validation, and bounded file-size checks.

type ExecError = super::super::ExecutorError;
type LoadPolicy = super::super::data_loading::FileLoadPolicy;

/// Paired JSON/XML selector presence checks.
#[derive(Debug, Clone, Copy)]
pub(in crate::executor) struct StructuredSelectorFlags {
    pub(in crate::executor) has_json_row_pointer: bool,
    pub(in crate::executor) has_json_column_paths: bool,
    pub(in crate::executor) has_xml_row_path: bool,
    pub(in crate::executor) has_xml_column_paths: bool,
}

pub(crate) fn validate_structured_selectors(
    input_format: &str,
    flags: StructuredSelectorFlags,
) -> Result<(), ExecError> {
    debug_assert_ne!(input_format.len(), 0);
    let pairs = [
        (
            "JSON row pointer and column paths",
            "JSON",
            flags.has_json_row_pointer,
            flags.has_json_column_paths,
        ),
        (
            "XML row path and column paths",
            "XML",
            flags.has_xml_row_path,
            flags.has_xml_column_paths,
        ),
    ];
    for (label, expected, has_row, has_columns) in pairs {
        if !has_row && !has_columns {
            continue;
        }
        if !input_format.eq_ignore_ascii_case(expected) {
            return Err(ExecError::Configuration(format!(
                "{label} apply only to a {expected} input format, but this pipeline reads {input_format}"
            )));
        }
        if !has_row || !has_columns {
            return Err(ExecError::Configuration(format!(
                "{label} must be supplied together"
            )));
        }
    }
    debug_assert_eq!(pairs.len(), 2);
    Ok(())
}

/// Validate the static shape of explicit JSON/XML selectors without reading the file.
pub(crate) fn validate_selector_syntax(
    io_config: &crate::schema::IoConfig,
) -> Result<(), ExecError> {
    if let (Some(pointer), Some(columns)) =
        (&io_config.json_row_pointer, &io_config.json_column_paths)
    {
        seaglass_data_io::records::validate_mapped_json_selectors(pointer, columns)
            .map_err(|reason| ExecError::Configuration(format!("JSON mapping: {reason}")))?;
    }
    if let (Some(path), Some(columns)) = (&io_config.xml_row_path, &io_config.xml_column_paths) {
        seaglass_data_io::markup::validate_mapped_xml_selectors(path, columns)
            .map_err(|reason| ExecError::Configuration(format!("XML mapping: {reason}")))?;
    }
    Ok(())
}

pub(in crate::executor) fn approval_root_for_path(file_path: &str) -> std::path::PathBuf {
    let requested = std::path::Path::new(file_path);
    requested
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."))
        .to_path_buf()
}

pub(crate) fn canonicalize_approved_roots(
    policy: &LoadPolicy,
) -> Result<Vec<std::path::PathBuf>, ExecError> {
    policy
        .approved_roots
        .iter()
        .map(|root| {
            root.canonicalize().map_err(|error| {
                ExecError::IoError(format!(
                    "Failed to canonicalize approved root '{}': {error}",
                    root.display()
                ))
            })
        })
        .collect()
}

/// Public preflight: refuse an input whose canonical path escapes the approved roots.
pub fn validate_input_file_paths(file_paths: &[String]) -> Result<(), String> {
    let policy = LoadPolicy::for_input_files(file_paths);
    for file_path in file_paths {
        if validate_input_path(file_path, &policy).is_err() {
            return Err(format!(
                "Input path '{}' is outside approved roots",
                super::inspection::input_file_label(std::path::Path::new(file_path))
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_input_path(
    file_path: &str,
    policy: &LoadPolicy,
) -> Result<std::path::PathBuf, ExecError> {
    if file_path.trim().is_empty() {
        return Err(ExecError::Configuration(
            "Input path must not be empty".to_string(),
        ));
    }
    ensure_whole_file_read_limit_policy(policy)?;

    debug_assert_ne!(file_path.trim().len(), 0, "input path must not be empty");
    debug_assert!(
        policy.max_whole_file_read_bytes > 0,
        "whole-file read limit must be positive"
    );

    let requested = std::path::Path::new(file_path);
    let canonical_path = requested.canonicalize().map_err(|error| {
        ExecError::IoError(format!(
            "Failed to canonicalize input path '{}': {error}",
            requested.display()
        ))
    })?;
    let canonical_roots = canonicalize_approved_roots(policy)?;

    if canonical_roots
        .iter()
        .any(|approved_root| canonical_path.starts_with(approved_root))
    {
        return Ok(canonical_path);
    }

    Err(ExecError::PathNotApproved {
        path: canonical_path,
        approved_roots: canonical_roots,
        label: super::inspection::input_file_label(requested),
    })
}

pub(crate) fn enforce_whole_file_read_limit(
    path: &std::path::Path,
    policy: &LoadPolicy,
) -> Result<u64, ExecError> {
    ensure_whole_file_read_limit_policy(policy)?;
    let size_bytes = std::fs::metadata(path)
        .map_err(|error| {
            ExecError::IoError(format!("Failed to stat '{}': {error}", path.display()))
        })?
        .len();
    if size_bytes > policy.max_whole_file_read_bytes {
        return Err(ExecError::WholeFileReadLimitExceeded {
            path: path.to_path_buf(),
            size_bytes,
            limit_bytes: policy.max_whole_file_read_bytes,
        });
    }
    Ok(size_bytes)
}

pub(super) fn ensure_whole_file_read_limit_policy(policy: &LoadPolicy) -> Result<(), ExecError> {
    if policy.max_whole_file_read_bytes == 0 {
        return Err(ExecError::Configuration(
            "Whole-file read limit must be positive".to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn admit_multi_input_file_set(
    input_files: &[String],
    policy: &LoadPolicy,
) -> Result<(), ExecError> {
    ensure_whole_file_read_limit_policy(policy)?;
    debug_assert!(policy.max_whole_file_read_bytes > 0);
    let mut aggregate_size_bytes: u64 = 0;
    for input_file in input_files {
        let approved_path = validate_input_path(input_file, policy)?;
        let size_bytes = enforce_whole_file_read_limit(&approved_path, policy)?;
        aggregate_size_bytes = aggregate_size_bytes
            .checked_add(size_bytes)
            .ok_or_else(|| ExecError::AggregateInputReadLimitExceeded {
                path: approved_path.clone(),
                aggregate_size_bytes: u64::MAX,
                limit_bytes: policy.max_whole_file_read_bytes,
            })?;
        if aggregate_size_bytes > policy.max_whole_file_read_bytes {
            return Err(ExecError::AggregateInputReadLimitExceeded {
                path: approved_path,
                aggregate_size_bytes,
                limit_bytes: policy.max_whole_file_read_bytes,
            });
        }
    }
    debug_assert!(aggregate_size_bytes <= policy.max_whole_file_read_bytes);
    Ok(())
}
