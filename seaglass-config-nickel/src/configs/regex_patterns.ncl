# Source-of-truth regex pattern constants for data extraction and validation
# This file defines common regex patterns organized by category and regex building
# blocks for pattern construction. Generates Rust constants via codegen.

{
  common_patterns = [
    { name = "Email", pattern = "[\\w\\.-]+@[\\w\\.-]+\\.\\w+", description = "Matches email addresses", category = "Text" },
    { name = "URL", pattern = "https?://[\\w\\.-]+\\.[\\w\\.-]+[/\\w\\.-]*", description = "Matches HTTP/HTTPS URLs", category = "Text" },
    { name = "Phone (US)", pattern = "\\(?\\d{3}\\)?[\\s.-]?\\d{3}[\\s.-]?\\d{4}", description = "Matches US phone numbers", category = "Text" },
    { name = "Integer", pattern = "-?\\d+", description = "Matches whole numbers", category = "Numbers" },
    { name = "Decimal", pattern = "-?\\d+\\.?\\d*", description = "Matches decimal numbers", category = "Numbers" },
    { name = "Currency", pattern = "\\$?\\d{1,3}(,\\d{3})*(\\.\\d{2})?", description = "Matches currency values", category = "Numbers" },
    { name = "Date (MM/DD/YYYY)", pattern = "\\d{1,2}/\\d{1,2}/\\d{4}", description = "Matches dates in MM/DD/YYYY format", category = "DateTime" },
    { name = "Date (YYYY-MM-DD)", pattern = "\\d{4}-\\d{2}-\\d{2}", description = "Matches dates in ISO format", category = "DateTime" },
    { name = "Time (HH:MM)", pattern = "\\d{1,2}:\\d{2}", description = "Matches time in HH:MM format", category = "DateTime" },
    { name = "UUID", pattern = "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}", description = "Matches UUID format", category = "Identifiers" },
    { name = "IPv4 Address", pattern = "\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}\\.\\d{1,3}", description = "Matches IPv4 addresses", category = "Identifiers" },
    { name = "Hex Color", pattern = "#[0-9a-fA-F]{6}", description = "Matches hex color codes", category = "Identifiers" },
  ],
  building_blocks = [
    { name = "Any Character", pattern = ".", description = "Matches any single character" },
    { name = "Digit", pattern = "\\d", description = "Matches any digit (0-9)" },
    { name = "Non-Digit", pattern = "\\D", description = "Matches any non-digit" },
    { name = "Word Character", pattern = "\\w", description = "Matches letters, digits, underscore" },
    { name = "Non-Word", pattern = "\\W", description = "Matches non-word characters" },
    { name = "Whitespace", pattern = "\\s", description = "Matches any whitespace" },
    { name = "Non-Whitespace", pattern = "\\S", description = "Matches non-whitespace" },
    { name = "Start of Line", pattern = "^", description = "Matches start of line" },
    { name = "End of Line", pattern = "$", description = "Matches end of line" },
    { name = "Word Boundary", pattern = "\\b", description = "Matches word boundary" },
  ],
}