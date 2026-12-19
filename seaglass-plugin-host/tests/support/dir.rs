//! Isolated `0700` temporary directory fixture for handoff and sandbox integration tests.

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

static NEXT_DIR_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub struct TempDir0700 {
    pub path: std::path::PathBuf,
}

impl TempDir0700 {
    pub fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let id = NEXT_DIR_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = super::support::test_temp_dir()
            .join(format!("seaglass-dir-{label}-{}-{id}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
        Ok(Self { path })
    }
}

impl Drop for TempDir0700 {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const Drop trait implementations"
        )
    )]
    fn drop(&mut self) {
        match std::fs::remove_dir_all(&self.path) {
            Ok(()) | Err(_) => {}
        }
    }
}
