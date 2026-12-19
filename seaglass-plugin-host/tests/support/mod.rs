//! Shared temp-script and limits fixtures for `seaglass-plugin-host` integration tests.

use std::os::unix::fs::PermissionsExt;

static NEXT_SCRIPT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct TempScript {
    pub path: std::path::PathBuf,
}

impl TempScript {
    pub fn new(body: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let id = NEXT_SCRIPT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path =
            test_temp_dir().join(format!("seaglass-port-test-{}-{id}.sh", std::process::id()));
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n"))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        Ok(Self { path })
    }
}

impl Drop for TempScript {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const Drop trait implementations"
        )
    )]
    fn drop(&mut self) {
        match std::fs::remove_file(&self.path) {
            Ok(()) | Err(_) => {}
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "integration tests create isolated temp scripts and 0700 handoff directories"
    )
)]
pub fn test_temp_dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

pub const fn default_limits() -> seaglass_registry_model::AbiLimits {
    seaglass_registry_model::AbiLimits {
        max_name_bytes: 128,
        max_parameters: 16,
        max_plan_depth: 32,
        max_plan_steps: 256,
        max_payload_bytes: 1024 * 1024,
        max_rows: 1_000,
        max_endpoint_bytes: 512,
    }
}
