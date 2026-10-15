use super::*;

pub(super) fn run_supported(
    repo_root: &std::path::Path,
    profile_name: &str,
    profile: &Entry,
) -> Result<()> {
    normalize_evidence_env(profile_name)?;
    let Some(gate) = profile.gate.as_ref() else {
        return Err(Error::SupportedGateMissing {
            name: profile_name.to_string(),
            gate: MISSING_GATE_SENTINEL.to_string(),
        });
    };
    crate::command::Spec::new(repo_root.join(gate).to_string_lossy().to_string())
        .current_dir(repo_root)
        .output_limit_bytes(COMMAND_OUTPUT_LIMIT_BYTES)
        .run()
        .map_err(|source| Error::GateFailed { source })?;
    Ok(())
}

fn normalize_evidence_env(profile_name: &str) -> Result<()> {
    debug_assert!(!profile_name.is_empty());
    debug_assert!(REQUIRED_PROFILES.contains(&profile_name));

    match profile_name {
        "vm-app-matrix" => {
            let evidence = std::env::var_os("SEAGLASS_VM_APP_EVIDENCE_DIR")
                .or_else(|| std::env::var_os("SEAGLASS_VM_APP_CAPTURE_DIR"));
            let Some(evidence) = evidence else {
                return Err(Error::MissingVmEvidenceDir);
            };
            if std::env::var_os("SEAGLASS_VM_APP_EVIDENCE_DIR").is_none() {
                std::env::set_var("SEAGLASS_VM_APP_EVIDENCE_DIR", evidence);
            }
        }
        "browser-matrix" => {
            let evidence = std::env::var_os("SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR")
                .or_else(|| std::env::var_os("SEAGLASS_BROWSER_MATRIX_CAPTURE_DIR"));
            let Some(evidence) = evidence else {
                return Err(Error::MissingBrowserEvidenceDir);
            };
            if std::env::var_os("SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR").is_none() {
                std::env::set_var("SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR", evidence);
            }
        }
        "p2p-networking" => {
            if std::env::var_os("SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR").is_none() {
                return Err(Error::MissingP2pEvidenceDir);
            }
        }
        _ => {}
    }
    Ok(())
}
