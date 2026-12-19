use super::*;

const CLEAN_AGENTS: &str = "# Agent Notes\n\nRun `scripts/check.sh --report` and read `docs/guide.md`, `src/{lib,main}.rs`, and `docs/*.md`.\nA bare `lib.rs` name resolves anywhere; `seaglass::Pipeline::new()` is not a path.\n\n```sh\ncat missing/file.rs\n```\n";
const CLEAN_SKILL: &str =
    "---\nname: demo\ndescription: >\n  Demo skill for tests.\n---\n\nSee `docs/guide.md`.\n";
const CLEAN_GUIDE: &str = "# Guide\n\nBack to [agents](../AGENTS.md#top), [web](https://example.com), and [anchor](#x).\nCode `[not](a/link)` is skipped.\n";

fn fixture(files: &[(&str, &str)]) -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    for (path, content) in files {
        let absolute = temp.path().join(path);
        let parent = absolute.parent().expect("fixture parent");
        std::fs::create_dir_all(parent).expect("fixture dir");
        std::fs::write(&absolute, content).expect("fixture file");
    }
    git(temp.path(), &["init", "-q"]);
    git(temp.path(), &["add", "-A"]);
    temp
}

fn git(root: &std::path::Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

fn clean_files() -> Vec<(&'static str, String)> {
    vec![
        ("AGENTS.md", CLEAN_AGENTS.to_string()),
        ("CLAUDE.md", "@AGENTS.md\n".to_string()),
        (".agents/skills/demo/SKILL.md", CLEAN_SKILL.to_string()),
        ("docs/guide.md", CLEAN_GUIDE.to_string()),
        ("scripts/check.sh", "#!/bin/sh\n".to_string()),
        ("src/lib.rs", String::new()),
        ("src/main.rs", String::new()),
    ]
}

fn report_with(overrides: &[(&'static str, &str)]) -> Report {
    let mut files = clean_files();
    for (path, content) in overrides {
        files.retain(|(existing, _)| existing != path);
        files.push((path, (*content).to_string()));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, content)| (*path, content.as_str()))
        .collect();
    let temp = fixture(&borrowed);
    check(temp.path()).expect("agent text check")
}

fn rules(report: &Report) -> Vec<(Rule, String, Option<usize>)> {
    report
        .findings
        .iter()
        .map(|finding| (finding.rule, finding.path.clone(), finding.line))
        .collect()
}

#[test]
fn clean_repository_passes() {
    let report = report_with(&[]);

    assert!(report.is_success(), "{:?}", report.findings);
    assert_eq!(report.instruction_file_count, 3);
    assert_eq!(report.markdown_file_count, 4);
}

#[test]
fn r1_rejects_oversized_agents_and_skill_files() {
    let agents = "a".repeat(AGENTS_MD_MAX_BYTES.saturating_add(1));
    let skill = format!(
        "{CLEAN_SKILL}{}",
        "b".repeat(SKILL_MD_MAX_BYTES.saturating_add(1))
    );

    let report = report_with(&[
        ("AGENTS.md", &agents),
        (".agents/skills/demo/SKILL.md", &skill),
    ]);

    assert_eq!(
        rules(&report),
        vec![
            (Rule::Size, ".agents/skills/demo/SKILL.md".to_string(), None),
            (Rule::Size, "AGENTS.md".to_string(), None),
        ]
    );
}

#[test]
fn r1_accepts_files_at_budget() {
    let agents = "a".repeat(AGENTS_MD_MAX_BYTES);

    assert!(report_with(&[("AGENTS.md", &agents)]).is_success());
}

#[test]
fn r2_rejects_nested_and_foreign_instruction_files() {
    let report = report_with(&[
        ("crate/AGENTS.md", "# nested\n"),
        ("crate/CLAUDE.md", "@AGENTS.md\n"),
        (".cursor/rules/style.mdc", "rules\n"),
        (".github/copilot-instructions.md", "rules\n"),
        ("GEMINI.md", "rules\n"),
    ]);

    let paths: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.rule == Rule::SingleSource)
        .map(|finding| finding.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            ".cursor/rules/style.mdc",
            ".github/copilot-instructions.md",
            "GEMINI.md",
            "crate/AGENTS.md",
            "crate/CLAUDE.md",
        ]
    );
}

#[test]
fn r2_rejects_root_claude_with_extra_content() {
    let report = report_with(&[("CLAUDE.md", "@AGENTS.md\nAlso do this.\n")]);

    assert_eq!(
        rules(&report),
        vec![(Rule::SingleSource, "CLAUDE.md".to_string(), None)]
    );
}

#[test]
fn r2_accepts_claude_import_without_trailing_newline() {
    assert!(report_with(&[("CLAUDE.md", "@AGENTS.md")]).is_success());
}

