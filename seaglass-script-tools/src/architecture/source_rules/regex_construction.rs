//! A063: regex transformations compile authored patterns only through
//! `implementations::patterns::resolve_regex`, which expands `:name` shortcuts.

const SCOPED_PREFIX: &str = "seaglass-transform-polars/src/implementations/";
const OWNER_PATH: &str = "seaglass-transform-polars/src/implementations/patterns.rs";
const CONSTRUCTORS: &[&str] = &[
    "Regex::new(",
    "RegexBuilder::new(",
    "compile_regex_pattern(",
];

/// `(path, reason)` for modules that compile fixed internal patterns, never authored ones.
const ALLOWLIST: &[(&str, &str)] = &[(
    "seaglass-transform-polars/src/implementations/text/common.rs",
    "compiles the fixed NON_ALPHANUMERIC/WHITESPACE_NORMALIZE patterns; no authored pattern or :name shortcut reaches it",
)];

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    let exempt = file.path == OWNER_PATH
        || ALLOWLIST
            .iter()
            .any(|(allowed_path, _reason)| *allowed_path == file.path);
    if !file.path.starts_with(SCOPED_PREFIX) || exempt {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for (line_number, line) in super::production_lines(file) {
        if let Some(constructor) = CONSTRUCTORS.iter().find(|call| line.contains(**call)) {
            findings.push(super::finding(
                super::Rule::DirectRegexConstruction,
                &file.path,
                Some(line_number),
                format!(
                    "`{constructor}..)` outside patterns.rs; resolve authored patterns through patterns::resolve_regex so :name shortcuts expand"
                ),
            ));
        }
    }
    findings
}
