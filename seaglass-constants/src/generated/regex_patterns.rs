//! @generated from configs/regex_patterns.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

//! Regex pattern constants for the transformation builder

#[derive(Debug, Clone, PartialEq)]
pub struct RegexPattern {
    pub name: &'static str,
    pub pattern: &'static str,
    pub description: &'static str,
    pub category: &'static str,
}

#[derive(Debug, Clone)]
pub struct RegexBlock {
    pub name: &'static str,
    pub pattern: &'static str,
    pub description: &'static str,
}

pub const COMMON_PATTERNS: &[RegexPattern] = &[
    RegexPattern {
        name: "Date (MM/DD/YYYY)",
        pattern: r"\d{1,2}/\d{1,2}/\d{4}",
        description: "Matches dates in MM/DD/YYYY format",
        category: "DateTime",
    },
    RegexPattern {
        name: "Date (YYYY-MM-DD)",
        pattern: r"\d{4}-\d{2}-\d{2}",
        description: "Matches dates in ISO format",
        category: "DateTime",
    },
    RegexPattern {
        name: "Time (HH:MM)",
        pattern: r"\d{1,2}:\d{2}",
        description: "Matches time in HH:MM format",
        category: "DateTime",
    },
    RegexPattern {
        name: "Hex Color",
        pattern: r"#[0-9a-fA-F]{6}",
        description: "Matches hex color codes",
        category: "Identifiers",
    },
    RegexPattern {
        name: "IPv4 Address",
        pattern: r"\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}",
        description: "Matches IPv4 addresses",
        category: "Identifiers",
    },
    RegexPattern {
        name: "UUID",
        pattern: r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
        description: "Matches UUID format",
        category: "Identifiers",
    },
    RegexPattern {
        name: "Currency",
        pattern: r"\$?\d{1,3}(,\d{3})*(\.\d{2})?",
        description: "Matches currency values",
        category: "Numbers",
    },
    RegexPattern {
        name: "Decimal",
        pattern: r"-?\d+\.?\d*",
        description: "Matches decimal numbers",
        category: "Numbers",
    },
    RegexPattern {
        name: "Integer",
        pattern: r"-?\d+",
        description: "Matches whole numbers",
        category: "Numbers",
    },
    RegexPattern {
        name: "Email",
        pattern: r"[\w\.-]+@[\w\.-]+\.\w+",
        description: "Matches email addresses",
        category: "Text",
    },
    RegexPattern {
        name: "Phone (US)",
        pattern: r"\(?\d{3}\)?[\s.-]?\d{3}[\s.-]?\d{4}",
        description: "Matches US phone numbers",
        category: "Text",
    },
    RegexPattern {
        name: "URL",
        pattern: r"https?://[\w\.-]+\.[\w\.-]+[/\w\.-]*",
        description: "Matches HTTP/HTTPS URLs",
        category: "Text",
    },
];

pub const BUILDING_BLOCKS: &[RegexBlock] = &[
    RegexBlock {
        name: "Any Character",
        pattern: r".",
        description: "Matches any single character",
    },
    RegexBlock {
        name: "Digit",
        pattern: r"\d",
        description: "Matches any digit (0-9)",
    },
    RegexBlock {
        name: "End of Line",
        pattern: r"$",
        description: "Matches end of line",
    },
    RegexBlock {
        name: "Non-Digit",
        pattern: r"\D",
        description: "Matches any non-digit",
    },
    RegexBlock {
        name: "Non-Whitespace",
        pattern: r"\S",
        description: "Matches non-whitespace",
    },
    RegexBlock {
        name: "Non-Word",
        pattern: r"\W",
        description: "Matches non-word characters",
    },
    RegexBlock {
        name: "Start of Line",
        pattern: r"^",
        description: "Matches start of line",
    },
    RegexBlock {
        name: "Whitespace",
        pattern: r"\s",
        description: "Matches any whitespace",
    },
    RegexBlock {
        name: "Word Boundary",
        pattern: r"\b",
        description: "Matches word boundary",
    },
    RegexBlock {
        name: "Word Character",
        pattern: r"\w",
        description: "Matches letters, digits, underscore",
    },
];
