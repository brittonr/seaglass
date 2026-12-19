//! The R1-R7 agent-text rules.

const INSTRUCTION_FILE_NAMES: &[&str] = &["AGENTS.md", "CLAUDE.md", "GEMINI.md", ".cursorrules"];
const INSTRUCTION_DIRECTORY: &str = ".cursor/rules/";
const COPILOT_INSTRUCTIONS: &str = ".github/copilot-instructions.md";
const CLAUDE_IMPORT: &str = "@AGENTS.md";
const LINK_SKIPPED_PREFIX: &str = ".cairn/archive/";
const LINK_SKIPPED_SEGMENT: &str = "evidence";
const EXTERNAL_LINK_PREFIXES: &[&str] = &["http://", "https://", "mailto:", "#"];
const URL_SCHEME_SEPARATOR: &str = "://";
const FRONTMATTER_FENCE: &str = "---";
const NAME_KEY: &str = "name:";
const DESCRIPTION_KEY: &str = "description:";
const BLOCK_SCALAR_INDICATORS: &[&str] = &[">", "|", ">-", "|-", ">+", "|+"];
const PARENT_SEGMENT: &str = "..";
const CURRENT_SEGMENT: &str = ".";
const CHANGELOG: &str = "CHANGELOG.md";
/// Upstream copies and Cairn templates, whose paths name other trees or placeholders.
const DOC_PATH_SKIPPED_PREFIXES: &[&str] = &["patches/", "vendor/", ".cairn/schemas/"];

pub(super) fn is_link_checked_markdown(path: &str) -> bool {
    let in_evidence = path
        .split('/')
        .any(|segment| segment == LINK_SKIPPED_SEGMENT);
    path.ends_with(super::MARKDOWN_EXTENSION)
        && !path.starts_with(LINK_SKIPPED_PREFIX)
        && !in_evidence
}

/// R1: byte budgets for root `AGENTS.md` and skill files.
pub(super) fn size(file: &super::TextFile) -> Option<super::Finding> {
    let budget = if file.path == super::ROOT_AGENTS {
        super::AGENTS_MD_MAX_BYTES
    } else if super::is_skill_file(&file.path) {
        super::SKILL_MD_MAX_BYTES
    } else {
        return None;
    };
    let bytes = file.text.len();
    (bytes > budget).then(|| {
        super::finding(
            super::Rule::Size,
            &file.path,
            None,
            format!("{bytes} bytes exceeds the {budget}-byte budget; move detail into skills, code, or tests"),
        )
    })
}

/// R2: root `AGENTS.md` is the only instruction file; root `CLAUDE.md` only imports it.
pub(super) fn single_source(
    tree: &super::path_refs::TrackedTree,
    instruction_files: &[super::TextFile],
) -> Vec<super::Finding> {
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for path in &tree.files {
        if path == super::ROOT_AGENTS || path == super::ROOT_CLAUDE {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or_default();
        let instruction = INSTRUCTION_FILE_NAMES.contains(&name)
            || path.starts_with(INSTRUCTION_DIRECTORY)
            || path.contains(&format!("/{INSTRUCTION_DIRECTORY}"))
            || path == COPILOT_INSTRUCTIONS;
        if instruction {
            findings.push(super::finding(
                super::Rule::SingleSource,
                path,
                None,
                "agent instruction file outside root AGENTS.md; fold it into AGENTS.md or a skill",
            ));
        }
    }
    let claude = instruction_files
        .iter()
        .find(|file| file.path == super::ROOT_CLAUDE);
    if let Some(claude) = claude {
        if claude.text.strip_suffix('\n').unwrap_or(&claude.text) != CLAUDE_IMPORT {
            findings.push(super::finding(
                super::Rule::SingleSource,
                super::ROOT_CLAUDE,
                None,
                format!("root CLAUDE.md must contain exactly `{CLAUDE_IMPORT}`"),
            ));
        }
    }
    findings
}

/// R3: backticked repo paths in instruction files resolve.
pub(super) fn path_references(
    file: &super::TextFile,
    tree: &super::path_refs::TrackedTree,
) -> Vec<super::Finding> {
    if file.path == super::ROOT_CLAUDE {
        return Vec::new();
    }
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for line in super::markdown::prose_lines(&file.text) {
        for span in super::markdown::code_spans(line.text) {
            for pattern in super::path_refs::path_patterns(span, tree) {
                if !super::path_refs::pattern_resolves(&pattern, tree) {
                    findings.push(super::finding(
                        super::Rule::PathReference,
                        &file.path,
                        Some(line.number),
                        format!("`{pattern}` does not name a tracked path"),
                    ));
                }
            }
        }
    }
    findings
}

/// R7: anchored backticked paths in other Markdown resolve from the repository root or from the
/// file's directory. Bare names and paths whose first segment names nothing in the repository
/// are examples, not references, and are skipped.
pub(super) fn doc_paths(
    file: &super::TextFile,
    tree: &super::path_refs::TrackedTree,
) -> Vec<super::Finding> {
    if super::is_checked_instruction_file(&file.path)
        || file.path == CHANGELOG
        || DOC_PATH_SKIPPED_PREFIXES
            .iter()
            .any(|prefix| file.path.starts_with(prefix))
    {
        return Vec::new();
    }
    let directory = file
        .path
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory);
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for line in super::markdown::prose_lines(&file.text) {
        for span in super::markdown::code_spans(line.text) {
            for pattern in super::path_refs::path_patterns(span, tree) {
                if super::path_refs::is_anchored(&pattern, directory, tree)
                    && !super::path_refs::resolves_from(&pattern, directory, tree)
                {
                    findings.push(super::finding(
                        super::Rule::DocPath,
                        &file.path,
                        Some(line.number),
                        format!(
                            "`{pattern}` names no tracked path from the repository root or this file's directory"
                        ),
                    ));
                }
            }
        }
    }
    findings
}

