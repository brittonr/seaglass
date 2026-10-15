use super::*;

pub(super) fn run_self_test(repo_root: &std::path::Path) -> Result<Outcome> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!CHILDREN.is_empty());

    let temp = SelfTestDirs::create()?;
    write_vm_evidence(&temp.vm_dir)?;
    write_browser_evidence(repo_root, &temp.browser_dir)?;

    rules::validate_supported_children(repo_root)?;
    child::run_gate_with_env(
        repo_root,
        "scripts/check-dogfood-vm-app-matrix.sh",
        &[(VM_EVIDENCE_ENV, temp.vm_dir.as_os_str().to_owned())],
    )?;
    child::run_gate_with_env(
        repo_root,
        "scripts/check-dogfood-browser-matrix.sh",
        &[(
            BROWSER_EVIDENCE_ENV,
            temp.browser_dir.as_os_str().to_owned(),
        )],
    )?;
    println!("dogfood optional-expensive aggregate passed: vm-app-matrix browser-matrix");
    Ok(Outcome::SelfTestPassed)
}
fn write_vm_evidence(root: &std::path::Path) -> Result<()> {
    let artifacts = root.join("artifacts");
    std::fs::create_dir_all(&artifacts).map_err(|source| Error::CreateTempDir {
        path: artifacts.clone(),
        source,
    })?;
    for (artifact, content) in [
        ("vm-boot.log", "systemd default.target active\n"),
        ("dx-serve.log", "HTTP GET / 200\n"),
        ("app-root.html", "<html><body>Seaglass</body></html>\n"),
    ] {
        io::write_file(artifacts.join(artifact), content)?;
    }
    io::write_file(
        root.join("vm-app-smoke.json"),
        "{\"ok\":true,\"targets\":[{\"name\":\"nixos-app-http-smoke\",\"vm_booted\":true,\"app_ready\":true,\"artifacts\":[\"artifacts/vm-boot.log\",\"artifacts/dx-serve.log\",\"artifacts/app-root.html\"]}]}",
    )
}

pub(super) fn write_browser_evidence(
    repo_root: &std::path::Path,
    root: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!root.as_os_str().is_empty());

    let artifacts = root.join("artifacts");
    std::fs::create_dir_all(&artifacts).map_err(|source| Error::CreateTempDir {
        path: artifacts.clone(),
        source,
    })?;
    io::write_file(
        artifacts.join("browser.log"),
        "browser visual-editor passed\n",
    )?;

    let config = io::read_browser_config(repo_root)?;
    let mut summary_targets = Vec::with_capacity(config.configured_targets.len());
    for target in &config.configured_targets {
        let dom_artifact = format!("artifacts/{}-dom.html", target.name);
        let screenshot_artifact = format!("artifacts/{}-screenshot.txt", target.name);
        io::write_file(
            root.join(&dom_artifact),
            "<html data-seaglass-ready=\"true\"><body class=\"dock-tab\"></body></html>\n",
        )?;
        io::write_file(
            root.join(&screenshot_artifact),
            format!("PNG placeholder {}\n", target.name),
        )?;
        summary_targets.push(BrowserSummaryTarget {
            name: &target.name,
            browser: &target.browser,
            device: &target.device,
            viewport: &target.viewport,
            dom_artifact,
            screenshot_artifact,
            log_artifact: "artifacts/browser.log",
            visual_editor: "passed",
        });
    }
    let summary = BrowserSummary {
        ok: true,
        targets: summary_targets,
    };
    let json = serde_json::to_string(&summary)
        .map_err(|source| Error::SerializeBrowserSummary { source })?;
    io::write_file(
        root.join("browser-matrix-summary.json"),
        format!("{json}\n"),
    )
}

struct SelfTestDirs {
    root: std::path::PathBuf,
    vm_dir: std::path::PathBuf,
    browser_dir: std::path::PathBuf,
}

impl SelfTestDirs {
    fn create() -> Result<Self> {
        let base = std::env::temp_dir();
        for attempt in 0..SELF_TEST_DIR_ATTEMPTS {
            let root = base.join(format!(
                "seaglass-optional-expensive-self-test-{}-{attempt}",
                std::process::id()
            ));
            match std::fs::create_dir(&root) {
                Ok(()) => {
                    let vm_dir = root.join("vm");
                    let browser_dir = root.join("browser");
                    std::fs::create_dir(&vm_dir).map_err(|source| Error::CreateTempDir {
                        path: vm_dir.clone(),
                        source,
                    })?;
                    std::fs::create_dir(&browser_dir).map_err(|source| Error::CreateTempDir {
                        path: browser_dir.clone(),
                        source,
                    })?;
                    return Ok(Self {
                        root,
                        vm_dir,
                        browser_dir,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(source) => {
                    return Err(Error::CreateTempDir { path: root, source });
                }
            }
        }
        let root = base.join(format!(
            "seaglass-optional-expensive-self-test-{}",
            std::process::id()
        ));
        Err(Error::CreateTempDir {
            path: root,
            source: std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "no available self-test temp directory",
            ),
        })
    }
}

impl Drop for SelfTestDirs {
    fn drop(&mut self) {
        if let Err(source) = std::fs::remove_dir_all(&self.root) {
            eprintln!(
                "{}",
                Error::RemoveTempDir {
                    path: self.root.clone(),
                    source,
                }
            );
        }
    }
}
