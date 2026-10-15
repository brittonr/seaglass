use std::os::unix::fs::PermissionsExt;

use super::*;

#[test]
fn rejects_missing_evidence_env_before_child_gates() {
    let _lock = env_lock().lock().expect("env lock");
    let temp = fixture_repo();
    let _guard = EnvGuard::unset(&[VM_EVIDENCE_ENV, BROWSER_EVIDENCE_ENV]);
    let error = run_aggregate(temp.path()).expect_err("missing evidence");

    assert!(error.to_string().contains(VM_EVIDENCE_ENV));
    assert!(error.to_string().contains(BROWSER_EVIDENCE_ENV));
}

#[test]
fn rejects_unsupported_children() {
    let _lock = env_lock().lock().expect("env lock");
    let temp = fixture_repo_with_profiles("unsupported-fail-closed", "supported");
    let _guard = EnvGuard::unset(&[VM_EVIDENCE_ENV, BROWSER_EVIDENCE_ENV]);
    let error = run_aggregate(temp.path()).expect_err("unsupported child");

    assert!(error.to_string().contains("vm-app-matrix"));
    assert!(!error.to_string().contains(BROWSER_EVIDENCE_ENV));
}

#[test]
fn propagates_child_gate_status() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let _lock = env_lock().lock().expect("env lock");
    let temp = fixture_repo();
    write_executable(
        temp.path(),
        "scripts/check-dogfood-browser-matrix.sh",
        "#!/bin/sh\nexit 23\n",
    );
    rules::validate_supported_children(temp.path()).expect("children supported");
    child::run_gate_with_env(
        temp.path(),
        "scripts/check-dogfood-vm-app-matrix.sh",
        &[(VM_EVIDENCE_ENV, temp.path().as_os_str().to_owned())],
    )
    .expect("vm child passes");
    let error = child::run_gate_with_env(
        temp.path(),
        "scripts/check-dogfood-browser-matrix.sh",
        &[(BROWSER_EVIDENCE_ENV, temp.path().as_os_str().to_owned())],
    )
    .expect_err("child fails");

    assert!(error.to_string().contains("status Some(23)"));
}

#[test]
fn accepts_supported_children_and_runs_child_gates() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let _lock = env_lock().lock().expect("env lock");
    let temp = fixture_repo();
    rules::validate_supported_children(temp.path()).expect("children supported");
    child::run_gate_with_env(
        temp.path(),
        "scripts/check-dogfood-vm-app-matrix.sh",
        &[(VM_EVIDENCE_ENV, temp.path().as_os_str().to_owned())],
    )
    .expect("vm child passes");
    child::run_gate_with_env(
        temp.path(),
        "scripts/check-dogfood-browser-matrix.sh",
        &[(BROWSER_EVIDENCE_ENV, temp.path().as_os_str().to_owned())],
    )
    .expect("browser child passes");

    assert!(matches!(
        child::require_evidence_envs(),
        Err(Error::MissingEvidenceEnv { .. })
    ));
}

#[test]
fn rejects_unknown_args() {
    let error = run(std::path::Path::new("."), &["--bad".to_string()]).expect_err("usage error");

    assert!(matches!(error, Error::Usage));
}

fn fixture_repo() -> tempfile::TempDir {
    fixture_repo_with_profiles("supported", "supported")
}

fn env_lock() -> &'static std::sync::Mutex<()> {
    static ENV_LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    ENV_LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

fn fixture_repo_with_profiles(
    vm_status: &str,
    browser_status: impl AsRef<str>,
) -> tempfile::TempDir {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let browser_status = browser_status.as_ref();
    let temp = tempfile::tempdir().expect("tempdir");
    write_file_for_test(
        temp.path(),
        READINESS_PROFILES,
        format!(
            r#"{{"profiles":{{"vm-app-matrix":{{"status":"{vm_status}"}},"browser-matrix":{{"status":"{browser_status}"}}}}}}"#
        ),
    );
    write_file_for_test(
        temp.path(),
        BROWSER_MATRIX_CONFIG,
        "{\"configured_targets\":[{\"name\":\"desktop-omp-1280x800\",\"browser\":\"omp\",\"device\":\"desktop\",\"viewport\":\"1280x800\"}]}",
    );
    write_executable(
        temp.path(),
        "scripts/check-dogfood-vm-app-matrix.sh",
        format!("#!/bin/sh\ntest -n \"${{{VM_EVIDENCE_ENV}:-}}\"\nprintf 'vm ok\\n'\n"),
    );
    write_executable(
        temp.path(),
        "scripts/check-dogfood-browser-matrix.sh",
        format!(
            "#!/bin/sh\ntest -n \"${{{BROWSER_EVIDENCE_ENV}:-}}\"\nprintf 'browser ok\\n'\n"
        ),
    );
    temp
}

fn write_file_for_test(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    std::fs::write(path, content.as_ref()).expect("write");
}

fn write_executable(root: &std::path::Path, relative: &str, content: impl AsRef<str>) {
    let path = root.join(relative);
    write_file_for_test(root, relative, content.as_ref());
    let mut permissions = std::fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod");
}

struct EnvGuard {
    previous: Vec<(&'static str, Option<std::ffi::OsString>)>,
}

impl EnvGuard {
    fn unset(keys: &[&'static str]) -> Self {
        let previous = keys
            .iter()
            .map(|key| (*key, std::env::var_os(key)))
            .collect::<Vec<_>>();
        for key in keys {
            std::env::remove_var(key);
        }
        Self { previous }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, value) in &self.previous {
            if let Some(value) = value {
                std::env::set_var(key, value);
            } else {
                std::env::remove_var(key);
            }
        }
    }
}