/// R4: no `YYYY-MM-DD` dates in instruction files.
pub(super) fn dates(file: &super::TextFile) -> Vec<super::Finding> {
    file.text
        .lines()
        .enumerate()
        .filter(|(_, line)| super::markdown::contains_iso_date(line))
        .map(|(index, _)| {
            super::finding(
                super::Rule::Date,
                &file.path,
                Some(super::line_number(index)),
                "ISO date in agent instructions; dated status belongs in git history or evidence",
            )
        })
        .collect()
}

/// R5: each skill directory has `SKILL.md` frontmatter with its name and a description.
pub(super) fn skill_frontmatter(
    tree: &super::path_refs::TrackedTree,
    instruction_files: &[super::TextFile],
) -> Vec<super::Finding> {
    let skill_dirs: std::collections::BTreeSet<&str> = tree
        .files
        .iter()
        .filter_map(|path| path.strip_prefix(super::SKILLS_PREFIX))
        .filter_map(|rest| rest.split_once('/').map(|(name, _)| name))
        .collect();
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for name in skill_dirs {
        let path = format!("{}{name}/{}", super::SKILLS_PREFIX, super::SKILL_FILE_NAME);
        let problem = match instruction_files.iter().find(|file| file.path == path) {
            None => Some(format!("skill directory `{name}` has no tracked SKILL.md")),
            Some(file) => frontmatter_problem(&file.text, name),
        };
        if let Some(problem) = problem {
            findings.push(super::finding(
                super::Rule::SkillFrontmatter,
                &path,
                None,
                problem,
            ));
        }
    }
    findings
}

pub(super) fn frontmatter_problem(text: &str, expected_name: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(FRONTMATTER_FENCE) {
        return Some("SKILL.md must start with `---` YAML frontmatter".to_string());
    }
    let frontmatter: Vec<&str> = lines
        .by_ref()
        .take_while(|line| line.trim_end() != FRONTMATTER_FENCE)
        .collect();
    let name = top_level_value(&frontmatter, NAME_KEY).map(|(value, _)| unquote(value));
    if name != Some(expected_name) {
        return Some(format!(
            "frontmatter `name:` must equal the directory name `{expected_name}` (found {name:?})"
        ));
    }
    let described = top_level_value(&frontmatter, DESCRIPTION_KEY).is_some_and(|(value, index)| {
        let value = unquote(value);
        if BLOCK_SCALAR_INDICATORS.contains(&value) {
            return frontmatter
                .get(index.saturating_add(1)..)
                .and_then(|rest| rest.first())
                .is_some_and(|next| {
                    next.starts_with(char::is_whitespace) && !next.trim().is_empty()
                });
        }
        !value.is_empty()
    });
    (!described).then(|| "frontmatter needs a non-empty `description:`".to_string())
}

fn top_level_value<'a>(frontmatter: &[&'a str], key: &str) -> Option<(&'a str, usize)> {
    frontmatter
        .iter()
        .enumerate()
        .find_map(|(index, line)| line.strip_prefix(key).map(|value| (value.trim(), index)))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn unquote(value: &str) -> &str {
    value.trim_matches(|ch| ch == '"' || ch == '\'')
}

/// R6: relative Markdown links resolve against the linking file.
pub(super) fn links(
    file: &super::TextFile,
    tree: &super::path_refs::TrackedTree,
) -> Vec<super::Finding> {
    let mut findings = Vec::with_capacity(super::FINDING_CAPACITY);
    for line in super::markdown::prose_lines(&file.text) {
        let prose = super::markdown::without_code_spans(line.text);
        for target in super::markdown::link_targets(&prose) {
            let Some(resolved) = resolve_link(&file.path, &target) else {
                continue;
            };
            if !tree.resolves(&resolved) {
                findings.push(super::finding(
                    super::Rule::Link,
                    &file.path,
                    Some(line.number),
                    format!("link target `{target}` does not resolve (looked for `{resolved}`)"),
                ));
            }
        }
    }
    findings
}

/// Repo-relative path a link points at, or `None` for external links and pure anchors.
/// A link that climbs above the repository root resolves to `..` and so never exists.
pub(super) fn resolve_link(from: &str, target: &str) -> Option<String> {
    let external = EXTERNAL_LINK_PREFIXES
        .iter()
        .any(|prefix| target.starts_with(prefix));
    if external || target.contains(URL_SCHEME_SEPARATOR) {
        return None;
    }
    let path = target.split(['#', '?']).next().unwrap_or_default();
    if path.is_empty() {
        return None;
    }
    let base = match path.strip_prefix('/') {
        Some(_) => "",
        None => from
            .rsplit_once('/')
            .map(|(dir, _)| dir)
            .unwrap_or_default(),
    };
    let mut segments: Vec<&str> = base
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    for segment in path.split('/') {
        match segment {
            "" | CURRENT_SEGMENT => {}
            PARENT_SEGMENT => {
                if segments.pop().is_none() {
                    return Some(PARENT_SEGMENT.to_string());
                }
            }
            other => segments.push(other),
        }
    }
    let joined = segments.join("/");
    (!joined.is_empty()).then_some(joined)
}
