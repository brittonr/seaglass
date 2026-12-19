//! A102: pipeline configuration types have one definition, in `seaglass-kernel`.

const CONFIG_TYPE_NAMES: &[&str] = &[
    "ExecutionConfig",
    "ValidationConfig",
    "Metadata",
    "IoConfig",
    "ValidationFailureMode",
];
const OWNER_PREFIX: &str = "seaglass-kernel/src/pipeline/";
const VISIBILITY_KEYWORD: &str = "pub";
const TYPE_KEYWORDS: &[&str] = &["struct ", "enum "];
const CONVERSION_PREFIXES: &[&str] = &[
    "From<seaglass_kernel::pipeline::",
    "From<seaglass_types::pipeline::config::",
];

/// `(path, type name, reason)` for same-named types that are not the pipeline config.
const REDEFINITION_ALLOWLIST: &[(&str, &str, &str)] = &[(
    "seaglass-types/src/mapping/schema.rs",
    "ValidationConfig",
    "mapping-schema validation settings, unrelated to the pipeline ValidationConfig",
)];

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    if file.path.starts_with(OWNER_PREFIX) {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for (line_number, line) in super::production_lines(file) {
        if let Some(name) = declared_config_type(line) {
            if !allowlisted(&file.path, name) {
                findings.push(super::finding(
                    super::Rule::PipelineConfigRedefinition,
                    &file.path,
                    Some(line_number),
                    format!(
                        "`{name}` is defined by seaglass_kernel::pipeline; add fields there instead of a parallel type"
                    ),
                ));
            }
        }
        let compacted = super::compact(line);
        if CONVERSION_PREFIXES
            .iter()
            .any(|prefix| compacted.contains(prefix))
        {
            findings.push(super::finding(
                super::Rule::PipelineConfigConversion,
                &file.path,
                Some(line_number),
                "conversion from a kernel pipeline config type; share the kernel type instead",
            ));
        }
    }
    findings
}

/// Name of a `pub`/`pub(..)` struct or enum declared on this line when it is a config type.
pub(super) fn declared_config_type(line: &str) -> Option<&'static str> {
    let rest = line.trim_start().strip_prefix(VISIBILITY_KEYWORD)?;
    let rest = match rest.strip_prefix('(') {
        Some(scoped) => &scoped[scoped.find(')')?..][1..],
        None => rest,
    };
    let rest = rest.trim_start();
    let declared = TYPE_KEYWORDS
        .iter()
        .find_map(|keyword| rest.strip_prefix(keyword))?
        .trim_start();
    let end = declared
        .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .unwrap_or(declared.len());
    let name = &declared[..end];
    CONFIG_TYPE_NAMES
        .iter()
        .find(|candidate| **candidate == name)
        .copied()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn allowlisted(path: &str, name: &str) -> bool {
    REDEFINITION_ALLOWLIST
        .iter()
        .any(|(allowed_path, allowed_name, _reason)| *allowed_path == path && *allowed_name == name)
}
