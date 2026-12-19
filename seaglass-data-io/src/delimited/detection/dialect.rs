//! Quote-aware record parsing and joint dialect scoring.
//!
//! Follows CleverCSV (van den Burg, Nazábal and Sutton, "Wrangling Messy CSV
//! Files by Detecting Row and Type Patterns", arXiv:1811.11242): every candidate
//! (separator, quote, escape) parses the same bounded sample, and its score is
//! the row-length pattern consistency of that parse times the fraction of its
//! cells that look like a known kind of value.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Separator candidates; on equal scores the earlier candidate wins, so the CSV
/// default comes first.
const CANDIDATE_SEPARATORS: [u8; 6] = [b',', b';', b'\t', b'|', b':', b' '];
/// Quote candidates in tie-break order; `None` reads quote characters as data.
const CANDIDATE_QUOTES: [Option<u8>; 3] = [Some(b'"'), Some(b'\''), None];
/// The escape candidate, tried only when the sample contains it.
const BACKSLASH: u8 = b'\\';
/// Floor for one-cell rows, so a single-column parse still scores. CleverCSV
/// uses 1e-3; at that size one stray split row (a quote misread as data that
/// leaves a separator outside its field) outscores a clean single-column parse
/// even when most of its cells are malformed, so the floor is larger here.
const PATTERN_EPSILON: f64 = 0.1;
/// Floor for a parse with no cell of a known kind.
const TYPE_EPSILON: f64 = 1e-10;
/// Characters that may appear in an unquoted cell that reads as plain text,
/// besides letters, digits, and spaces. Separator candidates, quotes and
/// backslashes are absent: a cell holding one is more likely a misparse.
const TEXT_PUNCTUATION: &str = "-_.()/&+#%$€£¥!?*=~[]{}<>@^'";

/// A delimited-text dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Dialect {
    pub(super) separator: u8,
    /// The quote that opens a field at its start; `None` disables quoting.
    pub(super) quote: Option<u8>,
    /// A byte that makes the next byte literal, inside and outside quotes.
    pub(super) escape: Option<u8>,
}

/// One decoded cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cell {
    pub(super) value: String,
    /// Opened and closed by the dialect's quote with nothing after the close.
    pub(super) quoted: bool,
}

/// One logical record: its source text without the line terminator and its
/// number of cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RecordSpan<'a> {
    pub(super) raw: &'a str,
    pub(super) width: usize,
}

impl RecordSpan<'_> {
    /// Whitespace-only source text is a blank line, not a row. Quoted blank
    /// fields keep their quotes in the source, so they are rows.
    pub(super) fn is_blank(&self) -> bool {
        self.raw.trim().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldState {
    Start,
    Unquoted,
    Quoted,
    /// Just past a closing quote.
    Closed,
}

/// Splits text into logical records under one dialect.
///
/// A quote opens a field only at the field's start; inside it a doubled quote
/// is one literal quote, and separators and newlines are field content. Text
/// after a closing quote stays in the cell, which then no longer counts as
/// quoted. Records end at `\n` or `\r\n`; a quoted field left open at the end
/// of the input ends there.
pub(super) struct Parser<'a> {
    data: &'a str,
    position: usize,
    dialect: Dialect,
    opened_quote: bool,
}

impl<'a> Parser<'a> {
    pub(super) fn new(data: &'a str, dialect: Dialect) -> Self {
        debug_assert!(dialect.separator.is_ascii(), "separators are ASCII");
        debug_assert!(
            dialect.quote.is_none_or(|quote| quote.is_ascii() && quote != dialect.separator),
            "quotes are ASCII and differ from the separator"
        );
        Self {
            data,
            position: 0,
            dialect,
            opened_quote: false,
        }
    }

    /// Whether the dialect's quote has opened any field parsed so far.
    pub(super) const fn opened_quote(&self) -> bool {
        self.opened_quote
    }

