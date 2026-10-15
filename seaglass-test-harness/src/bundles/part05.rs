#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
/// Build one redacted text artifact from the compatibility positional API.
pub fn plan_text_artifact(
    file_name: &str,
    text: &str,
    max_bytes: u64,
) -> Result<PlannedFailureArtifact, FailureArtifactManifestError> {
    plan_text_artifact_from_facts(TextArtifactFacts {
        file_name,
        text,
        max_bytes,
    })
}

/// Build one redacted text artifact from explicit driver-neutral facts.
pub fn plan_text_artifact_from_facts(
    facts: TextArtifactFacts<'_>,
) -> Result<PlannedFailureArtifact, FailureArtifactManifestError> {
    if facts.max_bytes == 0 {
        return Err(FailureArtifactManifestError::EmptyByteLimit);
    }
    let max_bytes = artifact_byte_limit_usize(facts.max_bytes)?;
    plan_text_artifact_usize(TextArtifactParts {
        file_name: facts.file_name,
        text: facts.text,
        max_bytes,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_optional_text_artifact(
    artifacts: &mut Vec<PlannedFailureArtifact>,
    policy: TextArtifactPolicy,
    text: Option<&str>,
) -> Result<(), FailureArtifactManifestError> {
    if let Some(text) = text {
        artifacts.push(plan_text_artifact_usize(TextArtifactParts {
            file_name: policy.file_name,
            text,
            max_bytes: policy.max_bytes,
        })?);
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_bytes_artifact(
    artifacts: &mut Vec<PlannedFailureArtifact>,
    file_name: &str,
    contents: Vec<u8>,
) -> Result<(), FailureArtifactManifestError> {
    artifacts.push(planned_artifact(file_name, contents)?);
    Ok(())
}

fn planned_artifact(
    file_name: &str,
    contents: Vec<u8>,
) -> Result<PlannedFailureArtifact, FailureArtifactManifestError> {
    validate_artifact_file_name(file_name)?;
    Ok(PlannedFailureArtifact {
        file_name: file_name.to_owned(),
        contents,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn validate_artifact_file_name(file_name: &str) -> Result<(), FailureArtifactManifestError> {
    if file_name.is_empty() {
        return Err(FailureArtifactManifestError::EmptyFileName);
    }
    let is_reserved_name = file_name == "." || file_name == "..";
    let has_separator = file_name.contains(POSIX_PATH_SEPARATOR)
        || file_name.contains(WINDOWS_PATH_SEPARATOR);
    if is_reserved_name || has_separator {
        return Err(FailureArtifactManifestError::UnsafeFileName(
            file_name.to_owned(),
        ));
    }
    Ok(())
}

fn write_best_effort<C: AsRef<[u8]>>(path: &std::path::Path, contents: C, artifact_name: &str) {
    if let Err(error) = std::fs::write(path, contents.as_ref()) {
        tracing::warn!(
            artifact_name,
            path = %path.display(),
            error = %error,
            "failed to write failure bundle artifact"
        );
    }
}

fn redact_console_logs(logs: &[crate::driver::ConsoleEntry]) -> Vec<crate::driver::ConsoleEntry> {
    logs.iter()
        .map(|entry| crate::driver::ConsoleEntry {
            level: entry.level.clone(),
            text: redact_sensitive_text(&entry.text),
        })
        .collect()
}

fn redact_and_truncate(text: &str, max_bytes: usize) -> String {
    truncate_string(&redact_sensitive_text(text), max_bytes)
}

fn redact_sensitive_text(text: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    let mut token = String::new();

    for ch in text.chars() {
        if ch.is_whitespace() {
            push_redacted_token(&mut redacted, &token);
            token.clear();
            redacted.push(ch);
        } else {
            token.push(ch);
        }
    }
    push_redacted_token(&mut redacted, &token);

    redacted
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_redacted_token(output: &mut String, token: &str) {
    if token.is_empty() {
        return;
    }

    if contains_sensitive_marker(token) {
        output.push_str(REDACTED_ARTIFACT_TEXT);
    } else {
        output.push_str(token);
    }
}

fn contains_sensitive_marker(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    SENSITIVE_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
}

fn plan_text_artifact_usize(
    parts: TextArtifactParts<'_>,
) -> Result<PlannedFailureArtifact, FailureArtifactManifestError> {
    let contents = redact_and_truncate(parts.text, parts.max_bytes).into_bytes();
    planned_artifact(parts.file_name, contents)
}

fn artifact_byte_limit_usize(max_bytes: u64) -> Result<usize, FailureArtifactManifestError> {
    usize::try_from(max_bytes)
        .map_err(|_| FailureArtifactManifestError::ByteLimitTooLarge { max_bytes })
}

/// Truncate a string to at most `max_bytes` bytes at a char boundary.
fn truncate_string(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        s.to_owned()
    } else {
        let mut end = max_bytes;
        while !s.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        let mut out = s[..end].to_owned();
        out.push_str(TRUNCATION_NOTICE);
        out
    }
}

#[cfg(test)]
mod tests;
