pub fn detect_format_from_path(path: &std::path::Path) -> Option<MappingFormat> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("ncl") => Some(MappingFormat::Nickel),
        Some("json") => Some(MappingFormat::Json),
        Some("yaml") | Some("yml") => Some(MappingFormat::Yaml),
        Some(_) | None => None,
    }
}

/// Functional core: detect format from file content heuristics.
pub fn detect_format_from_content(content: &str) -> MappingFormat {
    if content.trim().starts_with('{') {
        if content.contains('=') {
            MappingFormat::Nickel
        } else {
            MappingFormat::Json
        }
    } else {
        MappingFormat::Yaml
    }
}

pub const DEFAULT_MAPPING_TIMESTAMP: &str = "1970-01-01T00:00:00Z";

fn default_string_list() -> Vec<String> {
    Vec::new()
}

fn default_mapping_examples() -> Vec<MappingExample> {
    Vec::new()
}

// Functional core: create a mapping collection with an explicit timestamp.
