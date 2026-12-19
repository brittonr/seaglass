//! Pure CSV header decoding, header renaming, zero-padding detection, and blank-tail cleanup.

use std::io::{Read, Seek};

type Frame = polars::prelude::DataFrame;

const CSV_TYPE_CONFLICT_PREFIX: &str = "could not parse `";
const CSV_HEADER_FIELD_SLOTS: usize = 1024;
const TRAILING_SCAN_BUFFER_BYTES: usize = 4096;

/// Delimiter and quote characters for header parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CsvHeaderSyntax {
    pub(crate) separator: u8,
    pub(crate) quote: u8,
}

/// Functional core: whether `error` reports a value contradicting a sampled column type.
pub(crate) fn is_csv_type_conflict(error: &polars::prelude::PolarsError) -> bool {
    error.to_string().starts_with(CSV_TYPE_CONFLICT_PREFIX)
}

/// Functional core: whether `value` is a number written with leading zeros.
pub(crate) fn is_zero_padded_number(value: &str) -> bool {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    whole.len() > 1
        && whole.starts_with('0')
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

/// Pure: decode a CSV header record from bounded bytes into column names.
pub(crate) fn csv_header_names(prefix: &[u8], syntax: CsvHeaderSyntax) -> Option<Vec<String>> {
    debug_assert_ne!(prefix.len(), 0);
    let mut reader = csv_core::ReaderBuilder::new()
        .delimiter(syntax.separator)
        .quote(syntax.quote)
        .build();
    let mut field_data = vec![0_u8; prefix.len().saturating_add(1)];
    let mut field_ends = vec![0_usize; CSV_HEADER_FIELD_SLOTS];
    let (result, _, written_bytes, end_count) =
        reader.read_record(prefix, &mut field_data, &mut field_ends);
    if result != csv_core::ReadRecordResult::Record || end_count == 0 {
        return None;
    }
    let mut names = Vec::with_capacity(end_count);
    let mut start_idx: usize = 0;
    for &end_idx in &field_ends[..end_count] {
        if end_idx < start_idx || end_idx > written_bytes {
            return None;
        }
        names.push(String::from_utf8_lossy(&field_data[start_idx..end_idx]).into_owned());
        start_idx = end_idx;
    }
    debug_assert_eq!(names.len(), end_count);
    Some(names)
}

/// Rename `frame` columns to `names` when the target list is a unique permutation candidate.
pub(crate) fn rename_csv_headers(
    frame: &mut Frame,
    names: &[String],
) -> polars::prelude::PolarsResult<()> {
    if names.len() != frame.width() {
        return Ok(());
    }
    debug_assert_eq!(names.len(), frame.width());
    let mut targets = Vec::with_capacity(names.len());
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for name in names {
        let count = counts.entry(name.as_str()).or_insert(0);
        if *count == 0 {
            targets.push(name.clone());
        } else {
            targets.push(format!("{name}_duplicated_{}", count.saturating_sub(1)));
        }
        *count = count.saturating_add(1);
    }
    let mut unique = std::collections::BTreeSet::new();
    if !targets.iter().all(|name| unique.insert(name.as_str())) {
        return Ok(());
    }
    let current: Vec<String> = frame
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    debug_assert_eq!(current.len(), frame.width());
    for (index, target) in targets.iter().enumerate() {
        if current[index] == *target {
            continue;
        }
        if current
            .iter()
            .enumerate()
            .any(|(other, name)| other != index && name == target)
        {
            return Ok(());
        }
        frame.rename(
            current[index].as_str(),
            polars::prelude::PlSmallStr::from_str(target),
        )?;
    }
    debug_assert_eq!(frame.width(), current.len());
    Ok(())
}

/// Blank lines after the last record of a CSV source, counted from its end.
pub(super) fn trailing_blank_lines<R: Read + Seek>(source: &mut R) -> std::io::Result<usize> {
    let mut buffer = [0_u8; TRAILING_SCAN_BUFFER_BYTES];
    let buffer_len_bytes = match u64::try_from(buffer.len()) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    };
    let mut byte_pos = source.seek(std::io::SeekFrom::End(0))?;
    let mut newline_count: usize = 0;
    'scan: while byte_pos > 0 {
        let start_byte = byte_pos.saturating_sub(buffer_len_bytes);
        let span_bytes = byte_pos.saturating_sub(start_byte);
        let read_len_bytes = match usize::try_from(span_bytes) {
            Ok(converted) => converted,
            Err(_) => buffer.len(),
        };
        source.seek(std::io::SeekFrom::Start(start_byte))?;
        source.read_exact(&mut buffer[..read_len_bytes])?;
        for &byte in buffer[..read_len_bytes].iter().rev() {
            match byte {
                b'\n' => newline_count = newline_count.saturating_add(1),
                b'\r' => {}
                _ => break 'scan,
            }
        }
        byte_pos = start_byte;
    }
    source.rewind()?;
    debug_assert!(buffer_len_bytes > 0);
    debug_assert_eq!(source.stream_position().ok(), Some(0));
    Ok(newline_count.saturating_sub(1))
}

/// Pure: drop the last `rows_count` rows when every value in them is null.
pub(super) fn drop_trailing_null_rows(frame: Frame, rows_count: usize) -> Frame {
    let height_rows = frame.height();
    if rows_count == 0 || rows_count > height_rows || frame.width() == 0 {
        return frame;
    }
    let kept_rows = height_rows.saturating_sub(rows_count);
    let kept_i64 = match i64::try_from(kept_rows) {
        Ok(converted) => converted,
        Err(_) => i64::MAX,
    };
    debug_assert!(kept_rows < height_rows);
    let tail = frame.slice(kept_i64, rows_count);
    debug_assert_eq!(tail.height(), rows_count);
    let is_all_null = tail
        .columns()
        .iter()
        .all(|column| column.null_count() == rows_count);
    if is_all_null {
        frame.slice(0, kept_rows)
    } else {
        frame
    }
}
