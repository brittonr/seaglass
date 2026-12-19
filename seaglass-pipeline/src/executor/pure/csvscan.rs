//! Pure CSV record scanning for blank lines and header-only file detection.

const CSV_PROBE_BUFFER_BYTES: usize = 8192;

/// Detect a blank physical CSV record outside quoted fields.
pub(in crate::executor) fn csv_has_blank_record<R: std::io::Read>(mut reader: R) -> bool {
    let mut buffer = [0_u8; CSV_PROBE_BUFFER_BYTES];
    let mut state = BlankScanState::initial();
    loop {
        let Ok(read_bytes) = reader.read(&mut buffer) else {
            return false;
        };
        if read_bytes == 0 {
            return false;
        }
        if state.scan_chunk(&buffer[..read_bytes]) {
            return true;
        }
    }
}

struct BlankScanState {
    is_in_quotes: bool,
    has_pending_quote: bool,
    has_line_content: bool,
}

impl BlankScanState {
    const fn initial() -> Self {
        Self {
            is_in_quotes: false,
            has_pending_quote: false,
            has_line_content: false,
        }
    }

    fn scan_chunk(&mut self, chunk: &[u8]) -> bool {
        debug_assert_ne!(chunk.len(), 0);
        let mut index: usize = 0;
        while index < chunk.len() {
            let byte = chunk[index];
            if self.has_pending_quote {
                self.has_pending_quote = false;
                if byte == b'"' {
                    self.has_line_content = true;
                    index = index.saturating_add(1);
                    continue;
                }
                self.is_in_quotes = false;
            }
            if byte == b'"' {
                index = self.advance_quote(chunk, index);
                continue;
            }
            if byte == b'\n' && !self.is_in_quotes {
                if !self.has_line_content {
                    return true;
                }
                self.has_line_content = false;
            } else if byte != b'\r' {
                self.has_line_content = true;
            }
            index = index.saturating_add(1);
        }
        debug_assert_eq!(index, chunk.len());
        false
    }

    const fn advance_quote(&mut self, chunk: &[u8], index: usize) -> usize {
        self.has_line_content = true;
        if !self.is_in_quotes {
            self.is_in_quotes = true;
            return index.saturating_add(1);
        }
        let next_index = index.saturating_add(1);
        if next_index < chunk.len() {
            if chunk[next_index] == b'"' {
                return index.saturating_add(2);
            }
            self.is_in_quotes = false;
            return next_index;
        }
        self.has_pending_quote = true;
        next_index
    }
}

/// Whether a CSV has any data after its first (possibly quoted multi-line) record.
pub(in crate::executor) fn csv_has_data_after_header<R: std::io::Read>(mut reader: R) -> bool {
    let mut buffer = [0_u8; CSV_PROBE_BUFFER_BYTES];
    let mut is_in_quotes = false;
    let mut has_pending_quote = false;
    let mut has_header_ended = false;
    loop {
        let Ok(read_bytes) = reader.read(&mut buffer) else {
            return false;
        };
        if read_bytes == 0 {
            return false;
        }
        debug_assert!(read_bytes <= buffer.len());
        for &byte in &buffer[..read_bytes] {
            if has_header_ended {
                if byte != b'\n' && byte != b'\r' {
                    return true;
                }
                continue;
            }
            if has_pending_quote {
                has_pending_quote = false;
                if byte == b'"' {
                    continue;
                }
                is_in_quotes = false;
            }
            if byte == b'"' {
                if is_in_quotes {
                    has_pending_quote = true;
                } else {
                    is_in_quotes = true;
                }
            } else if byte == b'\n' && !is_in_quotes {
                has_header_ended = true;
            }
        }
        debug_assert!(!has_pending_quote || is_in_quotes);
    }
}

/// Warning text for a lone header-only CSV.
pub(in crate::executor) fn header_only_csv_warning(label: &str) -> String {
    format!(
        "CSV input '{label}' has no data rows; its columns read as text, so numeric \
         aggregations (sum, mean) and numeric comparisons fail — populate the file \
         or convert the column first"
    )
}

/// Warning text for a header-only CSV input, or `None` when it has data.
pub fn csv_header_only_warning(path: &std::path::Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() == 0 {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    if csv_has_data_after_header(file) {
        return None;
    }
    Some(header_only_csv_warning(
        &super::inspection::input_file_label(path),
    ))
}

/// Warning text for a CSV with a blank record that Polars will load as an all-null row.
pub fn blank_csv_record_warning(path: &std::path::Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    csv_has_blank_record(file).then(|| {
        let label = super::inspection::input_file_label(path);
        format!(
            "CSV input '{label}' has a blank line; Polars loads it as a row of null values. \
             Remove blank lines or filter them"
        )
    })
}

/// Warn when a CSV has a blank record.
pub fn warn_blank_csv_records(path: &std::path::Path) {
    if let Some(warning) = blank_csv_record_warning(path) {
        tracing::warn!("{warning}");
    }
}
