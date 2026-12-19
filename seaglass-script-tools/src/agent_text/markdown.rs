//! Minimal Markdown scanning: fenced blocks, inline code spans, inline links, ISO dates.

const FENCE_MARKERS: &[&str] = &["```", "~~~"];
const CODE_SPAN_DELIMITER: char = '`';
const LINK_OPEN: &str = "](";
const LINK_TEXT_OPEN: char = '[';
const ISO_DATE_LEN: usize = 10;
const ISO_DATE_DASHES: [usize; 2] = [4, 7];
const LINE_CAPACITY: usize = 256;

/// One prose line (outside fenced code blocks) with its 1-based line number.
pub(super) struct ProseLine<'a> {
    pub(super) number: usize,
    pub(super) text: &'a str,
}

/// Lines outside fenced code blocks.
pub(super) fn prose_lines(text: &str) -> Vec<ProseLine<'_>> {
    let mut lines = Vec::with_capacity(LINE_CAPACITY);
    let mut open_fence: Option<&str> = None;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let fence = FENCE_MARKERS
            .iter()
            .copied()
            .find(|marker| trimmed.starts_with(marker));
        match (open_fence, fence) {
            (None, Some(marker)) => open_fence = Some(marker),
            (Some(open), Some(marker)) if open == marker => open_fence = None,
            (None, None) => lines.push(ProseLine {
                number: super::line_number(index),
                text: line,
            }),
            _ => {}
        }
    }
    lines
}

/// Contents of the inline code spans on one line (single- or multi-backtick delimited).
pub(super) fn code_spans(line: &str) -> Vec<&str> {
    let mut spans = Vec::with_capacity(LINE_CAPACITY);
    let mut rest = line;
    while let Some(start) = rest.find(CODE_SPAN_DELIMITER) {
        let run = delimiter_run(&rest[start..]);
        let body_start = start.saturating_add(run.len());
        let body = &rest[body_start..];
        let Some(end) = body.find(run) else {
            break;
        };
        spans.push(body[..end].trim());
        rest = &body[end.saturating_add(run.len())..];
    }
    spans
}

/// The line with every inline code span removed, so link and date scans skip code.
pub(super) fn without_code_spans(line: &str) -> String {
    let mut prose = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(start) = rest.find(CODE_SPAN_DELIMITER) {
        prose.push_str(&rest[..start]);
        let run = delimiter_run(&rest[start..]);
        let body = &rest[start.saturating_add(run.len())..];
        match body.find(run) {
            Some(end) => rest = &body[end.saturating_add(run.len())..],
            None => {
                rest = body;
                break;
            }
        }
    }
    prose.push_str(rest);
    prose
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn delimiter_run(text: &str) -> &str {
    let end = text
        .find(|ch: char| ch != CODE_SPAN_DELIMITER)
        .unwrap_or(text.len());
    &text[..end]
}

/// Targets of inline links `[text](target)` on a prose line with code spans removed.
pub(super) fn link_targets(prose: &str) -> Vec<String> {
    let mut targets = Vec::with_capacity(LINE_CAPACITY);
    for (offset, _) in prose.match_indices(LINK_OPEN) {
        if !prose[..offset].contains(LINK_TEXT_OPEN) {
            continue;
        }
        let body = &prose[offset.saturating_add(LINK_OPEN.len())..];
        if let Some(target) = link_target(body) {
            targets.push(target);
        }
    }
    targets
}

fn link_target(body: &str) -> Option<String> {
    let mut depth = 0usize;
    let mut end = None;
    for (index, ch) in body.char_indices() {
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' if depth == 0 => {
                end = Some(index);
                break;
            }
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let inner = body[..end?].trim();
    let target = inner.split_whitespace().next()?;
    let target = target.trim_start_matches('<').trim_end_matches('>');
    (!target.is_empty()).then(|| target.to_string())
}

/// True when the line contains a `YYYY-MM-DD` date.
pub(super) fn contains_iso_date(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.windows(ISO_DATE_LEN).any(|window| {
        window.iter().enumerate().all(|(index, byte)| {
            if ISO_DATE_DASHES.contains(&index) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
    })
}
