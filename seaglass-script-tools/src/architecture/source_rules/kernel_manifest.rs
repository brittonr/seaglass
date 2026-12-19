//! A103: `seaglass-kernel` stays a `#![no_std]` crate whose only normal dependencies are the
//! reviewed `libm` and `serde`, so time, identifiers and randomness can only come from callers.
//! Adding a dependency means reviewing it here.

const KERNEL_MANIFEST: &str = "seaglass-kernel/Cargo.toml";
const KERNEL_ROOT: &str = "seaglass-kernel/src/lib.rs";
const NO_STD_ATTRIBUTE: &str = "#![no_std]";
const ALLOWED_DEPENDENCIES: &[&str] = &["libm", "serde"];
const NORMAL_SECTION: &str = "dependencies";
const NORMAL_SECTION_SUFFIX: &str = ".dependencies";
const TOML_COMMENT: char = '#';

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    if file.path == KERNEL_ROOT {
        return no_std_finding(file).into_iter().collect();
    }
    if file.path != KERNEL_MANIFEST {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    let mut in_normal_section = false;
    for (index, raw_line) in file.text.lines().enumerate() {
        let line = raw_line
            .split(TOML_COMMENT)
            .next()
            .unwrap_or_default()
            .trim();
        if let Some(header) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
            .map(str::trim)
        {
            in_normal_section = is_normal_section(header);
            if let Some(name) = normal_dependency_table(header) {
                findings.extend(dependency_finding(file, name, index));
            }
            continue;
        }
        if !in_normal_section {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            findings.extend(dependency_finding(file, unquote(key.trim()), index));
        }
    }
    findings
}

fn no_std_finding(file: &super::SourceFile) -> Option<super::Finding> {
    let declared = file
        .text
        .lines()
        .any(|line| line.trim() == NO_STD_ATTRIBUTE);
    (!declared).then(|| {
        super::finding(
            super::Rule::KernelDependency,
            &file.path,
            None,
            format!("`seaglass-kernel` must declare `{NO_STD_ATTRIBUTE}`"),
        )
    })
}

fn dependency_finding(
    file: &super::SourceFile,
    name: &str,
    index: usize,
) -> Option<super::Finding> {
    (!ALLOWED_DEPENDENCIES.contains(&name)).then(|| {
        super::finding(
            super::Rule::KernelDependency,
            &file.path,
            Some(super::line_number(index)),
            format!(
                "`seaglass-kernel` normal dependency `{name}` is outside the reviewed `libm`/`serde` set; callers supply time, identifiers and randomness"
            ),
        )
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn is_normal_section(header: &str) -> bool {
    header == NORMAL_SECTION || header.ends_with(NORMAL_SECTION_SUFFIX)
}

/// Crate name of a `[dependencies.<name>]` or `[target.<cfg>.dependencies.<name>]` table.
fn normal_dependency_table(header: &str) -> Option<&str> {
    let (section, name) = header.rsplit_once('.')?;
    is_normal_section(section.trim()).then(|| unquote(name.trim()))
}

fn unquote(key: &str) -> &str {
    key.trim_matches('"')
}
