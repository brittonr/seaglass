//! Markdown format converter compatibility shim.

/// Markdown format converter.
pub struct MarkdownConverter {
    inner: seaglass_validation_io::rule_export::format_converters::markdown_converter::MarkdownConverter,
}

impl MarkdownConverter {
    pub fn new() -> Self {
        Self {
            inner: seaglass_validation_io::rule_export::format_converters::markdown_converter::MarkdownConverter::new(),
        }
    }

    /// Convert rules to markdown format.
    pub fn rules_to_markdown(&self, rules: &[crate::advanced::AdvancedValidationRule]) -> String {
        let rules_payload = crate::rule_export::ValidationRuleExport {
            metadata: crate::rule_export::ExportMetadata {
                version: String::new(),
                created_at: chrono::DateTime::UNIX_EPOCH,
                seaglass_version: String::new(),
                description: None,
                tags: Vec::new(),
                source: None,
                author: None,
                rule_count: rules.len(),
                rule_types: std::collections::BTreeMap::new(),
                checksum: None,
            },
            rules: rules.to_vec(),
            collections: std::collections::BTreeMap::new(),
            dependencies: std::collections::BTreeMap::new(),
        };
        let canonical_payload_result = super::to_canonical_payload(&rules_payload);
        match canonical_payload_result {
            Ok(rules_payload) => self.inner.rules_to_markdown(&rules_payload.rules),
            Err(_) => String::new(),
        }
    }
}

impl super::FormatConverter for MarkdownConverter {
    fn to_string(
        &self,
        data: &crate::rule_export::ValidationRuleExport,
        pretty_print: bool,
    ) -> Result<String, crate::rule_export::ValidationRuleExportError> {
        super::to_string_with_canonical(&self.inner, data, pretty_print)
    }

    fn parse_string(
        &self,
        data: &str,
    ) -> Result<
        crate::rule_export::ValidationRuleExport,
        crate::rule_export::ValidationRuleExportError,
    > {
        super::parse_with_canonical(&self.inner, data)
    }

    fn format(&self) -> crate::rule_export::ExportFormat {
        crate::rule_export::ExportFormat::Markdown
    }

    fn validate(
        &self,
        data: &crate::rule_export::ValidationRuleExport,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        super::validate_with_canonical(&self.inner, data)
    }
}

impl Default for MarkdownConverter {
    fn default() -> Self {
        Self::new()
    }
}
