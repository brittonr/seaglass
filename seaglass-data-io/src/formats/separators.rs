pub struct CsvDelimiterDetector;

impl CsvDelimiterDetector {
    /// Common delimiter characters in order of preference
    const DELIMITERS: [char; 4] = [',', '\t', ';', '|'];
    const MULTILINE_DETECTION_ROWS: usize = 5;
    const CONSISTENT_SEPARATOR_BONUS_POINTS: usize = 5;

    /// Detect the most likely delimiter used in CSV content
    pub fn detect(content: &str) -> char {
        let first_line = content.lines().next().unwrap_or("");

        if content.is_empty() {
            return ','; // Default to comma
        }

        // Count occurrences of each delimiter
        let mut max_count = 0usize;
        let mut best_separator_char = ',';

        for &separator_char in &Self::DELIMITERS {
            let count = unquoted_separator_count(first_line, separator_char);
            if count > max_count {
                max_count = count;
                best_separator_char = separator_char;
            }
        }

        // If no delimiter found in first line, check multiple lines
        if max_count == 0 {
            Self::detect_from_multiple_lines(content)
        } else {
            best_separator_char
        }
    }

    /// Enhanced detection using multiple lines for better accuracy
    fn detect_from_multiple_lines(content: &str) -> char {
        let lines: Vec<&str> = content
            .lines()
            .take(Self::MULTILINE_DETECTION_ROWS)
            .collect();

        if lines.is_empty() {
            return ',';
        }

        let mut separator_scores: std::collections::HashMap<char, usize> =
            std::collections::HashMap::with_capacity(Self::DELIMITERS.len());

        for &separator_char in &Self::DELIMITERS {
            let mut score = 0usize;
            let mut consistent_count = None;

            for line in &lines {
                let count = unquoted_separator_count(line, separator_char);

                // Award points for having delimiters
                if count > 0 {
                    score = score.saturating_add(count);

                    // Award bonus for consistency across lines
                    if let Some(expected) = consistent_count {
                        if count == expected {
                            score = score.saturating_add(Self::CONSISTENT_SEPARATOR_BONUS_POINTS);
                        }
                    } else {
                        consistent_count = Some(count);
                    }
                }
            }

            separator_scores.insert(separator_char, score);
        }

        // Return delimiter with highest score, defaulting to comma if no delimiters found
        let max_score = separator_scores.values().max().copied().unwrap_or(0);
        if max_score == 0 {
            return ','; // Default when no delimiters found
        }

        separator_scores
            .into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(separator_char, _)| separator_char)
            .unwrap_or(',')
    }

    /// Validate if a delimiter is likely correct for the content
    pub fn validate_delimiter(content: &str, delimiter: char) -> bool {
        let lines: Vec<&str> = content.lines().take(3).filter(|l| !l.is_empty()).collect();

        if lines.len() < 2 {
            return true; // Can't validate with insufficient data
        }

        // Check if delimiter usage is consistent across lines
        let first_count = unquoted_separator_count(lines[0], delimiter);

        if first_count == 0 {
            return false; // Delimiter not found
        }

        lines.iter().skip(1).all(|line| {
            let count = unquoted_separator_count(line, delimiter);
            count == first_count || count == 0 // Allow empty lines
        })
    }
}

/// Count separators that fall outside double-quoted fields.
///
/// Quoted fields legitimately contain other delimiter candidates, so counting
/// raw characters ranks those candidates above the real separator. Field
/// boundaries come from the shared CSV record helper so detection and reading
/// agree on quoting. Non-ASCII separators keep the plain character scan because
/// that helper is byte-oriented.
fn unquoted_separator_count(line: &str, separator: char) -> usize {
    match u8::try_from(separator) {
        Ok(separator_byte) if separator_byte.is_ascii() => {
            crate::delimited::records::fields(line, separator_byte, Some(b'"'))
                .count()
                .saturating_sub(1)
        }
        _ => line.chars().filter(|&c| c == separator).count(),
    }
}