    /// Parses the next record, appending its decoded cells to `cells` when given.
    pub(super) fn next_record(&mut self, mut cells: Option<&mut Vec<Cell>>) -> Option<RecordSpan<'a>> {
        let bytes = self.data.as_bytes();
        let start = self.position;
        if start >= bytes.len() {
            return None;
        }
        let Dialect {
            separator,
            quote,
            escape,
        } = self.dialect;
        let collect = cells.is_some();
        let mut value = Vec::new();
        let mut state = FieldState::Start;
        let mut width = 0_usize;
        let mut end = bytes.len();
        let mut next = bytes.len();
        let mut index = start;
        while index < bytes.len() {
            let byte = bytes[index];
            if state == FieldState::Start {
                if Some(byte) == quote {
                    self.opened_quote = true;
                    state = FieldState::Quoted;
                    index += 1;
                    continue;
                }
                state = FieldState::Unquoted;
            }
            let escaped = (Some(byte) == escape)
                .then(|| bytes.get(index + 1).copied())
                .flatten();
            if state == FieldState::Quoted {
                if let Some(literal) = escaped {
                    push(collect, &mut value, literal);
                    index += 2;
                } else if Some(byte) == quote && bytes.get(index + 1) == Some(&byte) {
                    push(collect, &mut value, byte);
                    index += 2;
                } else if Some(byte) == quote {
                    state = FieldState::Closed;
                    index += 1;
                } else {
                    push(collect, &mut value, byte);
                    index += 1;
                }
                continue;
            }
            // Unquoted, or just past a closing quote.
            if byte == separator {
                finish_cell(&mut cells, &mut value, state == FieldState::Closed);
                width += 1;
                state = FieldState::Start;
                index += 1;
                continue;
            }
            if byte == b'\n' || (byte == b'\r' && bytes.get(index + 1) == Some(&b'\n')) {
                end = index;
                next = index + if byte == b'\r' { 2 } else { 1 };
                break;
            }
            state = FieldState::Unquoted;
            if let Some(literal) = escaped {
                push(collect, &mut value, literal);
                index += 2;
            } else {
                push(collect, &mut value, byte);
                index += 1;
            }
        }
        finish_cell(&mut cells, &mut value, state == FieldState::Closed);
        width += 1;
        self.position = next;
        debug_assert!(self.data.is_char_boundary(end), "records end at ASCII bytes");
        Some(RecordSpan {
            raw: &self.data[start..end],
            width,
        })
    }
}

fn push(collect: bool, value: &mut Vec<u8>, byte: u8) {
    if collect {
        value.push(byte);
    }
}

fn finish_cell(cells: &mut Option<&mut Vec<Cell>>, value: &mut Vec<u8>, quoted: bool) {
    let Some(cells) = cells.as_deref_mut() else {
        return;
    };
    // Cells split only at ASCII bytes, so the bytes stay valid UTF-8.
    let bytes = std::mem::take(value);
    let value = String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
    cells.push(Cell { value, quoted });
}

/// The chosen dialect and how clearly it beat the alternatives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct DialectChoice {
    pub(super) dialect: Dialect,
    /// `1 - runner_up / best` over candidates that report a different
    /// separator or quote and parse the sample differently; `1.0` when every
    /// other candidate parses it the same way.
    pub(super) margin: f32,
    /// Whether any sampled record has more than one cell.
    pub(super) separator_seen: bool,
}

#[derive(Debug, Clone, Copy)]
struct Candidate {
    dialect: Dialect,
    score: f64,
    /// Identifies the parsed cells, so equivalent parses do not compete.
    fingerprint: u64,
    separator_seen: bool,
}

impl Candidate {
    /// The separator and quote as reported: a quote that never opened a field
    /// in the sample is reported as `None`.
    const fn reported(&self) -> (u8, Option<u8>) {
        (self.dialect.separator, self.dialect.quote)
    }
}