#[test]
fn r3_rejects_missing_paths_and_unmatched_globs() {
    let agents = "# Notes\n\nSee `docs/missing.md` and `src/{lib,gone}.rs`.\nAlso `docs/*.ncl` and `nowhere.rs:12`.\n";

    let report = report_with(&[("AGENTS.md", agents)]);

    let texts: Vec<_> = report
        .findings
        .iter()
        .map(|finding| (finding.rule, finding.line, finding.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        vec![
            (
                Rule::PathReference,
                Some(3),
                "`docs/missing.md` does not name a tracked path"
            ),
            (
                Rule::PathReference,
                Some(3),
                "`src/gone.rs` does not name a tracked path"
            ),
            (
                Rule::PathReference,
                Some(4),
                "`docs/*.ncl` does not name a tracked path"
            ),
            (
                Rule::PathReference,
                Some(4),
                "`nowhere.rs` does not name a tracked path"
            ),
        ]
    );
}

#[test]
fn r3_checks_skill_files_too() {
    let skill = format!("{CLEAN_SKILL}Run `scripts/gone.sh`.\n");

    let report = report_with(&[(".agents/skills/demo/SKILL.md", &skill)]);

    assert_eq!(
        rules(&report),
        vec![(
            Rule::PathReference,
            ".agents/skills/demo/SKILL.md".to_string(),
            Some(8)
        )]
    );
}

#[test]
fn r4_rejects_iso_dates() {
    let agents = format!("{CLEAN_AGENTS}Measured on 2026-11-02.\n");

    let report = report_with(&[("AGENTS.md", &agents)]);

    assert_eq!(
        rules(&report),
        vec![(Rule::Date, "AGENTS.md".to_string(), Some(9))]
    );
}

#[test]
fn r4_accepts_version_numbers() {
    assert!(!markdown::contains_iso_date(
        "Polars `=0.55.2` and sha2 0.11.0-rc.5"
    ));
    assert!(markdown::contains_iso_date("(2026-04-17)"));
}

#[test]
fn r5_rejects_skill_without_matching_frontmatter() {
    let report = report_with(&[
        (
            ".agents/skills/demo/SKILL.md",
            "---\nname: other\ndescription: x\n---\n",
        ),
        (".agents/skills/bare/notes.txt", "notes\n"),
        (
            ".agents/skills/quiet/SKILL.md",
            "---\nname: quiet\ndescription:\n---\n",
        ),
    ]);

    let paths: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.rule == Rule::SkillFrontmatter)
        .map(|finding| finding.path.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            ".agents/skills/bare/SKILL.md",
            ".agents/skills/demo/SKILL.md",
            ".agents/skills/quiet/SKILL.md",
        ]
    );
}

#[test]
fn r5_accepts_quoted_name_and_inline_description() {
    assert_eq!(
        rules::frontmatter_problem("---\nname: \"demo\"\ndescription: Use it.\n---\n", "demo"),
        None
    );
    assert!(rules::frontmatter_problem("# no frontmatter\n", "demo").is_some());
}

#[test]
fn r6_rejects_dangling_relative_links() {
    let guide = "# Guide\n\n[gone](missing.md) and [up](../../outside.md) and [dir](../src/).\n";

    let report = report_with(&[("docs/guide.md", guide)]);

    let targets: Vec<_> = report
        .findings
        .iter()
        .map(|finding| (finding.rule, finding.text.as_str()))
        .collect();
    assert_eq!(
        targets,
        vec![
            (
                Rule::Link,
                "link target `missing.md` does not resolve (looked for `docs/missing.md`)"
            ),
            (
                Rule::Link,
                "link target `../../outside.md` does not resolve (looked for `..`)"
            ),
        ]
    );
}

#[test]
fn r6_skips_archive_and_evidence_markdown() {
    let dangling = "[gone](missing.md)\n";

    let report = report_with(&[
        (".cairn/archive/2026-01-01-x/tasks.md", dangling),
        ("evidence/run/notes.md", dangling),
        (".cairn/changes/x/evidence/log.md", dangling),
    ]);

    assert!(report.is_success(), "{:?}", report.findings);
}

#[test]
fn path_patterns_ignore_non_paths() {
    let tree = path_refs::TrackedTree::new(vec!["docs/a.md".to_string()]);

    assert!(path_refs::path_patterns("cargo test -p x", &tree).is_empty());
    assert!(path_refs::path_patterns("Node.last_run", &tree).is_empty());
    assert!(path_refs::path_patterns(".agents/skills/<name>/SKILL.md", &tree).is_empty());
    assert_eq!(
        path_refs::path_patterns("./docs/a.md:3-9", &tree),
        vec!["docs/a.md".to_string()]
    );
    assert_eq!(
        path_refs::expand_braces("a/{b,c}/{d,e}.rs"),
        vec!["a/b/d.rs", "a/b/e.rs", "a/c/d.rs", "a/c/e.rs"]
    );
    assert!(path_refs::glob_matches(
        "docs/*-guide.md",
        "docs/web-guide.md"
    ));
    assert!(!path_refs::glob_matches("docs/*.ncl", "docs/a.md"));
}

#[test]
fn render_finding_matches_report_format() {
    let rendered = render_finding(&finding(Rule::Link, "a.md", Some(2), "text"));

    assert_eq!(rendered, "a.md:2 [R6 link]: text");
}

#[test]
fn r7_reports_anchored_doc_paths_that_do_not_resolve() {
    let report = report_with(&[(
        "docs/guide.md",
        "# Guide\n\nSee `src/missing.rs`, `src/lib.rs`, `scripts/*.sh`, `data/input.csv` and the served `/wasm/app.js`.\n",
    )]);

    assert_eq!(
        rules(&report),
        vec![(Rule::DocPath, "docs/guide.md".to_string(), Some(3))]
    );
}

#[test]
fn r7_resolves_paths_from_the_doc_directory() {
    let report = report_with(&[
        (
            "examples/README.md",
            "Run `pipelines/demo.ncl`; results land in `out/report.json`.\n",
        ),
        ("examples/pipelines/demo.ncl", "{}\n"),
    ]);

    assert!(report.is_success(), "{:?}", report.findings);
}

#[test]
fn r7_skips_history_upstream_copies_and_templates() {
    let report = report_with(&[
        ("CHANGELOG.md", "- Removed `src/old.rs`.\n"),
        ("patches/demo/README.md", "See `src/upstream.rs`.\n"),
        (
            ".cairn/schemas/spec-driven/templates/specs.md",
            "- Verification: `src/{artifact}.rs`\n",
        ),
    ]);

    assert!(report.is_success(), "{:?}", report.findings);
}
