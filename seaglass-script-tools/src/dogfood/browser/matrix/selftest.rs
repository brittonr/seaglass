use super::*;

static TEMP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(super) fn run_self_test(repo_root: &std::path::Path) -> Result<Outcome> {
    let temp = TempEvidence::create("seaglass-browser-matrix-self-test")?;
    write_valid_evidence(repo_root, temp.path())?;
    check(repo_root, temp.path())
}

pub(super) fn run_fail_closed_self_test(repo_root: &std::path::Path) -> Result<Outcome> {
    let missing = repo_root.join("target/does-not-exist-browser-matrix-evidence");
    match check(repo_root, &missing) {
        Ok(_) => Err(Error::FailClosedUnexpectedPass),
        Err(Error::MissingSummary) => Ok(Outcome::FailClosedSelfTestPassed),
        Err(error) => Err(Error::FailClosedWrongExit {
            actual: exit_code_for_error(&error).to_u8(),
        }),
    }
}

pub(super) fn run_unsupported_target_self_test(repo_root: &std::path::Path) -> Result<Outcome> {
    let temp = TempEvidence::create("seaglass-browser-matrix-unsupported-target")?;
    write_unsupported_target_evidence(temp.path())?;
    match check(repo_root, temp.path()) {
        Ok(_) => Err(Error::UnsupportedTargetUnexpectedPass),
        Err(Error::UnsupportedTarget { .. }) => Ok(Outcome::UnsupportedTargetSelfTestPassed),
        Err(error) => Err(error),
    }
}

pub(super) fn write_valid_evidence(
    repo_root: &std::path::Path,
    evidence_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!evidence_dir.as_os_str().is_empty());

    let config: ReadinessConfig = io::read_json(&repo_root.join(CONFIG_PATH))?;
    let artifacts_dir = evidence_dir.join("artifacts");
    io::create_dir_all(&artifacts_dir)?;
    let targets = config
        .configured_targets
        .iter()
        .map(|target| {
            let slug = target.name.replace('-', "_");
            let dom_artifact = format!("artifacts/{slug}-dom.html");
            let screenshot_artifact = format!("artifacts/{slug}-screenshot.txt");
            let log_artifact = format!("artifacts/{slug}-browser.log");
            io::write_text(
                &evidence_dir.join(&dom_artifact),
                "<html data-seaglass-ready=\"true\"><body class=\"dock-tab\"></body></html>\n",
            )?;
            io::write_text(
                &evidence_dir.join(&screenshot_artifact),
                &format!("PNG placeholder for {}\n", target.name),
            )?;
            io::write_text(
                &evidence_dir.join(&log_artifact),
                "browser visual-editor passed\n",
            )?;
            Ok(SummaryTarget {
                name: target.name.clone(),
                browser: target.browser.clone(),
                device: target.device.clone(),
                viewport: target.viewport.clone(),
                dom_artifact,
                screenshot_artifact,
                log_artifact,
                visual_editor: "passed".to_owned(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    write_summary(evidence_dir, &Summary { ok: true, targets })
}

pub(super) fn write_unsupported_target_evidence(evidence_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!evidence_dir.as_os_str().is_empty());
    debug_assert!(!SUCCESS_PREFIX.is_empty());

    let artifacts_dir = evidence_dir.join("artifacts");
    io::create_dir_all(&artifacts_dir)?;
    io::write_text(
        &artifacts_dir.join("dom.html"),
        "<html data-seaglass-ready=\"true\"><body class=\"dock-tab\"></body></html>\n",
    )?;
    io::write_text(&artifacts_dir.join("screenshot.txt"), "PNG placeholder\n")?;
    io::write_text(
        &artifacts_dir.join("browser.log"),
        "browser visual-editor passed\n",
    )?;
    write_summary(
        evidence_dir,
        &Summary {
            ok: true,
            targets: vec![SummaryTarget {
                name: "mobile-webkit-preview".to_owned(),
                browser: "webkit".to_owned(),
                device: "mobile".to_owned(),
                viewport: "390x844".to_owned(),
                dom_artifact: "artifacts/dom.html".to_owned(),
                screenshot_artifact: "artifacts/screenshot.txt".to_owned(),
                log_artifact: "artifacts/browser.log".to_owned(),
                visual_editor: "passed".to_owned(),
            }],
        },
    )
}

pub(super) fn write_summary(evidence_dir: &std::path::Path, summary: &Summary) -> Result<()> {
    let text = serde_json::to_string(summary).map_err(|source| Error::ParseJson {
        path: evidence_dir.join(SUMMARY_FILE),
        source,
    })?;
    io::write_text(&evidence_dir.join(SUMMARY_FILE), &text)
}
struct TempEvidence {
    path: std::path::PathBuf,
}

impl TempEvidence {
    fn create(prefix: &str) -> Result<Self> {
        let unique_id = TEMP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("{prefix}-{}-{unique_id}", std::process::id()));
        io::create_dir_all(&path)?;
        Ok(Self { path })
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempEvidence {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

trait ExitCodeExt {
    fn to_u8(self) -> u8;
}

impl ExitCodeExt for std::process::ExitCode {
    fn to_u8(self) -> u8 {
        if self == std::process::ExitCode::SUCCESS {
            0
        } else {
            // `std::process::ExitCode` intentionally does not expose its raw value. The
            // browser-matrix contract only compares the known migrated values.
            127
        }
    }
}
