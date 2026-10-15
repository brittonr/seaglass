//! Nickel format converter compatibility shim.

pub use seaglass_validation_io::rule_export::format_converters::nickel_converter::validate_nickel_rule_import_source;

/// Nickel format converter.
pub struct NickelConverter {
    inner:
        seaglass_validation_io::rule_export::format_converters::nickel_converter::NickelConverter,
}

impl NickelConverter {
    pub fn new() -> Self {
        Self {
            inner: seaglass_validation_io::rule_export::format_converters::nickel_converter::NickelConverter::new(),
        }
    }
}

impl super::FormatConverter for NickelConverter {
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
        crate::rule_export::ExportFormat::Nickel
    }

    fn validate(
        &self,
        data: &crate::rule_export::ValidationRuleExport,
    ) -> Result<(), crate::rule_export::ValidationRuleExportError> {
        super::validate_with_canonical(&self.inner, data)
    }
}

impl Default for NickelConverter {
    fn default() -> Self {
        Self::new()
    }
}
