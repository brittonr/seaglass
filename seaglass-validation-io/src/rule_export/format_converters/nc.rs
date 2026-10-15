//! Nickel format converter for validation rules
//!
//! Functional core: pure Nickel serialization/deserialization of validation rules.

use super::*;

const MAX_NICKEL_RULE_IMPORT_BYTES: usize = 262_144;
const DENIED_NICKEL_RULE_IMPORT_TOKENS: &[&str] = &["import", "fun", "let", "rec", "match"];

/// Validate Nickel rule import source before evaluation.
///
/// Rule imports are treated as inert serialized data. Imports, functions, lets,
/// recursion, and pattern matching are rejected before Nickel evaluation so a
/// user-supplied `.ncl` rule file cannot reach filesystem import resolution or
/// expensive/non-data evaluation forms.
pub fn validate_nickel_rule_import_source(data: &str) -> Result<(), ValidationRuleExportError> {
    if data.len() > MAX_NICKEL_RULE_IMPORT_BYTES {
        return Err(ValidationRuleExportError::Validation(format!(
            "Nickel rule import exceeds {MAX_NICKEL_RULE_IMPORT_BYTES} byte limit"
        )));
    }

    for token in nickel_tokens_outside_strings(data) {
        if DENIED_NICKEL_RULE_IMPORT_TOKENS.contains(&token.as_str()) {
            return Err(ValidationRuleExportError::Validation(format!(
                "Nickel rule import rejected non-data token: {token}"
            )));
        }
    }
    Ok(())
}

fn nickel_tokens_outside_strings(source: &str) -> Vec<String> {
    debug_assert!(!DENIED_NICKEL_RULE_IMPORT_TOKENS.is_empty());
    debug_assert!(MAX_NICKEL_RULE_IMPORT_BYTES > 0);
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut is_in_string = false;
    let mut is_escaped = false;
    let mut is_in_comment = false;

    for ch in source.chars() {
        if consume_comment_char(ch, &mut is_in_comment) {
            continue;
        }
        if consume_string_char(ch, &mut is_in_string, &mut is_escaped) {
            continue;
        }
        if ch == '#' {
            flush_token(&mut tokens, &mut token);
            is_in_comment = true;
            continue;
        }
        if ch == '"' {
            flush_token(&mut tokens, &mut token);
            is_in_string = true;
            continue;
        }
        if ch == '_' || ch.is_ascii_alphanumeric() {
            token.push(ch);
        } else {
            flush_token(&mut tokens, &mut token);
        }
    }
    flush_token(&mut tokens, &mut token);
    tokens
}

fn consume_comment_char(ch: char, is_in_comment: &mut bool) -> bool {
    if !*is_in_comment {
        return false;
    }
    if ch == '\n' {
        *is_in_comment = false;
    }
    true
}

fn consume_string_char(ch: char, is_in_string: &mut bool, is_escaped: &mut bool) -> bool {
    if !*is_in_string {
        return false;
    }
    if *is_escaped {
        *is_escaped = false;
        return true;
    }
    match ch {
        '\\' => *is_escaped = true,
        '"' => *is_in_string = false,
        _ => {}
    }
    true
}

fn flush_token(tokens: &mut Vec<String>, token: &mut String) {
    if !token.is_empty() {
        tokens.push(std::mem::take(token));
    }
}

/// Nickel format converter
pub struct NickelConverter;

impl NickelConverter {
    pub fn new() -> Self {
        Self
    }
}

impl FormatConverter for NickelConverter {
    fn to_string(
        &self,
        data: &ValidationRuleExport,
        _pretty_print: bool,
    ) -> Result<String, ValidationRuleExportError> {
        // Nickel serializer always emits indented output
        seaglass_nickel_eval::to_nickel(data)
            .map_err(|e| ValidationRuleExportError::Serialization(e.to_string()))
    }

    fn parse_string(&self, data: &str) -> Result<ValidationRuleExport, ValidationRuleExportError> {
        validate_nickel_rule_import_source(data)?;
        seaglass_config_nickel::evaluate_str::<ValidationRuleExport>(data)
            .map_err(|e| ValidationRuleExportError::Deserialization(e.to_string()))
    }

    fn format(&self) -> ExportFormat {
        ExportFormat::Nickel
    }

    fn validate(&self, data: &ValidationRuleExport) -> Result<(), ValidationRuleExportError> {
        if data.rules.is_empty() {
            return Err(ValidationRuleExportError::Validation(
                "Nickel export requires at least one rule".to_string(),
            ));
        }

        // Check for characters that would need quoting in Nickel field names
        for rule in &data.rules {
            if rule.id.contains('.') || rule.id.contains('[') || rule.id.contains(']') {
                return Err(ValidationRuleExportError::Validation(format!(
                    "Rule ID '{}' contains characters not suitable for Nickel field names",
                    rule.id
                )));
            }
        }

        Ok(())
    }
}

impl Default for NickelConverter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickel_rule_import_sandbox_rejects_imports_before_evaluation() {
        let error = validate_nickel_rule_import_source(r#"import "/tmp/secret.ncl""#)
            .expect_err("imports should be rejected");

        assert!(error.to_string().contains("non-data token: import"));
    }

    #[test]
    fn nickel_rule_import_sandbox_rejects_non_data_forms() {
        for source in [
            "let x = 1 in x",
            "fun x => x",
            "rec { x = 1 }",
            "match 1 { _ => 1 }",
        ] {
            let error = validate_nickel_rule_import_source(source)
                .expect_err("non-data forms should be rejected");
            assert!(error.to_string().contains("rejected non-data token"));
        }
    }

    #[test]
    fn nickel_rule_import_sandbox_ignores_tokens_inside_strings_and_comments() {
        validate_nickel_rule_import_source(
            r#"{
                metadata = { version = "1.0.0", description = "literal import token" },
                # import in comment is inert
                rules = [],
                collections = {},
                dependencies = {},
            }"#,
        )
        .expect("inert string/comment tokens should be accepted");
    }

    #[test]
    fn nickel_rule_import_sandbox_rejects_oversized_source() {
        let oversized_source_bytes = " ".repeat(MAX_NICKEL_RULE_IMPORT_BYTES.saturating_add(1));
        let error = validate_nickel_rule_import_source(&oversized_source_bytes)
            .expect_err("oversized import should be rejected");

        assert!(error.to_string().contains("exceeds"));
    }
}
