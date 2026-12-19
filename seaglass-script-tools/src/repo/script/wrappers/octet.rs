const JSON_FORMAT_ARG: &str = "--output-format";
const JSON_FORMAT_VALUE: &str = "json";
const LOCAL_TOOL: &str = "cargo-octet";
const NIX_TOOL: &str =
    "github:OnixResearch/octet/d87153a1bbfe4c3469b2dee6fb5512eafa812d88#cargo-octet";
const LOCAL_PATH_ENV: &str = "OCTET_PATH";
const RUSTFLAGS_ENV: &str = "RUSTFLAGS";
const CARGO_ENCODED_RUSTFLAGS_ENV: &str = "CARGO_ENCODED_RUSTFLAGS";
const CARGO_INCREMENTAL_ENV: &str = "CARGO_INCREMENTAL";
const CARGO_INCREMENTAL_OFF: &str = "0";
const DYLINT_CFG_RUSTFLAG: &str = "--cfg=dylint";
const DYLINT_CFG_TOKEN: &str = "dylint";
const ENCODED_RUSTFLAGS_SEPARATOR: char = '\u{1f}';
const CARGO_GIT_CHECKOUTS: &str = "/.cargo/git/checkouts/";
const CARGO_REGISTRY_SRC: &str = "/.cargo/registry/src/";
const NIX_STORE_PREFIX: &str = "/nix/store/";
const CURRENT_DIR_PREFIX: &str = "./";
const REPO_PATH_MARKER: &str = "/seaglass/";
const PATCHED_UPSTREAM_PREFIX: &str = "patches/";
const PATCHED_POLARS_PREFIX: &str = "patches/polars-";
const VENDOR_PREFIX: &str = "vendor/";
const RUST_LIBRARY_SOURCE: &str = "/lib/rustlib/src/rust/library/";
const GENERATED_PATH_SEGMENT: &str = "/generated/";
const GENERATED_ROOT_PREFIX: &str = "generated/";
const TESTS_PATH_SEGMENT: &str = "/tests/";
const TESTS_ROOT_PREFIX: &str = "tests/";
const TEST_SUPPORT_PREFIX: &str = "test-support/";
const PRODUCT_ROOT_PREFIXES: &[&str] = &[
    "seaglass-",
    "docking-layout/",
    "tiered-cache/",
    "scripts/",
    "cairn-policy/",
];

pub fn check_main() -> super::Result<()> {
    debug_assert!(!LOCAL_TOOL.is_empty());
    debug_assert!(!LOCAL_PATH_ENV.is_empty());

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--self-test") {
        println!("octet-check self-test ok");
        return Ok(());
    }
    if args
        .first()
        .is_some_and(|arg| arg == "-h" || arg == "--help")
    {
        println!(
            "Usage: scripts/octet-check.sh [scope args] [-- cargo-check args]\n\nWith no arguments, runs the canonical workspace/all-target default and all-feature Octet gates. Explicit arguments run one focused check. External dependency and sysroot findings do not change the product verdict. Set OCTET_PATH=/path/to/octet to use a local checkout when cargo-octet is unavailable."
        );
        return Ok(());
    }
    if has_explicit_format(&args) {
        return super::command_status(command(args)?);
    }
    if args.is_empty() {
        return run_canonical_plan();
    }
    run(args)
}

fn run_canonical_plan() -> super::Result<()> {
    let plan = crate::octet::policy::canonical_launch_plan();
    for launch in plan {
        println!("Octet deny-all feature set: {}", launch.name);
        run(launch.command_args())?;
    }
    Ok(())
}

