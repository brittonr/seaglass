const SMALL_FILE_THRESHOLD_ROWS: usize = 100;
const MEDIUM_FILE_THRESHOLD_ROWS: usize = 10_000;
const LARGE_FILE_THRESHOLD_ROWS: usize = 100_000;

/// File characteristics accumulated over the chosen dialect's nonblank records.
#[derive(Debug, Default)]
pub(super) struct Tally {
    records: usize,
    first_width: Option<usize>,
    inconsistent_columns: bool,
    has_escape_chars: bool,
}

impl Tally {
    pub(super) fn observe(&mut self, record: super::dialect::RecordSpan<'_>) {
        debug_assert!(!record.is_blank(), "blank records are not rows");
        self.records = self.records.saturating_add(1);
        let first_width = *self.first_width.get_or_insert(record.width);
        self.inconsistent_columns |= record.width != first_width;
        self.has_escape_chars |= record.raw.contains('\\');
    }

    pub(super) const fn records(&self) -> usize {
        self.records
    }

    pub(super) fn finish(self, has_empty_lines: bool) -> crate::csv::config::CsvCharacteristics {
        let size_category = match self.records {
            0..=SMALL_FILE_THRESHOLD_ROWS => crate::csv::config::FileSizeCategory::Small,
            records if records <= MEDIUM_FILE_THRESHOLD_ROWS => {
                crate::csv::config::FileSizeCategory::Medium
            }
            records if records <= LARGE_FILE_THRESHOLD_ROWS => {
                crate::csv::config::FileSizeCategory::Large
            }
            _ => crate::csv::config::FileSizeCategory::VeryLarge,
        };

        crate::csv::config::CsvCharacteristics {
            consistent_columns: !self.inconsistent_columns,
            has_empty_lines,
            uses_escape_chars: self.has_escape_chars,
            size_category,
        }
    }
}
