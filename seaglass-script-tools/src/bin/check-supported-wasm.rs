#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(true) => std::process::ExitCode::SUCCESS,
        Ok(false) => std::process::ExitCode::FAILURE,
        Err(error) => {
            eprintln!("supported WASM check failed: {error:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool, Box<dyn std::error::Error>> {
    let repo_root = seaglass_script_tools::paths::current_repo_root()?;
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());
    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target"));
    let options = seaglass_script_tools::wasm::supported::Options {
        repo_root,
        target_dir,
    };

    println!("=== Seaglass supported WASM check ===");
    println!("target: {}", seaglass_script_tools::wasm::supported::TARGET);
    println!("target dir: {}\n", options.target_dir.display());

    let check_result = seaglass_script_tools::wasm::supported::check(&options)?;
    for result in &check_result.results {
        print!("CHECK {:<36} ", result.package);
        if result.passed {
            println!("PASS");
        } else {
            println!("FAIL");
            println!("  log: {}", result.log_path.display());
            if let Some(first_error) = &result.first_error {
                println!("  first-error: {first_error}");
            }
        }
    }

    println!("\nNative-only packages intentionally excluded from this check:");
    for package in seaglass_script_tools::wasm::supported::NATIVE_ONLY_PACKAGES {
        println!("  {package}");
    }

    let failures = check_result.failure_count();
    if failures != 0 {
        eprintln!(
            "\n{failures} supported WASM package(s) failed. See /tmp/seaglass-supported-wasm-*.log for details."
        );
        return Ok(false);
    }

    println!(
        "\nAll supported WASM packages compile for {}.",
        check_result.target
    );
    Ok(true)
}
