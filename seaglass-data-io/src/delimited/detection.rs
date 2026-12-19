//! Functional core: CSV format auto-detection
//!
//! The dialect (separator, quote, escape) is chosen jointly, CleverCSV-style:
//! each candidate parses a bounded sample with a quote-aware parser and is
//! scored by row-length pattern consistency times a cell type score (see
//! [`dialect`]). Header detection, column type inference, and the reported
//! characteristics all read the chosen dialect's parsed records.
mod characteristics;
mod dialect;

const EMPTY_CONFIDENCE: f32 = 0.0;
const INSUFFICIENT_HEADER_CONFIDENCE: f32 = 0.5;
const MAX_CONFIDENCE: f32 = 1.0;
const HEADER_CONFIDENCE_THRESHOLD: f32 = 0.6;
const OVERALL_CONFIDENCE_COMPONENTS: f32 = 4.0;
const SAMPLE_ROW_LIMIT: usize = 5;
/// Nonblank logical records each dialect candidate parses and scores.
const MAX_DIALECT_ANALYSIS_RECORDS: usize = 100;
/// Bytes of input the dialect candidates may read, so a quote that never
/// closes cannot make every candidate scan a large input.
const MAX_DIALECT_SAMPLE_BYTES: usize = 1_048_576;
const MIN_HEADER_ROWS: usize = 2;
const HEADER_ALPHA_BONUS: f32 = 1.0;
const HEADER_NON_NUMERIC_BONUS: f32 = 0.5;
const HEADER_NUMERIC_DATA_BONUS: f32 = 0.3;
const HEADER_SEPARATOR_BONUS: f32 = 0.2;
const HEADER_UNQUOTED_BONUS: f32 = 0.1;
const HEADER_CONFIDENCE_BONUS_TOTAL: f32 = 2.1;

/// Detect a CSV dialect and metadata using logical quoted records.
///
/// Embedded separators and newlines belong to their quoted fields, not extra
/// columns or rows. The separator and quote confidences are the chosen
/// dialect's margin over the best candidate that reports a different separator
/// or quote and parses the sample differently, so an ambiguous sample reports
/// low confidence; the separator confidence is zero when no record has two
/// cells. A quote that never opens a field in the sample is reported as `None`.
pub fn detect_csv_format(csv_data: &str) -> crate::csv::config::CsvDetectionResult {
    let csv_data = csv_data.strip_prefix('\u{feff}').unwrap_or(csv_data);
    if csv_data.is_empty() {
        return crate::csv::config::CsvDetectionResult::default();
    }

    let choice = dialect::choose_dialect(
        dialect_sample(csv_data),
        MAX_DIALECT_ANALYSIS_RECORDS,
    );
    let parsed = parse_with(csv_data, choice.dialect);
    if parsed.rows.is_empty() {
        return crate::csv::config::CsvDetectionResult {
            characteristics: crate::csv::config::CsvCharacteristics {
                has_empty_lines: parsed.has_empty_lines,
                ..Default::default()
            },
            ..Default::default()
        };
    }

    debug_assert!(
        parsed.rows.iter().all(|row| !row.is_empty()),
        "every parsed record has at least one cell"
    );

    let (has_header, header_confidence) = detect_headers(&parsed.rows);
    let (column_types, type_confidence) =
        crate::delimited::inference::detect_column_types(&parsed.rows, has_header);

    let separator_confidence = if choice.separator_seen {
        choice.margin
    } else {
        EMPTY_CONFIDENCE
    };
    let quote_confidence = choice.margin;
    let overall_confidence =
        (separator_confidence + quote_confidence + header_confidence + type_confidence)
            / OVERALL_CONFIDENCE_COMPONENTS;

    debug_assert!(overall_confidence.is_finite(), "confidence must be finite");
    debug_assert!(
        (EMPTY_CONFIDENCE..=MAX_CONFIDENCE).contains(&overall_confidence),
        "confidence must remain normalized"
    );

    crate::csv::config::CsvDetectionResult {
        separator_byte: choice.dialect.separator,
        quote_char: choice.dialect.quote,
        has_header,
        columns_detected: column_types.len(),
        column_types,
        confidence: overall_confidence,
        rows_analyzed: parsed.record_count,
        encoding_issues: false, // Encoding detection not implemented — assumes UTF-8
        sample_rows: parsed.sample_rows,
        characteristics: parsed.characteristics,
    }
}

/// The input prefix dialect candidates read, cut at a character boundary.
fn dialect_sample(csv_data: &str) -> &str {
    let mut end = csv_data.len().min(MAX_DIALECT_SAMPLE_BYTES);
    while !csv_data.is_char_boundary(end) {
        end -= 1;
    }
    &csv_data[..end]
}

/// Records of the whole input under the chosen dialect.
struct ParsedInput {
    /// Decoded cells of the first nonblank records: a header plus the rows
    /// column type inference scans.
    rows: Vec<Vec<String>>,
    /// Every nonblank logical record.
    record_count: usize,
    has_empty_lines: bool,
    sample_rows: Vec<String>,
    characteristics: crate::csv::config::CsvCharacteristics,
}

fn parse_with(csv_data: &str, dialect: dialect::Dialect) -> ParsedInput {
    let max_parsed_rows = crate::delimited::inference::MAX_COLUMN_TYPE_SCAN_ROWS + 1;
    let mut parser = dialect::Parser::new(csv_data, dialect);
    let mut tally = characteristics::Tally::default();
    let mut rows = Vec::new();
    let mut sample_rows = Vec::with_capacity(SAMPLE_ROW_LIMIT);
    let mut has_empty_lines = false;
    let mut cells = Vec::new();
    loop {
        cells.clear();
        let collect = rows.len() < max_parsed_rows;
        let target = if collect { Some(&mut cells) } else { None };
        let Some(record) = parser.next_record(target) else {
            break;
        };
        if record.is_blank() {
            has_empty_lines = true;
            continue;
        }
        tally.observe(record);
        if sample_rows.len() < SAMPLE_ROW_LIMIT {
            sample_rows.push(record.raw.to_string());
        }
        if collect {
            rows.push(cells.drain(..).map(|cell| cell.value).collect());
        }
    }
    ParsedInput {
        rows,
        record_count: tally.records(),
        has_empty_lines,
        sample_rows,
        characteristics: tally.finish(has_empty_lines),
    }
}

/// Detect if the first row contains headers, from the first two parsed records.
fn detect_headers(rows: &[Vec<String>]) -> (bool, f32) {
    if rows.len() < MIN_HEADER_ROWS {
        return (false, INSUFFICIENT_HEADER_CONFIDENCE);
    }

    debug_assert!(
        rows.len() >= MIN_HEADER_ROWS,
        "header detection needs at least two rows"
    );

    let first_row = &rows[0];
    let second_row = &rows[1];

    // Ragged rows are common and must not veto a textual header: score the
    // overlapping prefix instead of requiring matching widths.
    debug_assert!(
        !first_row.is_empty(),
        "header candidates need at least one field"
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
