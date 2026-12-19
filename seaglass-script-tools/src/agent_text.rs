//! `check-agent-text`: keeps agent instruction text small, single-sourced, and true.
//!
//! - R1 size: root `AGENTS.md` and each skill's `SKILL.md` stay under a byte budget.
//! - R2 single source: no other instruction files; root `CLAUDE.md` only imports `AGENTS.md`.
//! - R3 paths: backticked repo paths in `AGENTS.md`/`SKILL.md` exist (globs match something).
//! - R4 no dates: dated status belongs in git history or evidence, not instructions.
//! - R5 skills: every `.agents/skills/<name>/` has `SKILL.md` frontmatter naming `<name>`
//!   with a non-empty description.
//! - R6 links: relative Markdown links in tracked `*.md` resolve.
//! - R7 doc paths: in other tracked Markdown, a backticked path anchored at a tracked top-level
//!   entry or at an entry beside the file resolves from the root or from that file's directory.

/// Two blinded ablations (`evidence/agent-text-ablation/`) found that no root instruction text
/// changed outcomes: domain and process sections and skills did not beat a two-line header, and
/// the header did not beat no text at all. New rules belong in checks, tests or code comments;
/// root text that comes back must stay under this budget.
pub const AGENTS_MD_MAX_BYTES: usize = 1024;
pub const SKILL_MD_MAX_BYTES: usize = 8192;

const ROOT_AGENTS: &str = "AGENTS.md";
const ROOT_CLAUDE: &str = "CLAUDE.md";
const SKILLS_PREFIX: &str = ".agents/skills/";
const SKILL_FILE_NAME: &str = "SKILL.md";
const MARKDOWN_EXTENSION: &str = ".md";
const FIRST_LINE_NUMBER: usize = 1;
const FINDING_CAPACITY: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    Size,
    SingleSource,
    PathReference,
    Date,
    SkillFrontmatter,
    Link,
    DocPath,
}

impl Rule {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every rule needs its own report label; a fallback arm would let a new rule ship unlabeled"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Size => "R1 size",
            Self::SingleSource => "R2 single-source",
            Self::PathReference => "R3 path",
            Self::Date => "R4 date",
            Self::SkillFrontmatter => "R5 skill",
            Self::Link => "R6 link",
            Self::DocPath => "R7 doc path",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: Rule,
    pub path: String,
    pub line: Option<usize>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub instruction_file_count: usize,
    pub markdown_file_count: usize,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    ListFiles(#[from] crate::paths::TrackedFilesError),
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// A tracked text file that exists in the working tree.
struct TextFile {
    path: String,
    text: String,
}

/// Run every rule against the git-tracked files of `repo_root`.
pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    assert!(!repo_root.as_os_str().is_empty());
    let tree = path_refs::TrackedTree::new(crate::paths::tracked_files(repo_root)?);
    let instruction_files = read_files(repo_root, &tree, is_checked_instruction_file)?;
    let markdown_files = read_files(repo_root, &tree, rules::is_link_checked_markdown)?;

    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    findings.extend(rules::single_source(&tree, &instruction_files));
    findings.extend(rules::skill_frontmatter(&tree, &instruction_files));
    for file in &instruction_files {
        findings.extend(rules::size(file));
        findings.extend(rules::path_references(file, &tree));
        findings.extend(rules::dates(file));
    }
    for file in &markdown_files {
        findings.extend(rules::links(file, &tree));
        findings.extend(rules::doc_paths(file, &tree));
    }
    findings.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.rule.cmp(&right.rule))
    });
    Ok(Report {
        findings,
        instruction_file_count: instruction_files.len(),
        markdown_file_count: markdown_files.len(),
    })
}

pub fn render_finding(finding: &Finding) -> String {
    let line = finding
        .line
        .map(|line| format!(":{line}"))
        .unwrap_or_default();
    format!(
        "{}{} [{}]: {}",
        finding.path,
        line,
        finding.rule.label(),
        finding.text
    )
}

/// Root `AGENTS.md`, root `CLAUDE.md`, and every skill `SKILL.md`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn is_checked_instruction_file(path: &str) -> bool {
    path == ROOT_AGENTS || path == ROOT_CLAUDE || is_skill_file(path)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn is_skill_file(path: &str) -> bool {
    path.strip_prefix(SKILLS_PREFIX)
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, file)| file == SKILL_FILE_NAME)
}

fn read_files(
    repo_root: &std::path::Path,
    tree: &path_refs::TrackedTree,
    selected: fn(&str) -> bool,
) -> Result<Vec<TextFile>> {
    let mut files = Vec::with_capacity(FINDING_CAPACITY);
    for path in tree.files.iter().filter(|path| selected(path)) {
        let absolute = repo_root.join(path);
        if !absolute.is_file() {
            continue;
        }
        let text = std::fs::read_to_string(&absolute).map_err(|source| Error::ReadFile {
            path: path.clone(),
            source,
        })?;
        files.push(TextFile {
            path: path.clone(),
            text,
        });
    }
    Ok(files)
}

fn line_number(index: usize) -> usize {
    index.saturating_add(FIRST_LINE_NUMBER)
}

fn finding(rule: Rule, path: &str, line: Option<usize>, text: impl Into<String>) -> Finding {
    Finding {
        rule,
        path: path.to_string(),
        line,
        text: text.into(),
    }
}

#[path = "agent_text/markdown.rs"]
mod markdown;
#[path = "agent_text/path_refs.rs"]
mod path_refs;
#[path = "agent_text/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "agent_text/tests.rs"]
mod tests;
