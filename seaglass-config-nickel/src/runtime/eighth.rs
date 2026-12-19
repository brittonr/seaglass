#[cfg(test)]
mod tests {
    use super::*;

    fn contract_violation(message: &str) -> seaglass_nickel_eval::NickelError {
        seaglass_nickel_eval::NickelError::ContractViolation {
            message: message.to_string(),
            contract: "PipelineStrict".to_string(),
            location: Some(seaglass_nickel_eval::SourceLocation {
                file: Some("p.ncl".to_string()),
                line: 7,
                col: 3,
            }),
            diagnostic_context: Some(Box::new(
                seaglass_nickel_eval::NickelDiagnosticContext::default(),
            )),
        }
    }

    fn message_of(error: &seaglass_nickel_eval::NickelError) -> &str {
        match error {
            seaglass_nickel_eval::NickelError::ContractViolation { message, .. }
            | seaglass_nickel_eval::NickelError::Evaluation { message, .. } => message,
            other => panic!("unexpected variant: {other:?}"),
        }
    }

    #[test]
    fn missing_import_causes_survive_redaction_without_paths_or_credentials() {
        let diagnostic = "error: import of /private-location/private@missing.ncl failed: could not find import\n\
            api_key = \"credential-value-must-not-appear\"\n\
            https://login:password-must-not-appear@example.invalid/module";
        for error in [
            contract_violation(diagnostic),
            seaglass_nickel_eval::NickelError::Evaluation {
                message: diagnostic.to_string(),
                location: None,
                diagnostic_context: None,
            },
        ] {
            let once = redact_sensitive_authored_error(error, "contract");
            let once_message = message_of(&once).to_string();
            assert!(once_message.contains("could not find import"));
            for sensitive in [
                "private-location",
                "private@missing.ncl",
                "api_key",
                "credential-value-must-not-appear",
                "password-must-not-appear",
                "example.invalid",
            ] {
                assert!(
                    !once_message.contains(sensitive),
                    "leaked {sensitive}: {once_message}"
                );
            }
            let twice = redact_sensitive_authored_error(once, "pipeline");
            assert_eq!(message_of(&twice), once_message);
        }
    }

    #[test]
    fn quoted_import_words_do_not_turn_other_redacted_errors_into_import_failures() {
        let redacted = redact_sensitive_authored_error(
            contract_violation(
                "error: extra field `api_key`\n 9 │ api_key = \"could not find import\"",
            ),
            "contract",
        );
        let message = message_of(&redacted);
        assert!(!message.contains("could not find import"));
        assert!(!message.contains("api_key"));
    }

    #[test]
    fn a_single_quoted_expression_is_named_without_echoing_it() {
        // `expression = 'x > 1'` is the common mistake: Nickel reads `'` as an enum tag.
        let redacted = redact_sensitive_authored_error(
            contract_violation(
                "error: unexpected token\n   ┌─ p.ncl:9:5\n   │\n 9 │   api_token = 'x > 1',\n   │                ^",
            ),
            "contract",
        );
        let message = message_of(&redacted);
        assert!(message.contains("single quote"), "{message}");
        assert!(!message.contains("x > 1"), "{message}");
    }

    #[test]
    fn a_quote_inside_a_nickel_string_is_not_the_single_quote_mistake() {
        // A regex may hold `'` inside a double-quoted Nickel string; an unrelated syntax
        // error on that line must not claim the string was single-quoted.
        let redacted = redact_sensitive_authored_error(
            contract_violation("error: unexpected token\n 9 │   expression = \"[^']+\" | ,\n"),
            "contract",
        );
        let message = message_of(&redacted);
        assert!(!message.contains("single quote"), "{message}");
    }

    #[test]
    fn parse_errors_are_kept_unless_the_quoted_source_names_a_credential() {
        let plain = "error: unexpected token\n   ┌─ p.ncl:1:13\n   │\n 1 │ not nickel {{\n   │             ^";
        let kept = redact_sensitive_authored_error(contract_violation(plain), "contract");
        assert_eq!(message_of(&kept), plain);
        // A kept diagnostic still names the single-quote mistake.
        let quoted = "error: unexpected token\n 9 │   expression = 'x > 1',\n";
        let hinted = redact_sensitive_authored_error(contract_violation(quoted), "contract");
        assert!(
            message_of(&hinted).contains("expression = 'x > 1'"),
            "{}",
            message_of(&hinted)
        );
        assert!(
            message_of(&hinted).contains("single quote"),
            "{}",
            message_of(&hinted)
        );
        // Source quoting a credential field is still withheld.
        let secret = "error: unexpected token\n 3 │   token = \"abc\" }}\n";
        let withheld = redact_sensitive_authored_error(contract_violation(secret), "contract");
        assert!(
            !message_of(&withheld).contains("abc"),
            "{}",
            message_of(&withheld)
        );
    }

    #[test]
    fn an_ordinary_message_is_kept() {
        let error = contract_violation("error: missing definition for `name`");
        let kept = redact_sensitive_authored_error(error, "pipeline");
        assert_eq!(message_of(&kept), "error: missing definition for `name`");
    }
}
