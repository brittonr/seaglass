use super::*;

pub(super) fn run(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!PATTERN_CHECKS.is_empty());

    let component_files = collect_rust_files(&repo_root.join(COMPONENTS_DIR))?;
    // Every pattern check passes when the file list is empty, so a moved directory must fail
    // the rail instead of turning ten checks green.
    if component_files.is_empty() {
        return Err(Error::NoComponentFiles {
            path: COMPONENTS_DIR.to_string(),
        });
    }
    let mut checks = pattern_checks(repo_root, &component_files)?;
    checks.push(platform_cfg_check(repo_root, &component_files)?);
    checks.push(zone_translate_check(repo_root)?);
    checks.push(production_shell_eval_check(repo_root)?);

    Ok(Report { checks })
}

fn pattern_checks(
    repo_root: &std::path::Path,
    component_files: &[std::path::PathBuf],
) -> Result<Vec<Check>> {
    debug_assert!(!PATTERN_CHECKS.is_empty());
    debug_assert!(!COMPONENTS_DIR.is_empty());

    PATTERN_CHECKS
        .iter()
        .map(|spec| {
            pattern_check(PatternInput {
                repo_root,
                files: component_files,
                spec,
            })
        })
        .collect()
}

struct PatternInput<'a> {
    repo_root: &'a std::path::Path,
    files: &'a [std::path::PathBuf],
    spec: &'static PatternCheckSpec,
}

const FILE_WALK_CAPACITY: usize = 1024;
const FINDING_CAPACITY: usize = 64;

fn collect_rust_files(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    debug_assert!(!root.as_os_str().is_empty());
    debug_assert!(FILE_WALK_CAPACITY > 0);

    RustFileWalker::new(root).finish()
}

struct RustFileWalker {
    pending: Vec<std::path::PathBuf>,
    files: Vec<std::path::PathBuf>,
}

impl RustFileWalker {
    fn new(root: &std::path::Path) -> Self {
        debug_assert!(!root.as_os_str().is_empty());
        debug_assert!(FILE_WALK_CAPACITY > 0);

        let mut pending = Vec::with_capacity(FILE_WALK_CAPACITY);
        pending.push(root.to_path_buf());
        Self {
            pending,
            files: Vec::with_capacity(FILE_WALK_CAPACITY),
        }
    }

    fn finish(mut self) -> Result<Vec<std::path::PathBuf>> {
        debug_assert!(self.pending.len() <= self.pending.capacity());
        debug_assert!(self.files.len() <= self.files.capacity());

        while let Some(current) = self.pending.pop() {
            self.collect_dir(&current)?;
        }
        self.files.sort();
        Ok(self.files)
    }

    fn collect_dir(&mut self, root: &std::path::Path) -> Result<()> {
        debug_assert!(!root.as_os_str().is_empty());
        debug_assert!(self.files.len() <= self.files.capacity());

        let entries = std::fs::read_dir(root).map_err(|source| Error::ReadDir {
            path: root.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDir {
                path: root.display().to_string(),
                source,
            })?;
            self.collect_entry(entry)?;
        }
        Ok(())
    }

    fn collect_entry(&mut self, entry: std::fs::DirEntry) -> Result<()> {
        debug_assert!(self.pending.len() <= self.pending.capacity());
        debug_assert!(self.files.len() <= self.files.capacity());

        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| Error::ReadDir {
            path: path.display().to_string(),
            source,
        })?;
        if file_type.is_dir() {
            self.pending.push(path);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            self.files.push(path);
        }
        Ok(())
    }
}

fn pattern_check(input: PatternInput<'_>) -> Result<Check> {
    debug_assert!(!input.repo_root.as_os_str().is_empty());
    debug_assert!(!input.spec.name.is_empty());
    debug_assert!(!input.spec.patterns.is_empty());

    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for file in input.files {
        let content = read_to_string(file)?;
        let mut test_module = TestModuleSkipper::default();
        for (line_index, line) in content.lines().enumerate() {
            if test_module.should_skip_line(line) || is_comment_line(line) {
                continue;
            }
            if input
                .spec
                .patterns
                .iter()
                .any(|pattern| line.contains(pattern))
            {
                let line_number = source_line_number(file, line_index)?;
                findings.push(finding(input.repo_root, file, line_number, line));
            }
        }
    }

    Ok(Check {
        name: input.spec.name,
        description: input.spec.description,
        findings: bounded_findings(findings),
    })
}

