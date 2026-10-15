//! YAML format converter compatibility shim.

/// YAML format converter.
pub struct YamlConverter {
    inner: seaglass_validation_io::rule_export::format_converters::yaml_converter::YamlConverter,
}

impl YamlConverter {
    pub fn new() -> Self {
        Self {
            inner: seaglass_validation_io::rule_export::format_converters::yaml_converter::YamlConverter::new(),
        }
    }
}

impl super::FormatConverter for YamlConverter {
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
        crate::rule_export::ExportFormat::Yaml
    }

    fn validate(
        &self,
        data: &crate::rule_export::ValidationRuleExport,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        super::validate_with_canonical(&self.inner, data)
    }
}

impl Default for YamlConverter {
    fn default() -> Self {
        Self::new()
    }
}
