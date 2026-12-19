const COMPONENTS_DIR: &str = "seaglass-web/src/components";
const ZONE_LAYOUT_FILES: &[&str] = &[
    "seaglass-ui/src/layout/zones.rs",
    "seaglass-ui/src/layout/zones/renderers.rs",
];
const PRODUCTION_SHELL_HELPERS: &[&str] = &[
    "seaglass-web/src/main.rs",
    "seaglass-web/src/services/clipboard_service.rs",
];
const MAX_FINDINGS_PER_CHECK: usize = 10;
const FIRST_LINE_NUMBER: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line_number: usize,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub description: &'static str,
    pub findings: Vec<Finding>,
}

impl Check {
    pub fn is_success(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.checks.iter().all(Check::is_success)
    }

    pub fn failed_checks(&self) -> u64 {
        len_to_count(
            self.checks
                .iter()
                .filter(|check| !check.is_success())
                .count(),
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read directory {path}: {source}")]
    ReadDir {
        path: String,
        source: std::io::Error,
    },
    #[error("line number overflow while scanning {path}")]
    LineNumberOverflow { path: String },
    #[error("could not read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("no Rust files under {path}, so its pattern checks would pass vacuously")]
    NoComponentFiles { path: String },
}

pub type Result<T> = std::result::Result<T, Error>;

struct PatternCheckSpec {
    name: &'static str,
    description: &'static str,
    patterns: &'static [&'static str],
}

const PATTERN_CHECKS: &[PatternCheckSpec] = &[
    PatternCheckSpec {
        name: "Check 1: Platform I/O (web_sys, wasm_bindgen, js_sys)",
        description: "Platform I/O found in components",
        patterns: &["web_sys::", "wasm_bindgen", "js_sys::"],
    },
    PatternCheckSpec {
        name: "Check 2: Serialization (serde_json)",
        description: "Serialization found in components",
        patterns: &["serde_json"],
    },
    PatternCheckSpec {
        name: "Check 3: Console logging (web_sys::console)",
        description: "Direct console logging in components (use tracing::)",
        patterns: &["console::log", "console::warn"],
    },
    PatternCheckSpec {
        name: "Check 4: spawn_local (use dioxus::prelude::spawn instead)",
        description: "spawn_local found in components",
        patterns: &["spawn_local"],
    },
    PatternCheckSpec {
        name: "Check 5: Backend coupling (seaglass_core)",
        description:
            "seaglass_core imports in components (use viewmodel re-exports or service facades)",
        patterns: &["use seaglass_core::"],
    },
    PatternCheckSpec {
        name: "Check 6: Backend coupling (seaglass_pipeline)",
        description: "seaglass_pipeline imports in components (use viewmodel re-exports)",
        patterns: &["use seaglass_pipeline::"],
    },
    PatternCheckSpec {
        name: "Check 7: Backend coupling (seaglass_transformations)",
        description: "seaglass_transformations imports in components (use viewmodel re-exports)",
        patterns: &["use seaglass_transformations::"],
    },
    PatternCheckSpec {
        name: "Check 8: Backend coupling (seaglass_sql function calls)",
        description: "seaglass_sql imports in components (use sql_service facade)",
        patterns: &["use seaglass_sql::"],
    },
    PatternCheckSpec {
        name: "Check 9: Direct download service (FileDownloadService)",
        description: "Direct download service in components (use download_facade)",
        patterns: &["FileDownloadService", "trigger_browser_download"],
    },
    PatternCheckSpec {
        name: "Check 10: Timer platform I/O (gloo_timers)",
        description: "gloo_timers found in components (use debounce_service)",
        patterns: &["gloo_timers::"],
    },
    PatternCheckSpec {
        name: "Check 14: Nickel templates behind web adapter",
        description: "Direct Nickel template imports in components (use template_service)",
        patterns: &["seaglass_config_nickel::templates"],
    },
];

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    rules::run(repo_root)
}

fn len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    }
}

#[path = "purity/rules.rs"]
mod rules;

#[cfg(test)]
#[path = "purity/tests.rs"]
mod tests;