/// Chooses the dialect that best explains `sample`, scoring at most
/// `max_records` nonblank records per candidate.
pub(super) fn choose_dialect(sample: &str, max_records: usize) -> DialectChoice {
    let escapes: &[Option<u8>] = if sample.as_bytes().contains(&BACKSLASH) {
        &[None, Some(BACKSLASH)]
    } else {
        &[None]
    };
    let mut candidates = Vec::with_capacity(CANDIDATE_SEPARATORS.len() * CANDIDATE_QUOTES.len() * escapes.len());
    for separator in CANDIDATE_SEPARATORS {
        for quote in CANDIDATE_QUOTES {
            for &escape in escapes {
                let dialect = Dialect {
                    separator,
                    quote,
                    escape,
                };
                candidates.push(score_candidate(sample, dialect, max_records));
            }
        }
    }
    // Strictly greater: equal scores keep the earlier candidate.
    let best = candidates
        .iter()
        .copied()
        .reduce(|best, candidate| if candidate.score > best.score { candidate } else { best })
        .unwrap_or_else(|| score_candidate(sample, default_dialect(), max_records));
    let runner_up = candidates
        .iter()
        .filter(|candidate| {
            candidate.reported() != best.reported() && candidate.fingerprint != best.fingerprint
        })
        .map(|candidate| candidate.score)
        .fold(0.0_f64, f64::max);
    let margin = if best.score > 0.0 {
        (1.0 - runner_up / best.score).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    debug_assert!(margin.is_finite(), "dialect margin must be finite");
    DialectChoice {
        dialect: best.dialect,
        margin,
        separator_seen: best.separator_seen,
    }
}

const fn default_dialect() -> Dialect {
    Dialect {
        separator: CANDIDATE_SEPARATORS[0],
        quote: CANDIDATE_QUOTES[0],
        escape: None,
    }
}

/// Parses the sample with one dialect and scores pattern times type consistency.
fn score_candidate(sample: &str, dialect: Dialect, max_records: usize) -> Candidate {
    let mut parser = Parser::new(sample, dialect);
    let mut cells = Vec::new();
    let mut widths: BTreeMap<usize, usize> = BTreeMap::new();
    let mut hasher = DefaultHasher::new();
    let mut records = 0_usize;
    let mut known_cells = 0_usize;
    let mut total_cells = 0_usize;
    while records < max_records {
        cells.clear();
        let Some(record) = parser.next_record(Some(&mut cells)) else {
            break;
        };
        if record.is_blank() {
            continue;
        }
        records += 1;
        *widths.entry(record.width).or_default() += 1;
        record.width.hash(&mut hasher);
        for cell in &cells {
            cell.value.hash(&mut hasher);
            total_cells += 1;
            known_cells += usize::from(is_known_cell(cell));
        }
    }
    let pattern = pattern_score(&widths);
    let types = if total_cells == 0 {
        TYPE_EPSILON
    } else {
        (known_cells as f64 / total_cells as f64).max(TYPE_EPSILON)
    };
    let reported_quote = dialect.quote.filter(|_| parser.opened_quote());
    Candidate {
        dialect: Dialect {
            quote: reported_quote,
            ..dialect
        },
        score: pattern * types,
        fingerprint: hasher.finish(),
        separator_seen: widths.keys().any(|&width| width > 1),
    }
}

/// CleverCSV's pattern score `(1/K) Σ N_k · max(ε, L_k − 1) / L_k` over the
/// `K` distinct row lengths `L_k`, each seen in `N_k` rows, divided by the row
/// count `Σ N_k`. Consistent rows of several cells score high; ragged or
/// one-cell parses score low. Unlike CleverCSV, the score is per row: a quote
/// misread as data splits each multi-line record into several rows, and an
/// unnormalized score would reward those extra rows.
fn pattern_score(widths: &BTreeMap<usize, usize>) -> f64 {
    let rows: usize = widths.values().sum();
    if rows == 0 {
        return 0.0;
    }
    let total: f64 = widths
        .iter()
        .map(|(&width, &rows)| {
            let width = width as f64;
            rows as f64 * (width - 1.0).max(PATTERN_EPSILON) / width
        })
        .sum();
    total / widths.len() as f64 / rows as f64
}

/// Whether a cell reads as a known kind of value: empty, a number, a boolean,
/// a date, time or date-time, a URL or e-mail address, plain text, or any
/// cleanly quoted field.
fn is_known_cell(cell: &Cell) -> bool {
    if cell.quoted {
        return true;
    }
    let value = cell.value.trim();
    value.is_empty()
        || is_number(value)
        || crate::delimited::inference::parse_boolean(value).is_some()
        || crate::delimited::inference::is_date_pattern(value)
        || crate::delimited::inference::is_datetime_pattern(value)
        || matches_known_pattern(value)
        || is_plain_text(value)
}

fn is_number(value: &str) -> bool {
    value.parse::<f64>().is_ok()
}

/// Numbers with digit grouping, a decimal comma, percent or currency signs;
/// times of day; URLs; and e-mail addresses.
fn matches_known_pattern(value: &str) -> bool {
    static PATTERNS: std::sync::LazyLock<Result<regex::RegexSet, regex::Error>> =
        std::sync::LazyLock::new(|| {
            regex::RegexSet::new([
                r"^[$€£¥]?\s?[+-]?(?:\d{1,3}(?:[,.' ]\d{3})+|\d+)(?:[.,]\d+)?\s?[%$€£¥]?$",
                r"^\d{1,2}:\d{2}(?::\d{2}(?:[.,]\d+)?)?(?:\s?[AaPp]\.?[Mm]\.?)?$",
                r"^(?:[A-Za-z][A-Za-z0-9+.-]*://|www\.)[^\s,;|]+$",
                r"^[^@\s,;|:]+@[^@\s,;|:]+\.[A-Za-z]{2,}$",
            ])
        });
    PATTERNS
        .as_ref()
        .is_ok_and(|patterns| patterns.is_match(value))
}

/// Letters, digits, spaces and common punctuation, not starting or ending with
/// an apostrophe (a stray single quote).
fn is_plain_text(value: &str) -> bool {
    !value.starts_with('\'')
        && !value.ends_with('\'')
        && value
            .chars()
            .all(|character| character.is_alphanumeric() || character == ' ' || TEXT_PUNCTUATION.contains(character))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(data: &str, separator: u8, quote: Option<u8>, escape: Option<u8>) -> Vec<(String, Vec<Cell>)> {
        let mut parser = Parser::new(
            data,
            Dialect {
                separator,
                quote,
                escape,
            },
        );
        let mut records = Vec::new();
        loop {
            let mut cells = Vec::new();
            let Some(record) = parser.next_record(Some(&mut cells)) else {
                break;
            };
            assert_eq!(record.width, cells.len());
            records.push((record.raw.to_string(), cells));
        }
        records
    }

    fn values(records: &[(String, Vec<Cell>)]) -> Vec<Vec<&str>> {
        records
            .iter()
            .map(|(_, cells)| cells.iter().map(|cell| cell.value.as_str()).collect())
            .collect()
    }

    #[test]
    fn quoted_separators_newlines_and_doubled_quotes_stay_in_their_field() {
        let records = parse("a,\"b,\r\nc\"\"d\"\r\ne,f\n", b',', Some(b'"'), None);

        assert_eq!(values(&records), [vec!["a", "b,\r\nc\"d"], vec!["e", "f"]]);
        assert_eq!(records[0].0, "a,\"b,\r\nc\"\"d\"");
        assert!(!records[0].1[0].quoted);
        assert!(records[0].1[1].quoted);
    }

    #[test]
    fn quotes_open_fields_only_at_their_start() {
        let records = parse("O'Brien;'x;y'z\n", b';', Some(b'\''), None);

        assert_eq!(values(&records), [vec!["O'Brien", "x;yz"]]);
        assert!(!records[0].1[1].quoted, "text after the closing quote");
    }

    #[test]
    fn escapes_make_the_next_byte_literal() {
        let records = parse("a\\,b,\"c\\\"d\"\n", b',', Some(b'"'), Some(b'\\'));

        assert_eq!(values(&records), [vec!["a,b", "c\"d"]]);
    }

    #[test]
    fn unterminated_quotes_end_with_the_input_and_blank_lines_are_records() {
        let records = parse("\n \t\na,\"open\nstill", b',', Some(b'"'), None);

        assert_eq!(values(&records), [vec![""], vec![" \t"], vec!["a", "open\nstill"]]);
        assert!(!records[2].1[1].quoted);
    }

    #[test]
    fn quoted_separators_choose_the_real_separator_and_quote() {
        let sample = "'family; given';age\n'O''Brien; Zoë';30\n'D''Arcy; 李';40\n";

        let choice = choose_dialect(sample, 100);

        assert_eq!(choice.dialect.separator, b';');
        assert_eq!(choice.dialect.quote, Some(b'\''));
        assert!(choice.margin > 0.5, "{choice:?}");
    }

    #[test]
    fn unused_quotes_report_no_quote() {
        let choice = choose_dialect("name,age\nO'Brien,30\nD'Arcy,40\n", 100);

        assert_eq!(choice.dialect.separator, b',');
        assert_eq!(choice.dialect.quote, None);
    }

    #[test]
    fn escaped_separators_choose_the_escape_dialect() {
        let choice = choose_dialect("name,note\nAda,a\\,b\nGrace,c\\,d\nLinus,e\\,f\n", 100);

        assert_eq!(choice.dialect.separator, b',');
        assert_eq!(choice.dialect.escape, Some(b'\\'));
    }

    #[test]
    fn decimal_commas_choose_the_semicolon() {
        let choice = choose_dialect("a;b\n3,5;4,25\n1,5;2,75\n", 100);

        assert_eq!(choice.dialect.separator, b';');
    }
}