fn platform_cfg_check(repo_root: &std::path::Path, files: &[std::path::PathBuf]) -> Result<Check> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!files.is_empty());

    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for file in files {
        let content = read_to_string(file)?;
        if !content.contains("#[cfg(target_arch") {
            continue;
        }
        if content
            .lines()
            .any(|line| line.contains("AIDEV-NOTE") && line.contains("legitimate"))
        {
            continue;
        }
        for (line_index, line) in content.lines().enumerate() {
            if line.contains("#[cfg(target_arch") {
                let line_number = source_line_number(file, line_index)?;
                findings.push(finding(repo_root, file, line_number, line));
            }
        }
    }

    Ok(Check {
        name: "Check 11: Platform conditionals (#[cfg(target_arch)])",
        description: "Platform conditionals found without justification",
        findings: bounded_findings(findings),
    })
}

fn zone_translate_check(repo_root: &std::path::Path) -> Result<Check> {
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for path in ZONE_LAYOUT_FILES {
        let file = repo_root.join(path);
        let content = read_to_string(&file)?;
        for (line_index, line) in content.lines().enumerate() {
            if is_forbidden_zone_translate_line(line) {
                let line_number = source_line_number(&file, line_index)?;
                findings.push(finding(repo_root, &file, line_number, line));
            }
        }
    }

    Ok(Check {
        name: "Check 12: No transform:translate in zone positioning",
        description: "Zone layout renderers must not use transform:translate for positioning",
        findings: bounded_findings(findings),
    })
}

fn is_forbidden_zone_translate_line(line: &str) -> bool {
    if !line.contains("transform") {
        return false;
    }
    if !line.contains("translate") {
        return false;
    }
    if line.contains("///") {
        return false;
    }
    if line.contains("assert") {
        return false;
    }
    true
}

fn production_shell_eval_check(repo_root: &std::path::Path) -> Result<Check> {
    let mut findings = Vec::with_capacity(FINDING_CAPACITY);
    for relative in PRODUCTION_SHELL_HELPERS {
        let file = repo_root.join(relative);
        let content = read_to_string(&file)?;
        for (line_index, line) in content.lines().enumerate() {
            if line.contains("js_sys::eval") {
                let line_number = source_line_number(&file, line_index)?;
                findings.push(finding(repo_root, &file, line_number, line));
            }
        }
    }

    Ok(Check {
        name: "Check 13: No js_sys::eval in production shell helpers",
        description: "Dynamic JavaScript evaluation found in production shell helpers",
        findings: bounded_findings(findings),
    })
}

fn read_to_string(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

fn source_line_number(path: &std::path::Path, line_index: usize) -> Result<usize> {
    line_index
        .checked_add(FIRST_LINE_NUMBER)
        .ok_or_else(|| Error::LineNumberOverflow {
            path: path.display().to_string(),
        })
}

fn finding(
    repo_root: &std::path::Path,
    path: &std::path::Path,
    line_number: usize,
    line: &str,
) -> Finding {
    Finding {
        path: crate::paths::normalize_relative_path(repo_root, path),
        line_number,
        line: line.trim().to_string(),
    }
}

#[derive(Debug, Default)]
struct TestModuleSkipper {
    pending_cfg_test: bool,
    in_test_module: bool,
    brace_depth: i64,
}

impl TestModuleSkipper {
    fn should_skip_line(&mut self, line: &str) -> bool {
        if self.in_test_module {
            self.update_test_module_depth(line);
            return true;
        }

        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            self.pending_cfg_test = true;
            return true;
        }

        if self.pending_cfg_test && trimmed.starts_with("mod tests") {
            self.pending_cfg_test = false;
            self.in_test_module = true;
            self.brace_depth = brace_delta(line);
            if self.brace_depth <= 0 {
                self.in_test_module = false;
            }
            return true;
        }

        if !trimmed.is_empty() {
            self.pending_cfg_test = false;
        }
        false
    }

    fn update_test_module_depth(&mut self, line: &str) {
        self.brace_depth += brace_delta(line);
        if self.brace_depth <= 0 {
            self.in_test_module = false;
            self.brace_depth = 0;
        }
    }
}

fn brace_delta(line: &str) -> i64 {
    line.chars().fold(0, |depth, character| match character {
        '{' => depth + 1,
        '}' => depth - 1,
        _ => depth,
    })
}

fn is_comment_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("//") || trimmed.starts_with("//!")
}

fn bounded_findings(findings: Vec<Finding>) -> Vec<Finding> {
    findings.into_iter().take(MAX_FINDINGS_PER_CHECK).collect()
}
