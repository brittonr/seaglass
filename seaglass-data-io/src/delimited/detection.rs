//! Functional core: CSV format auto-detection
mod characteristics;

const DEFAULT_SEPARATOR_BYTE: u8 = b',';
const DEFAULT_QUOTE_BYTE: u8 = b'"';
const EMPTY_CONFIDENCE: f32 = 0.0;
const LOW_HEADER_CONFIDENCE: f32 = 0.3;
const INSUFFICIENT_HEADER_CONFIDENCE: f32 = 0.5;
const MAX_CONFIDENCE: f32 = 1.0;
const HEADER_CONFIDENCE_THRESHOLD: f32 = 0.6;
const OVERALL_CONFIDENCE_COMPONENTS: f32 = 4.0;
const SAMPLE_ROW_LIMIT: usize = 5;
const MAX_SEPARATOR_ANALYSIS_LINES: usize = 100;
const MAX_QUOTE_ANALYSIS_LINES: usize = 50;
const MIN_HEADER_ROWS: usize = 2;
const MIN_REASONABLE_COLUMN_COUNT: usize = 2;
const MAX_REASONABLE_COLUMN_COUNT: usize = 50;
const MIN_AVERAGE_COLUMNS: f32 = 2.0;
const MAX_AVERAGE_COLUMNS: f32 = 20.0;
const COLUMN_CONSISTENCY_WEIGHT: f32 = 10.0;
const AVERAGE_COLUMN_BONUS: f32 = 2.0;
const REASONABLE_COLUMN_BONUS: f32 = 1.0;
const QUOTED_FIELD_BONUS: f32 = 0.5;
const QUOTE_BOUNDARY_BONUS: f32 = 0.5;
const NO_QUOTE_SCORE: f32 = 0.1;
const HEADER_ALPHA_BONUS: f32 = 1.0;
const HEADER_NON_NUMERIC_BONUS: f32 = 0.5;
const HEADER_NUMERIC_DATA_BONUS: f32 = 0.3;
const HEADER_SEPARATOR_BONUS: f32 = 0.2;
const HEADER_UNQUOTED_BONUS: f32 = 0.1;
const HEADER_CONFIDENCE_BONUS_TOTAL: f32 = 2.1;
const SEPARATOR_CONFIDENCE_NORMALIZER: f32 = 20.0;
const CANDIDATE_SEPARATOR_BYTES: [u8; 6] = [b',', b';', b'\t', b'|', b':', b' '];
const CANDIDATE_QUOTE_BYTES: [u8; 2] = [b'"', b'\''];

