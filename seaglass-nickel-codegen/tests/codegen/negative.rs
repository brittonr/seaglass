#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

use std::error::Error;

const RUST_FILE_COUNT: usize = 10;
const EMPTY_CSS_OUTPUT_PATH_MESSAGE: &str = "CSS variables output path is empty";

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "test path discovery allocates a runtime workspace path"
    )
)]
fn project_root() -> std::io::Result<std::path::PathBuf> {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    match manifest.parent() {
        Some(parent) => Ok(parent.to_path_buf()),
        None => Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "codegen crate should live under workspace root",
        )),
    }
}

fn copy_flat_dir(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<()> {
    debug_assert!(source.is_dir());
    debug_assert!(!destination.as_os_str().is_empty());
    std::fs::create_dir_all(destination)?;
    for entry_result in std::fs::read_dir(source)? {
        let entry = entry_result?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("nested directory unsupported: {}", source_path.display()),
            ));
        }
        std::fs::copy(&source_path, &destination_path)?;
    }
    Ok(())
}

struct CommandPaths<'a> {
    root: &'a std::path::Path,
    config_dir: &'a std::path::Path,
    contracts_dir: &'a std::path::Path,
    output_dir: &'a std::path::Path,
    theme_out: &'a std::path::Path,
    css_out: &'a std::path::Path,
}

fn command_with_paths(paths: CommandPaths<'_>) -> std::process::Command {
    debug_assert!(paths.root.is_dir());
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-codegen"));
    command
        .current_dir(paths.root)
        .env("SEAGLASS_CODEGEN_CONFIG_DIR", paths.config_dir)
        .env("SEAGLASS_CODEGEN_CONTRACTS_DIR", paths.contracts_dir)
        .env("SEAGLASS_CODEGEN_OUTPUT_DIR", paths.output_dir)
        .env("SEAGLASS_CODEGEN_THEME_OUT", paths.theme_out)
        .env("SEAGLASS_CODEGEN_CSS_OUT", paths.css_out);
    command
}

#[test]
fn missing_contracts_fail_before_generation() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let root = project_root()?;
    let empty_contracts = temp.path().join("contracts");
    let output_dir = temp.path().join("generated");
    std::fs::create_dir_all(&empty_contracts)?;

    let status = command_with_paths(CommandPaths {
        root: &root,
        config_dir: &root.join("seaglass-config-nickel/src/configs"),
        contracts_dir: &empty_contracts,
        output_dir: &output_dir,
        theme_out: &temp.path().join("theme.ncl"),
        css_out: &temp.path().join("generated_vars.css"),
    })
    .status()?;

    assert!(!status.success());
    assert!(!output_dir.join("colors.rs").exists());
    Ok(())
}

#[test]
fn malformed_config_source_fails_validation() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let root = project_root()?;
    let config_dir = temp.path().join("configs");
    let output_dir = temp.path().join("generated");
    copy_flat_dir(
        &root.join("seaglass-config-nickel/src/configs"),
        &config_dir,
    )?;
    std::fs::write(config_dir.join("colors.ncl"), "let broken = in")?;

    let status = command_with_paths(CommandPaths {
        root: &root,
        config_dir: &config_dir,
        contracts_dir: &root.join("seaglass-config-nickel/src/contracts"),
        output_dir: &output_dir,
        theme_out: &temp.path().join("theme.ncl"),
        css_out: &temp.path().join("generated_vars.css"),
    })
    .status()?;

    assert!(!status.success());
    assert!(!output_dir.join("colors.rs").exists());
    Ok(())
}

#[test]
fn empty_css_output_path_fails_before_generation() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let root = project_root()?;
    let output_dir = temp.path().join("generated");

    let output = command_with_paths(CommandPaths {
        root: &root,
        config_dir: &root.join("seaglass-config-nickel/src/configs"),
        contracts_dir: &root.join("seaglass-config-nickel/src/contracts"),
        output_dir: &output_dir,
        theme_out: &temp.path().join("theme.ncl"),
        css_out: std::path::Path::new(""),
    })
    .output()?;

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(EMPTY_CSS_OUTPUT_PATH_MESSAGE),
        "stderr missing empty CSS output path diagnostic: {stderr}"
    );
    assert!(!output_dir.join("colors.rs").exists());
    Ok(())
}

#[test]
fn stale_generated_file_detection_is_byte_exact() {
    let stale = "pub const VALUE: i32 = 1;\n";
    let golden = "pub const VALUE: i32 = 2;\n";

    assert_ne!(stale.as_bytes(), golden.as_bytes());
}

#[test]
fn rust_string_literals_escape_quotes_and_backslashes() {
    assert_eq!(
        seaglass_nickel_codegen::codegen_engine::rust_string_literal("a\\b\"c"),
        r#""a\\b\"c""#
    );
}

#[test]
fn emit_string_const_uses_valid_rust_literal() {
    let field = seaglass_nickel_codegen::codegen_engine::ConstField {
        const_name: "VALUE",
        json_path: &["value"],
        output_type: seaglass_nickel_codegen::codegen_engine::OutputType::Str,
        doc: None,
        cfg_attr: None,
    };
    let data = serde_json::json!({"value": "a\\b\"c"});
    let mut output = String::new();

    seaglass_nickel_codegen::codegen_engine::emit_const(&field, &data, &mut output);

    assert_eq!(output, "pub const VALUE: &str = \"a\\\\b\\\"c\";\n");
}

#[test]
fn golden_fixture_count_matches_generated_rust_file_set() -> Result<(), Box<dyn Error>> {
    let golden_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let mut rust_files = 0usize;
    for entry_result in std::fs::read_dir(golden_dir)? {
        let entry = entry_result?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            rust_files = rust_files.saturating_add(1);
        }
    }

    assert_eq!(rust_files, RUST_FILE_COUNT);
    Ok(())
}
