const SMALL_FILE_THRESHOLD_ROWS: usize = 100;
const MEDIUM_FILE_THRESHOLD_ROWS: usize = 10_000;
const LARGE_FILE_THRESHOLD_ROWS: usize = 100_000;

pub(super) fn summarize(
    lines: &[&str],
    separator_byte: u8,
) -> crate::csv::config::CsvCharacteristics {
    debug_assert!(
        !lines.is_empty(),
        "characteristics analysis needs sample lines"
    );
    debug_assert!(separator_byte.is_ascii(), "CSV delimiter should be ASCII");

    let mut is_consistent_columns = true;
    let mut has_empty_lines = false;
    let mut has_escape_chars = false;

    let separator_char = separator_byte as char;
    let mut column_counts = Vec::with_capacity(lines.len());

    for line in lines.iter() {
        if line.trim().is_empty() {
            has_empty_lines = true;
            continue;
        }

        let parts: Vec<&str> = line.split(separator_char).collect();
        column_counts.push(parts.len());

        if line.contains('\\') {
            has_escape_chars = true;
        }
    }

    if let Some(&first_count) = column_counts.first() {
        is_consistent_columns = column_counts.iter().all(|&count| count == first_count);
    }

    let file_category = match lines.len() {
        0..=SMALL_FILE_THRESHOLD_ROWS => crate::csv::config::FileSizeCategory::Small,
        _ if lines.len() <= MEDIUM_FILE_THRESHOLD_ROWS => {
            crate::csv::config::FileSizeCategory::Medium
        }
        _ if lines.len() <= LARGE_FILE_THRESHOLD_ROWS => {
            crate::csv::config::FileSizeCategory::Large
        }
        _ => crate::csv::config::FileSizeCategory::VeryLarge,
    };

    debug_assert!(
        column_counts.len() <= lines.len(),
        "column counts cannot exceed analyzed lines"
    );

    crate::csv::config::CsvCharacteristics {
        consistent_columns: is_consistent_columns,
        has_empty_lines,
        uses_escape_chars: has_escape_chars,
        size_category: file_category,
    }
}