pub fn detect_csv_format(csv_data: &str) -> crate::csv::config::CsvDetectionResult {
    if csv_data.is_empty() {
        return crate::csv::config::CsvDetectionResult::default();
    }

    let lines: Vec<&str> = csv_data
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();

    if lines.is_empty() {
        return crate::csv::config::CsvDetectionResult::default();
    }

    debug_assert!(!lines.is_empty(), "non-empty CSV input should yield lines");
    debug_assert!(
        lines.iter().all(|line| !line.trim().is_empty()),
        "empty lines should be filtered before detection"
    );

    let (separator_byte, separator_confidence) = detect_delimiter_advanced(&lines);
    let (quote_char, quote_confidence) = detect_quote_character(&lines);
    let (has_header, header_confidence) = detect_headers(&lines, separator_byte);
    let (column_types, type_confidence) =
        crate::delimited::inference::detect_column_types(&lines, separator_byte, has_header);

    let overall_confidence =
        (separator_confidence + quote_confidence + header_confidence + type_confidence)
            / OVERALL_CONFIDENCE_COMPONENTS;
    let characteristics = characteristics::summarize(&lines, separator_byte);
    let sample_rows = lines
        .iter()
        .take(SAMPLE_ROW_LIMIT)
        .map(|line| line.to_string())
        .collect();

    debug_assert!(overall_confidence.is_finite(), "confidence must be finite");
    debug_assert!(
        (EMPTY_CONFIDENCE..=MAX_CONFIDENCE).contains(&overall_confidence),
        "confidence must remain normalized"
    );

    crate::csv::config::CsvDetectionResult {
        separator_byte,
        quote_char,
        has_header,
        columns_detected: column_types.len(),
        column_types,
        confidence: overall_confidence,
        rows_analyzed: lines.len(),
        encoding_issues: false, // Encoding detection not implemented — assumes UTF-8
        sample_rows,
        characteristics,
    }
}
fn detect_delimiter_advanced(lines: &[&str]) -> (u8, f32) {
    if lines.is_empty() {
        return (DEFAULT_SEPARATOR_BYTE, EMPTY_CONFIDENCE);
    }

    debug_assert!(!lines.is_empty(), "separator detection needs sample lines");
    debug_assert!(
        CANDIDATE_SEPARATOR_BYTES.contains(&DEFAULT_SEPARATOR_BYTE),
        "default separator must be a candidate"
    );

    let mut scores = std::collections::HashMap::with_capacity(CANDIDATE_SEPARATOR_BYTES.len());

    for &separator_byte in &CANDIDATE_SEPARATOR_BYTES {
        let separator_char = separator_byte as char;
        let mut column_counts = Vec::with_capacity(lines.len().min(MAX_SEPARATOR_ANALYSIS_LINES));
        let mut total_score = EMPTY_CONFIDENCE;

        for line in lines.iter().take(MAX_SEPARATOR_ANALYSIS_LINES) {
            let parts: Vec<&str> = line.split(separator_char).collect();
            let count = parts.len();
            column_counts.push(count);

            if (MIN_REASONABLE_COLUMN_COUNT..=MAX_REASONABLE_COLUMN_COUNT).contains(&count) {
                total_score += REASONABLE_COLUMN_BONUS;
            }

            let quoted_fields = parts
                .iter()
                .filter(|field| field.starts_with('"') && field.ends_with('"'))
                .count();

            if quoted_fields > 0 {
                total_score += QUOTED_FIELD_BONUS;
            }
        }

        if !column_counts.is_empty() {
            let first_count = column_counts[0];
            let consistency = column_counts
                .iter()
                .map(|&count| {
                    if count == first_count {
                        MAX_CONFIDENCE
                    } else {
                        EMPTY_CONFIDENCE
                    }
                })
                .sum::<f32>()
                / column_counts.len() as f32;

            total_score += consistency * COLUMN_CONSISTENCY_WEIGHT;

            let avg_columns =
                column_counts.iter().sum::<usize>() as f32 / column_counts.len() as f32;
            if (MIN_AVERAGE_COLUMNS..=MAX_AVERAGE_COLUMNS).contains(&avg_columns) {
                total_score += AVERAGE_COLUMN_BONUS;
            }

            scores.insert(separator_byte, total_score);
        }
    }

    debug_assert!(
        !scores.is_empty(),
        "candidate separators should produce scores"
    );

    let (best_separator_byte, best_score) = scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(&separator_byte, &score)| (separator_byte, score))
        .unwrap_or((DEFAULT_SEPARATOR_BYTE, EMPTY_CONFIDENCE));

    let confidence = (best_score / SEPARATOR_CONFIDENCE_NORMALIZER).min(MAX_CONFIDENCE);

    debug_assert!(
        confidence.is_finite(),
        "separator confidence must be finite"
    );
    (best_separator_byte, confidence)
}

