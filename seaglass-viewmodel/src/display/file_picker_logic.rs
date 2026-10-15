//! Pure business logic for file picker components.
//!
//! Functional core: testable logic extracted from file picker UI components.
//! Tiger Style: Keep UI logic separate from rendering.

use seaglass_data_io::services::file_operations::csv_config::DelimiterMode;

/// Parse a comma-separated string of null value patterns into a vector.
///
/// Always includes empty string as the first null value.
pub fn parse_null_values(input: &str) -> Vec<String> {
    let mut null_values: Vec<String> = input
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty()) // Remove empty entries from splitting
        .collect();

    // Always include empty string as a null value at the start
    if !null_values.contains(&"".to_string()) {
        null_values.insert(0, "".to_string());
    }

    null_values
}

/// Convert a delimiter mode string to the enum variant.
pub fn parse_delimiter_mode(mode: &str) -> DelimiterMode {
    match mode {
        "auto" => DelimiterMode::Auto,
        "comma" => DelimiterMode::Comma,
        "tab" => DelimiterMode::Tab,
        "semicolon" => DelimiterMode::Semicolon,
        "pipe" => DelimiterMode::Pipe,
        "custom" => DelimiterMode::Custom,
        _ => DelimiterMode::Auto,
    }
}

/// Get the byte value for a delimiter mode.
pub fn get_delimiter_byte(mode: DelimiterMode, custom: Option<&str>) -> u8 {
    match mode {
        DelimiterMode::Comma => b',',
        DelimiterMode::Tab => b'\t',
        DelimiterMode::Semicolon => b';',
        DelimiterMode::Pipe => b'|',
        DelimiterMode::Custom => custom
            .and_then(|s| s.chars().next())
            .map(|c| c as u8)
            .unwrap_or(b','),
        DelimiterMode::Auto => b',', // Default for auto
    }
}

/// Validate a custom delimiter string.
///
/// Returns Ok(char) if valid, Err with message if invalid.
pub fn validate_custom_delimiter(delimiter: &str) -> Result<char, String> {
    let chars: Vec<char> = delimiter.chars().collect();

    if chars.is_empty() {
        return Err("Please enter a custom delimiter character".to_string());
    }

    if chars.len() > 1 {
        return Err("Custom delimiter must be exactly one character".to_string());
    }

    let c = chars[0];

    // Validate the character is a reasonable delimiter
    if c.is_alphanumeric() {
        return Err("Delimiter should not be alphanumeric (letters or numbers)".to_string());
    }

    Ok(c)
}

/// Get supported file extensions for the file picker.
pub fn get_supported_extensions() -> &'static [&'static str] {
    &["csv", "xlsx", "parquet", "json", "xml"]
}

/// Check if a filename has a supported extension.
pub fn has_supported_extension(filename: &str) -> bool {
    let lower = filename.to_lowercase();
    get_supported_extensions()
        .iter()
        .any(|ext| lower.ends_with(&format!(".{ext}")))
}

/// Extract the file extension from a filename.
pub fn get_file_extension(filename: &str) -> Option<&str> {
    filename.rsplit('.').next().map(|ext| {
        if ext == filename {
            // No dot found
            return "";
        }
        ext
    })
}

/// Get preset null value patterns by name.
pub fn get_null_value_preset(preset_name: &str) -> &'static str {
    match preset_name {
        "standard" => "NULL,null,N/A,n/a,NA,None,#N/A",
        "sql" => "NULL,null",
        "python" | "r" => "NA,NaN,N/A,<NA>",
        "excel" => "#N/A,#NULL!,#NUM!,#DIV/0!,#VALUE!,#REF!,#NAME?",
        "none" | "clear" => "",
        _ => "NULL,null,N/A,n/a,NA,None,#N/A", // Default to standard
    }
}

