//! Classify backticked tokens as repo-relative path references and resolve them.

const KNOWN_EXTENSIONS: &[&str] = &[
    ".rs", ".md", ".ncl", ".sh", ".toml", ".nix", ".json", ".yaml", ".yml", ".py", ".txt", ".lock",
    ".css", ".js", ".ts", ".html", ".sql", ".csv", ".tsv", ".sg", ".lua",
];
const NON_PATH_MARKERS: &[&str] = &["::", "<", ">", "$", "=", "(", "\"", "'", "@", "|"];
const GLOB_CHARS: &[char] = &['*', '?', '['];
const CURRENT_DIR_PREFIX: &str = "./";
const PATH_SEPARATOR: char = '/';
const LOCATION_SEPARATOR: char = ':';
const BRACE_OPEN: char = '{';
const BRACE_CLOSE: char = '}';
const BRACE_SEPARATOR: char = ',';

/// The tracked file set of a repository and the directories it implies.
pub(super) struct TrackedTree {
    pub(super) files: std::collections::BTreeSet<String>,
    pub(super) directories: std::collections::BTreeSet<String>,
    pub(super) top_level: std::collections::BTreeSet<String>,
    pub(super) basenames: std::collections::BTreeSet<String>,
}

impl TrackedTree {
    pub(super) fn new(files: Vec<String>) -> Self {
        let mut directories = std::collections::BTreeSet::new();
        let mut top_level = std::collections::BTreeSet::new();
        let mut basenames = std::collections::BTreeSet::new();
        for file in &files {
            let mut segments = file.split(PATH_SEPARATOR);
            if let Some(first) = segments.next() {
                top_level.insert(first.to_string());
            }
            if let Some(name) = file.rsplit(PATH_SEPARATOR).next() {
                basenames.insert(name.to_string());
            }
            for (index, _) in file.match_indices(PATH_SEPARATOR) {
                directories.insert(file[..index].to_string());
            }
        }
        Self {
            files: files.into_iter().collect(),
            directories,
            top_level,
            basenames,
        }
    }

    /// True for a tracked file, a directory containing tracked files, or a glob matching one.
    pub(super) fn resolves(&self, path: &str) -> bool {
        let path = path.trim_end_matches(PATH_SEPARATOR);
        if path.contains(GLOB_CHARS) {
            return self
                .files
                .iter()
                .chain(self.directories.iter())
                .any(|candidate| glob_matches(path, candidate));
        }
        self.files.contains(path) || self.directories.contains(path)
    }
}

/// The repo-relative path patterns a backticked token refers to, or nothing when the token is
/// not a path reference. Brace groups expand (`a/{b,c}.rs` is two patterns); `:line` suffixes,
/// a leading `./`, and command arguments after the first word are dropped.
pub(super) fn path_patterns(token: &str, tree: &TrackedTree) -> Vec<String> {
    let first_word = token.split_whitespace().next().unwrap_or_default();
    let has_arguments = first_word.len() < token.trim().len();
    if has_arguments && !first_word.contains(PATH_SEPARATOR) {
        return Vec::new();
    }
    let candidate = strip_location(first_word.trim_start_matches(CURRENT_DIR_PREFIX));
    if candidate.is_empty()
        || NON_PATH_MARKERS
            .iter()
            .any(|marker| candidate.contains(marker))
    {
        return Vec::new();
    }
    expand_braces(candidate)
        .into_iter()
        .filter(|pattern| looks_like_repo_path(pattern, tree))
        .collect()
}

/// True when the pattern names something in the tree: a tracked path, a glob match, or, for a
/// bare file name, any tracked file with that name.
pub(super) fn pattern_resolves(pattern: &str, tree: &TrackedTree) -> bool {
    if pattern.contains(PATH_SEPARATOR) {
        return tree.resolves(pattern);
    }
    tree.resolves(pattern) || tree.basenames.contains(pattern)
}

/// True when the pattern's first segment is a tracked top-level entry or an entry in
/// `directory`, so the pattern points into this repository rather than at an example path.
/// A leading `/` marks an absolute or URL path, which is never a repository reference.
pub(super) fn is_anchored(pattern: &str, directory: &str, tree: &TrackedTree) -> bool {
    let Some((first, _)) = pattern.split_once(PATH_SEPARATOR) else {
        return false;
    };
    if first.is_empty() {
        return false;
    }
    tree.top_level.contains(first)
        || (!directory.is_empty() && tree.resolves(&format!("{directory}/{first}")))
}

/// True when the pattern resolves from the repository root or from `directory`.
pub(super) fn resolves_from(pattern: &str, directory: &str, tree: &TrackedTree) -> bool {
    tree.resolves(pattern)
        || (!directory.is_empty() && tree.resolves(&format!("{directory}/{pattern}")))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn looks_like_repo_path(pattern: &str, tree: &TrackedTree) -> bool {
    let first = pattern.split(PATH_SEPARATOR).next().unwrap_or_default();
    let known_extension = KNOWN_EXTENSIONS
        .iter()
        .any(|extension| pattern.ends_with(extension) && pattern.len() > extension.len());
    tree.top_level.contains(first) || known_extension
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn strip_location(token: &str) -> &str {
    match token.split_once(LOCATION_SEPARATOR) {
        Some((path, location))
            if location
                .chars()
                .all(|ch| ch.is_ascii_digit() || ch == '-' || ch == ',') =>
        {
            path
        }
        Some(_) | None => token,
    }
}

/// Expands every `{a,b}` group (no nesting) into the cartesian set of alternatives.
pub(super) fn expand_braces(token: &str) -> Vec<String> {
    let mut expanded = vec![String::new()];
    let mut rest = token;
    while let Some(open) = rest.find(BRACE_OPEN) {
        let Some(close) = rest[open..].find(BRACE_CLOSE) else {
            break;
        };
        let close = open.saturating_add(close);
        let literal = &rest[..open];
        let alternatives: Vec<&str> = rest[open.saturating_add(1)..close]
            .split(BRACE_SEPARATOR)
            .collect();
        expanded = expanded
            .iter()
            .flat_map(|prefix| {
                alternatives
                    .iter()
                    .map(move |alternative| format!("{prefix}{literal}{alternative}"))
            })
            .collect();
        rest = &rest[close.saturating_add(1)..];
    }
    expanded
        .into_iter()
        .map(|prefix| format!("{prefix}{rest}"))
        .collect()
}

/// Glob match where `*` and `?` may cross `/` (lenient: the rule only asks for one match).
pub(super) fn glob_matches(pattern: &str, candidate: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let candidate: Vec<char> = candidate.chars().collect();
    let (mut p, mut c) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while c < candidate.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, c));
                p = p.saturating_add(1);
            }
            Some(&expected) if expected == '?' || expected == candidate[c] => {
                p = p.saturating_add(1);
                c = c.saturating_add(1);
            }
            Some(_) | None => match star {
                Some((star_p, star_c)) => {
                    p = star_p.saturating_add(1);
                    c = star_c.saturating_add(1);
                    star = Some((star_p, c));
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|ch| *ch == '*')
}
