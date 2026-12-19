//! A070: a present-but-unparseable transformation parameter must fail, never read as absent.
//!
//! Refuses `.parse().ok()` / `.parse::<T>().ok()` in a statement that looks up a parameter
//! (`params.get(` or `.get(..PARAM_..)`); use the `TransformationErrorUtils` parsers or the
//! validated value instead.

const SCOPED_PREFIXES: &[&str] = &[
    "seaglass-transform-polars/src/",
    "seaglass-transformations/src/",
];
const STATEMENT_SEPARATOR: char = ';';
const PARSE_CALL: &str = ".parse";
const TURBOFISH_OPEN: &str = "::<";
const PARSE_OK_TAIL: &str = "().ok()";
const PARAMS_LOOKUP: &str = "params.get(";
const GET_CALL: &str = ".get(";
const PARAM_CONST_MARKER: &str = "PARAM_";

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    if !SCOPED_PREFIXES
        .iter()
        .any(|prefix| file.path.starts_with(prefix))
    {
        return Vec::new();
    }
    let text = super::production_text(file);
    let line_numbers: Vec<usize> = super::production_lines(file)
        .into_iter()
        .map(|(line_number, _)| line_number)
        .collect();
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    let mut statement_start = 0usize;
    for statement in text.split(STATEMENT_SEPARATOR) {
        for offset in silent_parse_offsets(statement) {
            let absolute = statement_start.saturating_add(offset);
            let line_index = text[..absolute].matches('\n').count();
            findings.push(super::finding(
                super::Rule::SilentParamParse,
                &file.path,
                line_numbers.get(line_index).copied(),
                "parameter lookup parsed with `.parse().ok()` reads an unparseable value as absent; fail with the parameter name instead",
            ));
        }
        statement_start = statement_start
            .saturating_add(statement.len())
            .saturating_add(STATEMENT_SEPARATOR.len_utf8());
    }
    findings
}

/// Byte offsets of `.parse` calls in `statement` that end in `.ok()` after a parameter lookup.
pub(super) fn silent_parse_offsets(statement: &str) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(super::FINDING_CAPACITY);
    for (offset, _) in statement.match_indices(PARSE_CALL) {
        let tail = super::compact(&statement[offset.saturating_add(PARSE_CALL.len())..]);
        if !ends_in_ok(&tail) {
            continue;
        }
        if looks_up_param(&super::compact(&statement[..offset])) {
            offsets.push(offset);
        }
    }
    offsets
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn ends_in_ok(tail: &str) -> bool {
    let after_generics = match tail.strip_prefix(TURBOFISH_OPEN) {
        Some(generics) => match generics.find('>') {
            Some(close) => &generics[close.saturating_add(1)..],
            None => return false,
        },
        None => tail,
    };
    after_generics.starts_with(PARSE_OK_TAIL)
}

fn looks_up_param(compacted_prefix: &str) -> bool {
    if compacted_prefix.contains(PARAMS_LOOKUP) {
        return true;
    }
    compacted_prefix.match_indices(GET_CALL).any(|(offset, _)| {
        let argument = &compacted_prefix[offset.saturating_add(GET_CALL.len())..];
        let argument = argument.split(')').next().unwrap_or_default();
        argument.contains(PARAM_CONST_MARKER)
    })
}
