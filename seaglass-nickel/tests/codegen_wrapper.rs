#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Compatibility-entrypoint parity tests for `seaglass-nickel`'s codegen binary.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

fn project_root() -> Result<PathBuf, Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("seaglass-nickel lives under workspace root")?;
    Ok(root.to_path_buf())
}

fn remove_path_if_exists(path: &Path) -> Result<(), Box<dyn Error>> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)?;
    } else if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "seaglass-nickel-codegen-{name}-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    ))
}

fn assert_same_file(left: &Path, right: &Path) -> Result<(), Box<dyn Error>> {
    let left_content = std::fs::read_to_string(left)?;
    let right_content = std::fs::read_to_string(right)?;
    assert_eq!(
        left_content,
        right_content,
        "{} != {}",
        left.display(),
        right.display()
    );
    Ok(())
}

#[test]
fn compatibility_codegen_entrypoint_matches_canonical_golden_outputs() -> Result<(), Box<dyn Error>>
{
    let root = project_root()?;
    let output_dir = temp_path("generated");
    let theme_out = temp_path("theme.ncl");
    let css_out = temp_path("generated_vars.css");
    remove_path_if_exists(&output_dir)?;
    remove_path_if_exists(&theme_out)?;
    remove_path_if_exists(&css_out)?;

    let status = Command::new(env!("CARGO_BIN_EXE_seaglass-codegen-compat"))
        .current_dir(&root)
        .env(
            "SEAGLASS_CODEGEN_CONFIG_DIR",
            root.join("seaglass-config-nickel/src/configs"),
        )
        .env(
            "SEAGLASS_CODEGEN_CONTRACTS_DIR",
            root.join("seaglass-config-nickel/src/contracts"),
        )
        .env("SEAGLASS_CODEGEN_OUTPUT_DIR", &output_dir)
        .env("SEAGLASS_CODEGEN_THEME_OUT", &theme_out)
        .env("SEAGLASS_CODEGEN_CSS_OUT", &css_out)
        .status()?;
    assert!(
        status.success(),
        "compatibility seaglass-codegen-compat failed"
    );

    let golden_dir = root.join("seaglass-nickel-codegen/tests/golden");
    for file_name in [
        "colors.rs",
        "config_constants.rs",
        "data_constants.rs",
        "dimensions.rs",
        "error_messages.rs",
        "keybindings.rs",
        "mod.rs",
        "regex_patterns.rs",
        "spacing.rs",
        "ui_constants.rs",
    ] {
        assert_same_file(&output_dir.join(file_name), &golden_dir.join(file_name))?;
    }
    assert_same_file(&theme_out, &golden_dir.join("theme.ncl"))?;
    assert!(css_out.is_file(), "CSS variables output was not generated");

    remove_path_if_exists(&output_dir)?;
    remove_path_if_exists(&theme_out)?;
    remove_path_if_exists(&css_out)?;
    Ok(())
}
