//! A040: every Polars dependency edge either inherits the workspace pin or repeats it exactly
//! (`version = "=0.55.2"`, `default-features = false`).

const POLARS_CRATE: &str = "polars";
const POLARS_CRATE_PREFIX: &str = "polars-";
const DEPENDENCIES_SECTION: &str = "dependencies";
const WORKSPACE_INHERITED: &str = "workspace=true";
const DEFAULT_FEATURES_OFF: &str = "default-features=false";
const VERSION_PIN: &str = "version=\"=0.55.2\"";
const TOML_COMMENT: char = '#';

struct TableDependency<'a> {
    name: &'a str,
    line: usize,
}

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    if !super::is_manifest(file) {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    let mut in_dependency_section = false;
    let mut table: Option<TableDependency<'_>> = None;
    let mut table_body = String::with_capacity(file.text.len());
    for (index, raw_line) in file.text.lines().enumerate() {
        let line = raw_line
            .split(TOML_COMMENT)
            .next()
            .unwrap_or_default()
            .trim();
        if let Some(header) = section_header(line) {
            if let Some(done) = table.take() {
                findings.extend(edge_finding(file, done.name, done.line, &table_body));
            }
            table_body.clear();
            in_dependency_section = is_dependency_section(header);
            table = dependency_table(header).map(|name| TableDependency {
                name,
                line: super::line_number(index),
            });
            continue;
        }
        if table.is_some() {
            table_body.push_str(line);
            table_body.push(',');
            continue;
        }
        if !in_dependency_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let name = unquote(key.trim());
        if is_polars_crate(name) {
            findings.extend(edge_finding(file, name, super::line_number(index), value));
        }
    }
    if let Some(done) = table {
        findings.extend(edge_finding(file, done.name, done.line, &table_body));
    }
    findings
}

/// Problem with one Polars edge specification, if any.
pub(super) fn edge_problem(spec: &str) -> Option<&'static str> {
    let compacted = super::compact(spec);
    if compacted.contains(WORKSPACE_INHERITED) {
        return None;
    }
    if !compacted.contains(DEFAULT_FEATURES_OFF) {
        return Some("must use `workspace = true` or set `default-features = false`");
    }
    if !compacted.contains(VERSION_PIN) {
        return Some("must use `workspace = true` or pin `version = \"=0.55.2\"`");
    }
    None
}

fn edge_finding(
    file: &super::SourceFile,
    name: &str,
    line: usize,
    spec: &str,
) -> Option<super::Finding> {
    let problem = edge_problem(spec)?;
    Some(super::finding(
        super::Rule::PolarsDependencyEdge,
        &file.path,
        Some(line),
        format!("Polars dependency `{name}` {problem}"),
    ))
}

fn section_header(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']')
}

fn is_dependency_section(header: &str) -> bool {
    header
        .rsplit('.')
        .next()
        .is_some_and(|last| last.trim().ends_with(DEPENDENCIES_SECTION))
}

/// Crate name of a `[...dependencies.polars-x]` table header.
fn dependency_table(header: &str) -> Option<&str> {
    let (section, name) = header.rsplit_once('.')?;
    let name = unquote(name.trim());
    let in_dependencies = section.trim().ends_with(DEPENDENCIES_SECTION);
    (in_dependencies && is_polars_crate(name)).then_some(name)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn is_polars_crate(name: &str) -> bool {
    name == POLARS_CRATE || name.starts_with(POLARS_CRATE_PREFIX)
}

fn unquote(key: &str) -> &str {
    key.trim_matches('"')
}