fn detect_quote_character(lines: &[&str]) -> (Option<u8>, f32) {
    if lines.is_empty() {
        return (Some(DEFAULT_QUOTE_BYTE), EMPTY_CONFIDENCE);
    }

    debug_assert!(!lines.is_empty(), "quote detection needs sample lines");
    debug_assert!(
        CANDIDATE_QUOTE_BYTES.contains(&DEFAULT_QUOTE_BYTE),
        "default quote must be a candidate"
    );

    let mut scores =
        std::collections::HashMap::with_capacity(CANDIDATE_QUOTE_BYTES.len().saturating_add(1));

    for &quote_char_byte in &CANDIDATE_QUOTE_BYTES {
        let quote_char = quote_char_byte as char;
        let mut score = EMPTY_CONFIDENCE;
        let mut field_count = 0usize;

        for line in lines.iter().take(MAX_QUOTE_ANALYSIS_LINES) {
            let quote_count = line
                .chars()
                .filter(|&candidate| candidate == quote_char)
                .count();
            field_count = field_count.saturating_add(1);

            if quote_count > 0 && quote_count % MIN_HEADER_ROWS == 0 {
                score += REASONABLE_COLUMN_BONUS;
            }

            if line.contains(&format!("{quote_char},")) || line.contains(&format!(",{quote_char}"))
            {
                score += QUOTE_BOUNDARY_BONUS;
            }
        }

        if field_count > 0 {
            scores.insert(Some(quote_char_byte), score / field_count as f32);
        }
    }

    scores.insert(None, NO_QUOTE_SCORE);

    let (best_quote, best_score) = scores
        .iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(&quote, &score)| (quote, score))
        .unwrap_or((Some(DEFAULT_QUOTE_BYTE), EMPTY_CONFIDENCE));

    let confidence = best_score.min(MAX_CONFIDENCE);
    debug_assert!(!scores.is_empty(), "quote candidates should produce scores");
    debug_assert!(confidence.is_finite(), "quote confidence must be finite");

    (best_quote, confidence)
}

/// Detect if the first row contains headers
fn detect_headers(lines: &[&str], separator_byte: u8) -> (bool, f32) {
    if lines.len() < MIN_HEADER_ROWS {
        return (false, INSUFFICIENT_HEADER_CONFIDENCE);
    }

    debug_assert!(
        lines.len() >= MIN_HEADER_ROWS,
        "header detection needs at least two rows"
    );
    debug_assert!(separator_byte.is_ascii(), "CSV delimiter should be ASCII");

    let separator_char = separator_byte as char;
    let first_row: Vec<&str> = lines[0].split(separator_char).collect();
    let second_row: Vec<&str> = lines[1].split(separator_char).collect();

    if first_row.len() != second_row.len() {
        return (false, LOW_HEADER_CONFIDENCE);
    }

    debug_assert_eq!(
        first_row.len(),
        second_row.len(),
        "header candidate rows should have matching width"
    );

    let mut header_score = EMPTY_CONFIDENCE;
    let mut total_columns = 0usize;

    for (first_val, second_val) in first_row.iter().zip(second_row.iter()) {
        total_columns = total_columns.saturating_add(1);

        let first_trimmed = first_val.trim();
        let second_trimmed = second_val.trim();

        if first_trimmed.is_empty() {
            continue;
        }

        if first_trimmed.chars().any(char::is_alphabetic) {
            header_score += HEADER_ALPHA_BONUS;
        }

        if first_trimmed.parse::<f64>().is_err() {
            header_score += HEADER_NON_NUMERIC_BONUS;
        }

        if second_trimmed.parse::<f64>().is_ok() {
            header_score += HEADER_NUMERIC_DATA_BONUS;
        }

        if first_trimmed.contains('_') || first_trimmed.contains(' ') {
            header_score += HEADER_SEPARATOR_BONUS;
        }

        if !first_trimmed.contains('"') && !first_trimmed.contains('\'') {
            header_score += HEADER_UNQUOTED_BONUS;
        }
    }

    if total_columns == 0 {
        return (false, EMPTY_CONFIDENCE);
    }

    let confidence =
        (header_score / (total_columns as f32 * HEADER_CONFIDENCE_BONUS_TOTAL)).min(MAX_CONFIDENCE);
    let has_header = confidence > HEADER_CONFIDENCE_THRESHOLD;

    debug_assert!(confidence.is_finite(), "header confidence must be finite");
    (has_header, confidence)
}