fn run(args: Vec<String>) -> super::Result<()> {
    debug_assert!(!JSON_FORMAT_ARG.is_empty());
    debug_assert!(!JSON_FORMAT_VALUE.is_empty());

    let mut checked_args = vec![JSON_FORMAT_ARG.to_string(), JSON_FORMAT_VALUE.to_string()];
    checked_args.extend(args);
    let mut command = command(checked_args)?;
    let program = command.get_program().to_string_lossy().to_string();
    let output = command.output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let has_product_compile_diagnostic =
        !output.status.success() && stderr_has_product_diagnostic(&stderr);
    let findings = findings_without_external_sources(&String::from_utf8_lossy(&output.stdout));
    let ownership_summary = render_source_ownership_summary(&findings);
    if findings.kept.is_empty() && findings.filtered_count > 0 && !has_product_compile_diagnostic {
        println!(
            "Octet ok: no product findings (filtered {} external/vendor source findings)",
            findings.filtered_count
        );
        print!("{ownership_summary}");
        return Ok(());
    }
    if findings.kept.is_empty() && output.status.success() {
        print!("{ownership_summary}");
        return Ok(());
    }
    if !findings.kept.is_empty() {
        print!("{}", findings.kept);
        print!("{ownership_summary}");
    }
    eprint!("{stderr}");
    Err(super::Error::CommandFailed {
        program,
        status: output.status.code().unwrap_or(1),
    })
}

fn command(args: Vec<String>) -> super::Result<std::process::Command> {
    debug_assert!(!LOCAL_TOOL.is_empty());
    debug_assert!(!NIX_TOOL.is_empty());

    if super::command_exists(LOCAL_TOOL) {
        let mut command = std::process::Command::new("cargo");
        command.args(["octet", "check"]).args(args);
        apply_octet_env(&mut command);
        return Ok(command);
    }
    if !super::command_exists("nix") {
        return Err(super::Error::Message(
            "error: cargo-octet not found on PATH and nix is unavailable\ninstall a wrapped cargo-octet binary or set OCTET_PATH=/path/to/octet and retry with nix available".to_string(),
        ));
    }
    let mut command = std::process::Command::new("nix");
    if let Some(path) = std::env::var_os(LOCAL_PATH_ENV) {
        let path = std::path::PathBuf::from(path)
            .canonicalize()
            .map_err(|_| {
                super::Error::Message(format!(
                    "error: Octet repo not found at {}\nset OCTET_PATH=/path/to/octet or unset it to use github:OnixResearch/octet",
                    std::env::var(LOCAL_PATH_ENV).unwrap_or_else(|_| "<unset>".to_string())
                ))
            })?;
        command.args([
            "run",
            &format!("path:{}#cargo-octet", path.display()),
            "--",
            "check",
        ]);
    } else {
        command.args(["run", NIX_TOOL, "--", "check"]);
    }
    command.args(args);
    apply_octet_env(&mut command);
    Ok(command)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "imperative shell: reads the caller's cargo variables once to build the Octet child environment"
    )
)]
fn apply_octet_env(command: &mut std::process::Command) {
    command.env(
        RUSTFLAGS_ENV,
        rustflags_with_dylint_cfg(std::env::var(RUSTFLAGS_ENV).ok().as_deref()),
    );
    command.env(
        CARGO_ENCODED_RUSTFLAGS_ENV,
        encoded_rustflags_with_dylint_cfg(
            std::env::var(CARGO_ENCODED_RUSTFLAGS_ENV).ok().as_deref(),
        ),
    );
    apply_incremental_default(command, std::env::var_os(CARGO_INCREMENTAL_ENV).as_deref());
}

/// Incremental compilation can hit a rustc ICE (`lints_that_dont_need_to_run`) under the
/// Tiger Style lints, so Octet runs non-incremental unless the caller set the variable.
pub(super) fn apply_incremental_default(
    command: &mut std::process::Command,
    existing: Option<&std::ffi::OsStr>,
) {
    if existing.is_none() {
        command.env(CARGO_INCREMENTAL_ENV, CARGO_INCREMENTAL_OFF);
    }
}

pub(super) fn rustflags_with_dylint_cfg(existing: Option<&str>) -> String {
    let Some(flags) = existing.map(str::trim).filter(|flags| !flags.is_empty()) else {
        return DYLINT_CFG_RUSTFLAG.to_string();
    };
    if rustflags_contain_dylint_cfg(flags) {
        return flags.to_string();
    }
    format!("{flags} {DYLINT_CFG_RUSTFLAG}")
}

