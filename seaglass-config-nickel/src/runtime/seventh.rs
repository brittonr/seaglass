/// Import search paths for one evaluation.
///
/// On native targets the first entry is a private directory holding the bundled
/// stdlib. It is removed when this value drops, so keep it alive until evaluation
/// has finished reading imports.
struct ImportPaths {
    paths: Vec<std::path::PathBuf>,
    #[cfg(not(target_arch = "wasm32"))]
    _stdlib: crate::stdlib_resolver::StdlibDir,
}

impl std::ops::Deref for ImportPaths {
    type Target = [std::path::PathBuf];

    fn deref(&self) -> &Self::Target {
        &self.paths
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn stdlib_import_paths(
    extra: &[std::path::PathBuf],
) -> Result<ImportPaths, seaglass_nickel_eval::NickelError> {
    let path_count = extra.len().saturating_add(BUNDLED_STDLIB_PATH_COUNT);
    let mut paths = Vec::with_capacity(path_count);
    let stdlib = crate::stdlib_resolver::try_stdlib_dir().map_err(|error| {
        seaglass_nickel_eval::NickelError::StdlibResolution {
            import_name: "bundled stdlib".to_string(),
            message: error.to_string(),
        }
    })?;
    paths.push(stdlib.path().to_path_buf());
    paths.extend(extra.iter().cloned());
    Ok(ImportPaths {
        paths,
        _stdlib: stdlib,
    })
}

#[cfg(target_arch = "wasm32")]
fn stdlib_import_paths(
    extra: &[std::path::PathBuf],
) -> Result<ImportPaths, seaglass_nickel_eval::NickelError> {
    Ok(ImportPaths {
        paths: extra.to_vec(),
    })
}

// Native evaluation borrows source; only WASM import expansion needs owned text.
#[cfg(target_arch = "wasm32")]
fn preprocess_source(source: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Owned(crate::stdlib_resolver::preprocess_stdlib_imports(source))
}

#[cfg(not(target_arch = "wasm32"))]
const fn preprocess_source(source: &str) -> std::borrow::Cow<'_, str> {
    std::borrow::Cow::Borrowed(source)
}

// Nickel contract failures can print authored source, pipeline graph validation can quote node IDs,
// and typed deserialization can echo arbitrary values. Keep error categories, not credentials.
/// Whether a diagnostic line holds a `'` that is not inside a double-quoted string.
///
/// A regex such as `"[^']+"` legitimately holds a quote; only an unquoted one is the
/// single-quote mistake.
fn single_quote_outside_string(diagnostic: &str) -> bool {
    diagnostic.lines().any(|line| {
        let mut is_in_string = false;
        let mut is_escaped = false;
        for character in line.chars() {
            if is_escaped {
                is_escaped = false;
                continue;
            }
            match character {
                '\\' if is_in_string => is_escaped = true,
                '"' => is_in_string = !is_in_string,
                '\'' if !is_in_string => return true,
                _ => {}
            }
        }
        false
    })
}

/// Start of the message this module substitutes for a withheld diagnostic.
const REDACTED_AUTHORED_MARKER: &str = "invalid authored Nickel ";

fn redact_sensitive_pipeline_error(
    error: seaglass_nickel_eval::NickelError,
) -> seaglass_nickel_eval::NickelError {
    redact_sensitive_authored_error(error, "pipeline")
}

fn redact_sensitive_mapping_error(
    error: seaglass_nickel_eval::NickelError,
) -> seaglass_nickel_eval::NickelError {
    redact_sensitive_authored_error(error, "mapping")
}

fn diagnostic_contains_sensitive_marker(scanned: &str) -> bool {
    let has_at_marker = scanned.contains('@') || scanned.contains("%40");
    let has_inline_credential =
        seaglass_kernel::pipeline::ProviderEndpointSpec::value_contains_inline_credentials(scanned);
    let has_sensitive_param = scanned
        .split(|character: char| {
            !character.is_ascii_alphanumeric() && !matches!(character, '_' | '-' | '.' | '%')
        })
        .any(seaglass_kernel::pipeline::ProviderEndpointSpec::param_is_sensitive);
    has_at_marker || has_inline_credential || has_sensitive_param
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn redact_sensitive_authored_error(
    error: seaglass_nickel_eval::NickelError,
    kind: &'static str,
) -> seaglass_nickel_eval::NickelError {
    debug_assert!(!kind.is_empty(), "authored layer kind must not be empty");
    debug_assert!(
        !REDACTED_AUTHORED_MARKER.is_empty(),
        "redacted authored marker must not be empty"
    );

    // This contract is constructed below from a fixed field name and never embeds input values.
    if kind == "pipeline"
        && matches!(
            &error,
            seaglass_nickel_eval::NickelError::ContractViolation { contract, .. }
                if contract == "PipelineEndpointCredentials"
        )
    {
        return error;
    }

    // Cloned: the redaction below consumes `error`, and an error path may allocate.
    let message = match &error {
        seaglass_nickel_eval::NickelError::Evaluation { message, .. }
        | seaglass_nickel_eval::NickelError::ContractViolation { message, .. } => message.clone(),
        // Serde can quote values without any recognizable credential marker.
        seaglass_nickel_eval::NickelError::Deserialization(_) => {
            return seaglass_nickel_eval::NickelError::Deserialization(format!(
                "invalid typed {kind} projection"
            ));
        }
        _ => return error,
    };
    let message_text = message.as_str();
    // The replacement text below names credentials, so a second pass (the contract layer
    // redacts, then the pipeline layer redacts the result) matched its own marker and
    // rewrote the layer name. An already-replaced message has nothing left to leak.
    if message_text.starts_with(REDACTED_AUTHORED_MARKER) {
        return error;
    }
    // Nickel's own "unexpected token" headline is not a credential name; scanning
    // it withheld every parse error. Quoted source lines are still scanned.
    let scanned = message_text.replace(NICKEL_UNEXPECTED_TOKEN, "");
    if !diagnostic_contains_sensitive_marker(&scanned) {
        return with_single_quote_hint(error, &message);
    }

    let redacted = redacted_authored_message(RedactedDiagnostic {
        kind,
        diagnostic: &message,
    });
    match error {
        seaglass_nickel_eval::NickelError::Evaluation {
            location,
            diagnostic_context,
            ..
        } => seaglass_nickel_eval::NickelError::Evaluation {
            message: redacted,
            location,
            diagnostic_context,
        },
        seaglass_nickel_eval::NickelError::ContractViolation {
            contract,
            location,
            diagnostic_context,
            ..
        } => seaglass_nickel_eval::NickelError::ContractViolation {
            message: redacted,
            contract,
            location,
            diagnostic_context,
        },
        other => other,
    }
}

const NICKEL_UNEXPECTED_TOKEN: &str = "unexpected token";
const SINGLE_QUOTE_HINT: &str =
    "; the offending line holds a single quote: Nickel strings use double quotes, and \
     a single quote starts an enum tag";

fn names_single_quote_mistake(diagnostic: &str) -> bool {
    diagnostic.contains(NICKEL_UNEXPECTED_TOKEN) && single_quote_outside_string(diagnostic)
}

/// A kept diagnostic gains the same single-quote hint a withheld one gets.
fn with_single_quote_hint(
    error: seaglass_nickel_eval::NickelError,
    diagnostic: &str,
) -> seaglass_nickel_eval::NickelError {
    debug_assert!(
        !SINGLE_QUOTE_HINT.is_empty(),
        "single-quote hint text must not be empty"
    );
    if !names_single_quote_mistake(diagnostic) {
        return error;
    }
    debug_assert!(
        !diagnostic.is_empty(),
        "diagnostic naming a single-quote mistake must not be empty"
    );
    let hinted = format!("{}{SINGLE_QUOTE_HINT}", diagnostic.trim_end());
    match error {
        seaglass_nickel_eval::NickelError::Evaluation {
            location,
            diagnostic_context,
            ..
        } => seaglass_nickel_eval::NickelError::Evaluation {
            message: hinted,
            location,
            diagnostic_context,
        },
        seaglass_nickel_eval::NickelError::ContractViolation {
            contract,
            location,
            diagnostic_context,
            ..
        } => seaglass_nickel_eval::NickelError::ContractViolation {
            message: hinted,
            contract,
            location,
            diagnostic_context,
        },
        other => other,
    }
}

struct RedactedDiagnostic<'a> {
    kind: &'a str,
    diagnostic: &'a str,
}

/// The replacement message for a withheld diagnostic.
///
/// The diagnostic can quote contract text that names credential fields, so it is replaced
/// wholesale; `kind` still says which layer failed. Controlled hints retain only the
/// cause or shape of a mistake, never paths or source values. Missing-import causes
/// are recognized in the diagnostic header, not quoted source excerpts. An unexpected
/// token with a single quote can still name Nickel's string-delimiter mistake.
fn redacted_authored_message(input: RedactedDiagnostic<'_>) -> String {
    let mut message = format!(
        "invalid authored Nickel {}; diagnostic omitted because source may contain credentials",
        input.kind
    );
    if input
        .diagnostic
        .lines()
        .next()
        .is_some_and(|header| header.contains("could not find import"))
    {
        message.push_str("; could not find import");
    }
    if names_single_quote_mistake(input.diagnostic) {
        message.push_str(SINGLE_QUOTE_HINT);
    }
    message
}