/// Infer the likely delimiter from a file extension.
pub fn infer_delimiter_from_extension(filename: &str) -> DelimiterMode {
    let ext = get_file_extension(filename).unwrap_or("").to_lowercase();

    match ext.as_str() {
        "csv" => DelimiterMode::Auto, // Could be comma or semicolon
        "tsv" => DelimiterMode::Tab,
        "txt" => DelimiterMode::Auto,
        _ => DelimiterMode::Auto,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_null_values_basic() {
        let result = parse_null_values("NULL,NA,N/A");
        assert!(result.contains(&"".to_string()));
        assert!(result.contains(&"NULL".to_string()));
        assert!(result.contains(&"NA".to_string()));
    }

    #[test]
    fn parse_null_values_empty() {
        let result = parse_null_values("");
        assert_eq!(result, vec!["".to_string()]);
    }

    #[test]
    fn parse_null_values_trims() {
        let result = parse_null_values(" NULL , NA ");
        assert!(result.contains(&"NULL".to_string()));
        assert!(result.contains(&"NA".to_string()));
    }

    #[test]
    fn parse_delimiter_mode_all() {
        assert!(matches!(parse_delimiter_mode("auto"), DelimiterMode::Auto));
        assert!(matches!(
            parse_delimiter_mode("comma"),
            DelimiterMode::Comma
        ));
        assert!(matches!(parse_delimiter_mode("tab"), DelimiterMode::Tab));
        assert!(matches!(
            parse_delimiter_mode("semicolon"),
            DelimiterMode::Semicolon
        ));
        assert!(matches!(parse_delimiter_mode("pipe"), DelimiterMode::Pipe));
        assert!(matches!(
            parse_delimiter_mode("custom"),
            DelimiterMode::Custom
        ));
        assert!(matches!(
            parse_delimiter_mode("unknown"),
            DelimiterMode::Auto
        ));
    }

    #[test]
    fn get_delimiter_byte_values() {
        assert_eq!(get_delimiter_byte(DelimiterMode::Comma, None), b',');
        assert_eq!(get_delimiter_byte(DelimiterMode::Tab, None), b'\t');
        assert_eq!(get_delimiter_byte(DelimiterMode::Semicolon, None), b';');
        assert_eq!(get_delimiter_byte(DelimiterMode::Pipe, None), b'|');
    }

    #[test]
    fn get_delimiter_byte_custom() {
        assert_eq!(get_delimiter_byte(DelimiterMode::Custom, Some("^")), b'^');
        assert_eq!(get_delimiter_byte(DelimiterMode::Custom, None), b',');
    }

    #[test]
    fn validate_custom_delimiter_valid() {
        assert_eq!(validate_custom_delimiter("|"), Ok('|'));
        assert_eq!(validate_custom_delimiter("^"), Ok('^'));
    }

    #[test]
    fn validate_custom_delimiter_empty() {
        assert!(validate_custom_delimiter("").is_err());
    }

    #[test]
    fn validate_custom_delimiter_too_long() {
        assert!(validate_custom_delimiter("ab").is_err());
    }

    #[test]
    fn validate_custom_delimiter_alphanumeric() {
        assert!(validate_custom_delimiter("a").is_err());
        assert!(validate_custom_delimiter("5").is_err());
    }

    #[test]
    fn has_supported_extension_valid() {
        assert!(has_supported_extension("data.csv"));
        assert!(has_supported_extension("data.xlsx"));
        assert!(has_supported_extension("data.parquet"));
        assert!(has_supported_extension("data.json"));
        assert!(has_supported_extension("data.xml"));
        assert!(has_supported_extension("DATA.CSV")); // case insensitive
    }

    #[test]
    fn has_supported_extension_invalid() {
        assert!(!has_supported_extension("data.txt"));
        assert!(!has_supported_extension("data.pdf"));
        assert!(!has_supported_extension("noext"));
    }

    #[test]
    fn get_file_extension_basic() {
        assert_eq!(get_file_extension("file.csv"), Some("csv"));
        assert_eq!(get_file_extension("archive.tar.gz"), Some("gz"));
    }

    #[test]
    fn get_null_value_presets() {
        assert!(get_null_value_preset("standard").contains("NULL"));
        assert!(get_null_value_preset("sql").contains("null"));
        assert_eq!(get_null_value_preset("none"), "");
    }

    #[test]
    fn infer_delimiter_tsv() {
        assert!(matches!(
            infer_delimiter_from_extension("data.tsv"),
            DelimiterMode::Tab
        ));
    }

    #[test]
    fn infer_delimiter_csv() {
        assert!(matches!(
            infer_delimiter_from_extension("data.csv"),
            DelimiterMode::Auto
        ));
    }
}
