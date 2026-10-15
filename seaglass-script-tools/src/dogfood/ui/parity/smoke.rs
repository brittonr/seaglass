const DEFAULT_TARGET_DIR: &str = "target/dogfood-ui-parity";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Path(#[from] crate::paths::PathError),
    #[error(transparent)]
    Command(#[from] crate::command::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredScript {
    pub path: &'static str,
}

pub const REQUIRED_SCRIPTS: &[RequiredScript] = &[
    RequiredScript {
        path: "scripts/check-dogfood-ui-journey-matrix.sh",
    },
    RequiredScript {
        path: "scripts/check-dogfood-ui-negative-fail-closed.sh",
    },
    RequiredScript {
        path: "scripts/check-dogfood-ui-accessibility-keyboard.sh",
    },
    RequiredScript {
        path: "scripts/check-dogfood-ui-persistence-migration.sh",
    },
    RequiredScript {
        path: "scripts/check-visual-regression-default-rail.sh",
    },
    RequiredScript {
        path: "scripts/check-ui-visual-region-regression.sh",
    },
    RequiredScript {
        path: "scripts/check-test-harness-failure-bundles.sh",
    },
    RequiredScript {
        path: "scripts/check-wasm-shell-harness.sh",
    },
];

pub fn run(repo_root: Option<std::path::PathBuf>) -> Result<()> {
    let repo_root = match repo_root {
        Some(root) => root,
        None => crate::paths::current_repo_root()?,
    };
    run_required_scripts(&repo_root)?;
    Ok(())
}

fn run_required_scripts(repo_root: &std::path::Path) -> Result<()> {
    let default_target_dir = repo_root.join(DEFAULT_TARGET_DIR).display().to_string();
    for script in REQUIRED_SCRIPTS {
        crate::command::Spec::new(repo_root.join(script.path).display().to_string())
            .current_dir(repo_root)
            .env_default("CARGO_TARGET_DIR", default_target_dir.clone())
            .env_default("RUSTC_WRAPPER", "")
            .env_default("CARGO_INCREMENTAL", "0")
            .run()?;
    }
    Ok(())
}
