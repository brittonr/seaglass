//! Pure display types for validation import/export functionality.
//!
//! These enums contain no external dependencies and can be used across
//! different UI frameworks and contexts.

use super::validation_service_types::RuleExportFormat;

/// Tab selection for the import/export panel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportExportTab {
    Export,
    Import,
    Bulk,
    History,
}

impl ImportExportTab {
    /// Get all available tabs
    pub fn all() -> Vec<Self> {
        vec![
            ImportExportTab::Export,
            ImportExportTab::Import,
            ImportExportTab::Bulk,
            ImportExportTab::History,
        ]
    }

    /// Get icon for the tab
    pub const fn icon(&self) -> &'static str {
        match self {
            ImportExportTab::Export => "📤",
            ImportExportTab::Import => "📥",
            ImportExportTab::Bulk => "📦",
            ImportExportTab::History => "📋",
        }
    }

    /// Get label for the tab
    pub const fn label(&self) -> &'static str {
        match self {
            ImportExportTab::Export => "Export",
            ImportExportTab::Import => "Import",
            ImportExportTab::Bulk => "Bulk Operations",
            ImportExportTab::History => "History",
        }
    }
}

/// Method for importing validation rules
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMethod {
    Paste,
    Url,
    File,
}

impl ImportMethod {
    /// Get all available import methods
    pub fn all() -> Vec<Self> {
        vec![ImportMethod::Paste, ImportMethod::Url, ImportMethod::File]
    }

    /// Get label for the import method
    pub const fn label(&self) -> &'static str {
        match self {
            ImportMethod::Paste => "Paste Content",
            ImportMethod::Url => "From URL",
            ImportMethod::File => "Upload File",
        }
    }
}

/// Status of an operation in the panel
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationStatus {
    None,
    InProgress(String),
    Success(String),
    Error(String),
}

impl OperationStatus {
    /// Check if operation is in progress
    pub const fn is_in_progress(&self) -> bool {
        matches!(self, OperationStatus::InProgress(_))
    }

    /// Check if operation succeeded
    pub const fn is_success(&self) -> bool {
        matches!(self, OperationStatus::Success(_))
    }

    /// Check if operation failed
    pub const fn is_error(&self) -> bool {
        matches!(self, OperationStatus::Error(_))
    }

    /// Get the message associated with the status
    pub fn message(&self) -> Option<&str> {
        match self {
            OperationStatus::None => None,
            OperationStatus::InProgress(msg) => Some(msg),
            OperationStatus::Success(msg) => Some(msg),
            OperationStatus::Error(msg) => Some(msg),
        }
    }
}

/// Detected import format based on content sniffing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedFormat {
    Json,
    Toml,
    Yaml,
    Unknown,
}

/// Detect the import format from content by inspecting leading characters.
/// Pure function: no I/O, no side effects.
pub fn detect_import_format(content: &str) -> DetectedFormat {
    let trimmed = content.trim();
    debug_assert!(
        trimmed.chars().next().is_none_or(|ch| !ch.is_whitespace()),
        "trimmed content cannot start with whitespace"
    );
    debug_assert!(
        trimmed.chars().last().is_none_or(|ch| !ch.is_whitespace()),
        "trimmed content cannot end with whitespace"
    );

    if trimmed.is_empty() {
        return DetectedFormat::Unknown;
    }

    // JSON: starts with { or [ followed by valid JSON content
    if trimmed.starts_with('{') {
        return DetectedFormat::Json;
    }
    if trimmed.starts_with('[') {
        // Distinguish JSON arrays from TOML section headers:
        // TOML sections look like [word] on a single line, JSON arrays have commas/values
        let first_line = trimmed.lines().next().unwrap_or("");
        let inner = first_line
            .trim_start_matches('[')
            .trim_end_matches(']')
            .trim();
        let has_comma = inner.contains(',');
        let has_quotes = inner.contains('"');
        let is_numeric = inner.parse::<f64>().is_ok();
        if has_comma || has_quotes || is_numeric {
            return DetectedFormat::Json;
        }
        // Likely a TOML section header like [section_name]
        return DetectedFormat::Toml;
    }

    // YAML: starts with --- or has key: value on first line
    if trimmed.starts_with("---") {
        return DetectedFormat::Yaml;
    }

    // TOML: key = value patterns
    let first_line = trimmed.lines().next().unwrap_or("");
    if first_line.contains(" = ") {
        return DetectedFormat::Toml;
    }

    // YAML fallback: key: value pattern (no =)
    if first_line.contains(": ") && !first_line.contains(" = ") {
        return DetectedFormat::Yaml;
    }

    DetectedFormat::Unknown
}

/// Detect export format from filename extension.
/// Pure function: no I/O, no side effects.
pub fn detect_format_from_filename(filename: &str) -> Option<RuleExportFormat> {
    let lower = filename.to_lowercase();
    if lower.ends_with(".ncl") {
        return Some(RuleExportFormat::Nickel);
    }
    if lower.ends_with(".json") {
        return Some(RuleExportFormat::Json);
    }
    if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        return Some(RuleExportFormat::Yaml);
    }
    if lower.ends_with(".md") || lower.ends_with(".markdown") {
        return Some(RuleExportFormat::Markdown);
    }
    None
}

fn contains_nickel_keywords(content: &str) -> bool {
    content.contains("rules =")
        || content.contains("metadata =")
        || content.contains("let ")
        || content.contains("fun ")
}

fn looks_like_nickel(content: &str) -> bool {
    if content.starts_with('{') && contains_nickel_keywords(content) {
        return true;
    }

    content.contains(" = ") && !content.contains(": ") && !content.starts_with('[')
}

fn looks_like_json(content: &str) -> bool {
    if content.starts_with('{') {
        return content.contains(": ") && !content.contains(" = ");
    }

    content.starts_with('[') && !content.contains(" = ")
}

fn looks_like_markdown(content: &str) -> bool {
    content.starts_with('#') || content.contains("\n# ")
}

fn looks_like_yaml(content: &str) -> bool {
    content.starts_with("---") || (content.contains(": ") && !content.contains(" = "))
}

/// Detect export format from content by examining the structure.
/// Pure function: no I/O, no side effects.
pub fn detect_format_from_content(content: &str) -> Option<RuleExportFormat> {
    let trimmed = content.trim();

    if looks_like_nickel(trimmed) {
        return Some(RuleExportFormat::Nickel);
    }
    if looks_like_json(trimmed) {
        return Some(RuleExportFormat::Json);
    }
    if looks_like_markdown(trimmed) {
        return Some(RuleExportFormat::Markdown);
    }
    if looks_like_yaml(trimmed) {
        return Some(RuleExportFormat::Yaml);
    }

    None
}