pub(super) fn encoded_rustflags_with_dylint_cfg(existing: Option<&str>) -> String {
    let Some(flags) = existing.map(str::trim).filter(|flags| !flags.is_empty()) else {
        return DYLINT_CFG_RUSTFLAG.to_string();
    };
    if flags
        .split(ENCODED_RUSTFLAGS_SEPARATOR)
        .any(is_dylint_cfg_token)
    {
        return flags.to_string();
    }
    format!("{flags}{ENCODED_RUSTFLAGS_SEPARATOR}{DYLINT_CFG_RUSTFLAG}")
}

fn rustflags_contain_dylint_cfg(flags: &str) -> bool {
    flags.split_whitespace().any(is_dylint_cfg_token)
}

fn is_dylint_cfg_token(flag: &str) -> bool {
    flag == DYLINT_CFG_RUSTFLAG || flag == DYLINT_CFG_TOKEN
}

fn has_explicit_format(args: &[String]) -> bool {
    args.iter().any(|arg| arg == JSON_FORMAT_ARG)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SourceOwnership {
    Product,
    PatchedVendor,
    ExternalVendor,
    Generated,
    TestSupport,
    Unknown,
    Malformed,
}

impl SourceOwnership {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::PatchedVendor => "patched-vendor",
            Self::ExternalVendor => "external-vendor",
            Self::Generated => "generated",
            Self::TestSupport => "test-support",
            Self::Unknown => "unknown",
            Self::Malformed => "malformed",
        }
    }

    fn is_excluded_from_local_verdict(self) -> bool {
        matches!(self, Self::PatchedVendor | Self::ExternalVendor)
    }

    fn is_diagnostic(self) -> bool {
        matches!(self, Self::Unknown | Self::Malformed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct OwnershipDiagnostic {
    pub(super) ownership: SourceOwnership,
    pub(super) reason: &'static str,
    pub(super) line: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Findings {
    pub(super) kept: String,
    pub(super) filtered_count: usize,
    pub(super) counts: std::collections::BTreeMap<&'static str, usize>,
    pub(super) diagnostics: Vec<OwnershipDiagnostic>,
}

impl Findings {
    fn new() -> Self {
        Self {
            kept: String::new(),
            filtered_count: 0,
            counts: std::collections::BTreeMap::new(),
            diagnostics: Vec::new(),
        }
    }

    fn record(&mut self, line: &str, classification: FindingClassification) {
        let ownership = classification.ownership;
        *self.counts.entry(ownership.as_str()).or_insert(0) += 1;
        if ownership.is_excluded_from_local_verdict() {
            self.filtered_count += 1;
        } else {
            self.kept.push_str(line);
            self.kept.push('\n');
        }
        if ownership.is_diagnostic() {
            self.diagnostics.push(OwnershipDiagnostic {
                ownership,
                reason: classification.reason,
                line: line.to_string(),
            });
        }
    }

    #[cfg(test)]
    pub(super) fn count(&self, ownership: SourceOwnership) -> usize {
        self.counts.get(ownership.as_str()).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FindingClassification {
    ownership: SourceOwnership,
    reason: &'static str,
}

impl FindingClassification {
    fn new(ownership: SourceOwnership, reason: &'static str) -> Self {
        Self { ownership, reason }
    }
}

pub(super) fn findings_without_external_sources(stdout: &str) -> Findings {
    let mut findings = Findings::new();
    for line in stdout.lines() {
        if line.trim().is_empty() {
            continue;
        }
        findings.record(line, classify_finding_line(line));
    }
    findings
}

pub(super) fn render_source_ownership_summary(findings: &Findings) -> String {
    if findings.counts.is_empty() {
        return String::new();
    }
    let mut output = String::new();
    output.push_str("Octet source ownership:\n");
    for (ownership, count) in &findings.counts {
        output.push_str(&format!("  {ownership}: {count}\n"));
    }
    if findings.diagnostics.is_empty() {
        return output;
    }
    output.push_str("Octet source ownership diagnostics:\n");
    for diagnostic in &findings.diagnostics {
        output.push_str(&format!(
            "  {}: {}: {}\n",
            diagnostic.ownership.as_str(),
            diagnostic.reason,
            diagnostic.line
        ));
    }
    output
}

fn classify_finding_line(line: &str) -> FindingClassification {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return FindingClassification::new(
            SourceOwnership::Malformed,
            "finding line is not valid Octet JSON",
        );
    };
    let Some(file_value) = value.get("file") else {
        return FindingClassification::new(
            SourceOwnership::Malformed,
            "finding is missing a file path",
        );
    };
    let Some(path) = file_value.as_str() else {
        return FindingClassification::new(
            SourceOwnership::Malformed,
            "finding file path is not a string",
        );
    };
    if path.trim().is_empty() {
        return FindingClassification::new(
            SourceOwnership::Malformed,
            "finding file path is empty",
        );
    }
    classify_source_path(path)
}

pub(super) fn stderr_has_product_diagnostic(stderr: &str) -> bool {
    stderr.lines().any(|line| {
        let Some(locator) = line.trim().strip_prefix("-->") else {
            return false;
        };
        let locator = locator.trim();
        let Some((file_and_line, _column)) = locator.rsplit_once(':') else {
            return false;
        };
        let Some((file, _line)) = file_and_line.rsplit_once(':') else {
            return false;
        };
        !classify_source_path(file)
            .ownership
            .is_excluded_from_local_verdict()
    })
}

fn classify_source_path(path: &str) -> FindingClassification {
    let normalized = normalize_report_path(path);
    if is_cargo_dependency_source(path) || is_vendored_source(normalized) || is_rust_sysroot(path) {
        return FindingClassification::new(
            SourceOwnership::ExternalVendor,
            "external dependency, vendored crate, or Rust sysroot source",
        );
    }
    if is_patched_polars_source(normalized) {
        return FindingClassification::new(
            SourceOwnership::PatchedVendor,
            "patched Polars source is bucketed separately from product hotspots",
        );
    }
    if normalized.starts_with(PATCHED_UPSTREAM_PREFIX) {
        return FindingClassification::new(
            SourceOwnership::Unknown,
            "patched source is missing an explicit vendor path policy",
        );
    }
    if is_generated_source(normalized) {
        return FindingClassification::new(
            SourceOwnership::Generated,
            "generated source is reported separately from product hotspots",
        );
    }
    if is_test_support_source(normalized) {
        return FindingClassification::new(
            SourceOwnership::TestSupport,
            "test/support source is reported separately from product hotspots",
        );
    }
    if is_product_source(normalized) {
        return FindingClassification::new(SourceOwnership::Product, "repo product source");
    }
    FindingClassification::new(
        SourceOwnership::Unknown,
        "source path is not covered by product, vendor, generated, or test/support policy",
    )
}

fn normalize_report_path(path: &str) -> &str {
    let trimmed = path.trim();
    let without_current = trimmed.strip_prefix(CURRENT_DIR_PREFIX).unwrap_or(trimmed);
    if let Some((_, suffix)) = without_current.rsplit_once(REPO_PATH_MARKER) {
        return suffix;
    }
    without_current
}

fn is_cargo_dependency_source(path: &str) -> bool {
    path.contains(CARGO_GIT_CHECKOUTS) || path.contains(CARGO_REGISTRY_SRC)
}

fn is_patched_polars_source(path: &str) -> bool {
    path.starts_with(PATCHED_POLARS_PREFIX)
}

fn is_vendored_source(path: &str) -> bool {
    path.starts_with(VENDOR_PREFIX)
}

fn is_rust_sysroot(path: &str) -> bool {
    path.starts_with(NIX_STORE_PREFIX) && path.contains(RUST_LIBRARY_SOURCE)
}

fn is_generated_source(path: &str) -> bool {
    path.starts_with(GENERATED_ROOT_PREFIX) || path.contains(GENERATED_PATH_SEGMENT)
}

fn is_test_support_source(path: &str) -> bool {
    path.starts_with(TESTS_ROOT_PREFIX)
        || path.starts_with(TEST_SUPPORT_PREFIX)
        || path.contains(TESTS_PATH_SEGMENT)
}

fn is_product_source(path: &str) -> bool {
    PRODUCT_ROOT_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
}
