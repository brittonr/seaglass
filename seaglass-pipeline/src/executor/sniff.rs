//! Pure CSV prefix sniffers and preflight guards for binary, wide-Unicode, and CR-only inputs.

use std::io::{Read, Seek};

type ExecError = super::ExecutorError;

const CSV_PREFIX_SNIFF_BYTES: u64 = 1 << 16;
const CR_ONLY_CSV_MESSAGE: &str = "CSV input ends its records with a bare carriage return (CR-only line endings, as written by Excel for Mac's \"CSV (Macintosh)\"); convert them to LF or CRLF first, for example with `tr '\\r' '\\n'`";

/// Functional core: refuse UTF-16 and UTF-32 byte-order marks.
pub(crate) fn reject_wide_unicode_csv(prefix: &[u8]) -> Result<(), ExecError> {
    let encoding = match prefix {
        [0xFF, 0xFE, 0x00, 0x00, ..] => "UTF-32 (little-endian)",
        [0x00, 0x00, 0xFE, 0xFF, ..] => "UTF-32 (big-endian)",
        [0xFF, 0xFE, ..] => "UTF-16 (little-endian)",
        [0xFE, 0xFF, ..] => "UTF-16 (big-endian)",
        _ => return Ok(()),
    };
    Err(ExecError::DataLoading(format!(
        "CSV input is {encoding} text, not UTF-8; convert it first, for example with `iconv -f UTF-16 -t UTF-8`"
    )))
}

/// Functional core: refuse CSV text whose first record ends in a bare carriage return.
pub(crate) fn reject_cr_only_csv(prefix: &[u8]) -> Result<(), ExecError> {
    let mut is_in_quotes = false;
    for (index, byte) in prefix.iter().enumerate() {
        match byte {
            b'"' => is_in_quotes = !is_in_quotes,
            b'\n' if !is_in_quotes => return Ok(()),
            b'\r' if !is_in_quotes => {
                if let Some(next) = prefix.get(index.saturating_add(1)) {
                    if *next != b'\n' {
                        return Err(ExecError::DataLoading(CR_ONLY_CSV_MESSAGE.to_string()));
                    }
                }
                return Ok(());
            }
            _ => {}
        }
    }
    Ok(())
}

/// Functional core: refuse CSV bytes that start with the signature of a binary file.
pub(crate) fn reject_binary_csv(prefix: &[u8]) -> Result<(), ExecError> {
    let known_remedy = match prefix {
        [b'P', b'A', b'R', b'1', ..] => Some("a Parquet file; set input_format = \"parquet\""),
        [b'P', b'K', 0x03, 0x04, ..] => Some(
            "a ZIP container such as an .xlsx workbook; set input_format = \"excel\" for a \
             workbook, or unzip the file",
        ),
        [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, ..] => {
            Some("an .xls workbook; set input_format = \"excel\"")
        }
        [b'A', b'R', b'R', b'O', b'W', b'1', ..] => {
            Some("an Arrow IPC file; set input_format = \"arrow\"")
        }
        [0x1F, 0x8B, ..] => Some("gzip-compressed; decompress it first, for example with `gunzip`"),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => Some("zstd-compressed; decompress it first with `unzstd`"),
        [b'B', b'Z', b'h', b'1'..=b'9', ..] => {
            Some("bzip2-compressed; decompress it first with `bunzip2`")
        }
        [0xFD, b'7', b'z', b'X', b'Z', 0x00, ..] => {
            Some("xz-compressed; decompress it first with `unxz`")
        }
        _ => None,
    };
    let is_binary = prefix.contains(&0)
        || std::str::from_utf8(prefix).is_err_and(|error| error.error_len().is_some());
    if !is_binary {
        return Ok(());
    }
    let remedy = known_remedy.unwrap_or(
        "binary data: it holds a NUL byte or an invalid utf-8 sequence; if the file is text in \
         a legacy encoding, re-encode it with `iconv -f WINDOWS-1252 -t UTF-8`, otherwise check \
         that it is the tabular data you meant",
    );
    debug_assert_ne!(remedy, "");
    debug_assert!(is_binary);
    Err(ExecError::DataLoading(format!(
        "CSV input is not CSV text: it is {remedy}"
    )))
}

/// Functional core: refuse CSV prefixes the readers would misread.
pub(crate) fn reject_unsupported_csv_prefix(prefix: &[u8]) -> Result<(), ExecError> {
    reject_wide_unicode_csv(prefix)?;
    reject_binary_csv(prefix)?;
    reject_cr_only_csv(prefix)
}

/// Refuse a CSV prefix, naming the input when the caller knows it.
pub(crate) fn reject_unsupported_csv_prefix_in(
    prefix: &[u8],
    label: &str,
) -> Result<(), ExecError> {
    reject_unsupported_csv_prefix(prefix).map_err(|error| name_csv_input(error, label))
}

/// `CSV input is ...` becomes `CSV input 'b.parquet' is ...`.
pub(crate) fn name_csv_input(error: ExecError, label: &str) -> ExecError {
    match error {
        ExecError::DataLoading(message) => {
            ExecError::DataLoading(match message.strip_prefix("CSV input") {
                Some(rest) => format!("CSV input '{label}'{rest}"),
                None => message,
            })
        }
        other => other,
    }
}

/// Imperative shell: refuse a CSV file the readers would misread, then rewind it.
pub(crate) fn ensure_supported_csv_file(
    file: &mut std::fs::File,
    label: &str,
) -> Result<(), ExecError> {
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PREFIX_SNIFF_BYTES)
        .read_to_end(&mut prefix)
        .and_then(|_| file.seek(std::io::SeekFrom::Start(0)))
        .map_err(|error| ExecError::IoError(format!("Failed to read CSV file: {error}")))?;
    reject_unsupported_csv_prefix_in(&prefix, label)
}

/// Public preflight: refuse a CSV file the readers would misread without loading rows.
pub fn validate_csv_input_file(path: &std::path::Path) -> Result<(), String> {
    debug_assert_ne!(path.as_os_str().len(), 0);
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("Failed to open CSV file: {error}"))?;
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<input>");
    debug_assert_ne!(label, "");
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PREFIX_SNIFF_BYTES)
        .read_to_end(&mut prefix)
        .and_then(|_| file.seek(std::io::SeekFrom::Start(0)))
        .map_err(|error| format!("Failed to read CSV file: {error}"))?;
    reject_unsupported_csv_prefix_in(&prefix, label).map_err(|error| error.to_string())?;
    let content = if prefix.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &prefix[3..]
    } else {
        &prefix[..]
    };
    if !content.iter().any(|byte| !byte.is_ascii_whitespace()) {
        return Err(format!("Input file is empty: '{label}'"));
    }
    Ok(())
}
