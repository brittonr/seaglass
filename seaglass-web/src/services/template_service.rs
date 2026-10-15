//! Web shell adapter for Nickel pipeline templates.
//!
//! Components import this service instead of reaching into Nickel owner crates.

pub use seaglass_config_nickel::templates::{TemplateInfo, TemplateKind};

/// List available pipeline templates for UI display.
pub fn list_templates() -> &'static [TemplateInfo] {
    seaglass_config_nickel::templates::list_templates()
}

/// Generate Nickel source for the selected pipeline template.
pub fn generate_template(kind: TemplateKind) -> &'static str {
    seaglass_config_nickel::templates::generate_template(kind)
}

/// Parse a template name into a template kind for tests and adapters.
#[cfg(test)]
pub fn parse_template_name(name: &str) -> Option<TemplateKind> {
    seaglass_config_nickel::templates::parse_template_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASIC_TEMPLATE_NAME: &str = "basic";
    const UNKNOWN_TEMPLATE_NAME: &str = "unknown-template";

    #[test]
    fn lists_available_templates() {
        let templates = list_templates();

        assert!(templates
            .iter()
            .any(|template| { template.kind == TemplateKind::Basic && template.name == "Basic" }));
    }

    #[test]
    fn generates_template_content() {
        let content = generate_template(TemplateKind::Basic);

        assert!(content.contains("pipeline"));
        assert!(content.contains("node_1"));
    }

    #[test]
    fn parses_known_template_name() {
        let kind = parse_template_name(BASIC_TEMPLATE_NAME);

        assert_eq!(kind, Some(TemplateKind::Basic));
    }

    #[test]
    fn rejects_unknown_template_name() {
        let kind = parse_template_name(UNKNOWN_TEMPLATE_NAME);

        assert!(kind.is_none());
    }
}
