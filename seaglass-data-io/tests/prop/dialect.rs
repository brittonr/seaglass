//! Property tests for joint CSV dialect detection.
//!
//! Random tables are serialized at test time under a random dialect, then the
//! detector must either report a dialect under which an independent CSV reader
//! (the `csv` crate) reads the same table back, or report low confidence.
//! No sample files are involved.

use hegel::generators::*;

/// Every separator the detector considers.
const SEPARATORS: [u8; 6] = [b',', b';', b'\t', b'|', b':', b' '];
const QUOTES: [u8; 2] = [b'"', b'\''];
/// The overall confidence of a detection whose dialect is no better than a
/// differently parsing alternative: separator and quote confidence are zero,
/// so header and type confidence contribute at most half.
const LOW_CONFIDENCE: f32 = 0.5;

/// Values without separator candidates, quotes, or line breaks.
const WORDS: [&str; 14] = [
    "alpha", "Beta", "gamma42", "x", "Zoë", "李", "delta_7", "N/A", "true", "false",
    "2024-01-05", "01/05/2024", "3.25", "-17",
];

/// One table cell; special cells need quoting under the dialect that writes them.
fn draw_cell(tc: &hegel::TestCase, separator: u8, quote: u8, first_column: bool) -> String {
    let word = || tc.draw(sampled_from(WORDS.to_vec())).to_string();
    let kind = tc.draw(integers::<u8>().min_value(0).max_value(9));
    match kind {
        0 if !first_column => String::new(),
        1 => tc.draw(integers::<i32>()).to_string(),
        // Holds the dialect's own separator.
        2 => format!("{}{}{}", word(), char::from(separator), word()),
        // Holds a line break.
        3 => format!("{}{}{}", word(), tc.draw(sampled_from(vec!["\n", "\r\n"])), word()),
        // Holds the dialect's quote.
        4 => format!("{}{}{}", word(), char::from(quote), word()),
        _ => word(),
    }
}

fn needs_quotes(cell: &str, separator: u8, quote: u8) -> bool {
    cell.bytes()
        .any(|byte| byte == separator || byte == quote || byte == b'\n' || byte == b'\r')
}

fn serialize(table: &[Vec<String>], separator: u8, quote: u8, quote_all: bool, terminator: &str) -> String {
    let quote = char::from(quote);
    let separator = char::from(separator).to_string();
    let mut text = String::new();
    for row in table {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| {
                if quote_all || needs_quotes(cell, separator.as_bytes()[0], quote as u8) {
                    let doubled = cell.replace(quote, &format!("{quote}{quote}"));
                    format!("{quote}{doubled}{quote}")
                } else {
                    cell.clone()
                }
            })
            .collect();
        text.push_str(&cells.join(&separator));
        text.push_str(terminator);
    }
    text
}

/// Reads `text` with an independent CSV reader under the reported dialect.
fn read_back(text: &str, separator: u8, quote: Option<u8>) -> Result<Vec<Vec<String>>, csv::Error> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(separator)
        .quote(quote.unwrap_or(b'"'))
        .quoting(quote.is_some())
        .from_reader(text.as_bytes());
    reader
        .records()
        .map(|record| record.map(|record| record.iter().map(str::to_string).collect()))
        .collect()
}

#[hegel::test(test_cases = 300)]
fn detected_dialect_reads_the_table_back_or_reports_low_confidence(tc: hegel::TestCase) {
    let separator = tc.draw(sampled_from(SEPARATORS.to_vec()));
    let quote = tc.draw(sampled_from(QUOTES.to_vec()));
    let quote_all = tc.draw(booleans());
    let terminator = tc.draw(sampled_from(vec!["\n", "\r\n"]));
    let final_terminator = tc.draw(booleans());
    let columns = tc.draw(integers::<usize>().min_value(2).max_value(6));
    let rows = tc.draw(integers::<usize>().min_value(2).max_value(12));
    let table: Vec<Vec<String>> = (0..rows)
        .map(|_| {
            (0..columns)
                .map(|column| draw_cell(&tc, separator, quote, column == 0))
                .collect()
        })
        .collect();
    let mut text = serialize(&table, separator, quote, quote_all, terminator);
    if !final_terminator {
        text.truncate(text.len() - terminator.len());
    }

    let detection = seaglass_data_io::csv::detect_csv_format(&text);

    let reproduced = read_back(&text, detection.separator_byte, detection.quote_char)
        .is_ok_and(|read| read == table);
    assert!(
        reproduced || detection.confidence <= LOW_CONFIDENCE,
        "written with separator {:?} and quote {:?}, detected separator {:?} and quote {:?} \
         with confidence {}:\n{text:?}",
        char::from(separator),
        char::from(quote),
        char::from(detection.separator_byte),
        detection.quote_char.map(char::from),
        detection.confidence,
    );
    if reproduced {
        assert_eq!(
            detection.rows_analyzed, rows,
            "a recovered dialect counts logical records, not physical lines:\n{text:?}"
        );
    }
}

#[hegel::test(test_cases = 200)]
fn quoted_separators_and_newlines_are_recovered(tc: hegel::TestCase) {
    // Every data row quotes a field holding the separator and a line break, so
    // the quoting is unambiguous evidence for the dialect.
    let separator = tc.draw(sampled_from(SEPARATORS.to_vec()));
    let quote = tc.draw(sampled_from(QUOTES.to_vec()));
    let rows = tc.draw(integers::<usize>().min_value(2).max_value(10));
    let sep = char::from(separator);
    let mut table = vec![vec!["id".to_string(), "note".to_string(), "score".to_string()]];
    for row in 0..rows {
        let word = tc.draw(sampled_from(WORDS.to_vec()));
        let note = format!("{word}{sep}{row}\nline {row}");
        table.push(vec![row.to_string(), note, tc.draw(integers::<i16>()).to_string()]);
    }
    let text = serialize(&table, separator, quote, false, "\n");

    let detection = seaglass_data_io::csv::detect_csv_format(&text);

    assert_eq!(detection.separator_byte, separator, "{text:?}");
    assert_eq!(detection.quote_char, Some(quote), "{text:?}");
    assert_eq!(detection.rows_analyzed, rows + 1, "{text:?}");
    assert!(detection.characteristics.consistent_columns, "{text:?}");
    assert_eq!(detection.columns_detected, 3, "{text:?}");
    assert!(detection.has_header, "{text:?}");
    assert_eq!(detection.column_types[1].name, "note");
    assert_eq!(
        detection.column_types[1].sample_values.first().map(String::as_str),
        Some(table[1][1].as_str()),
        "{text:?}"
    );
}
