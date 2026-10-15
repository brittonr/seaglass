#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn main() -> std::process::ExitCode {
    let repo_root = match seaglass_script_tools::paths::current_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(1);
        }
    };
    assert!(!repo_root.as_os_str().is_empty());
    assert!(repo_root.components().next().is_some());

    println!("=== WASM Time Safety Check ===");
    println!();
    println!("Checking for bare std::time::Instant and std::time::SystemTime usage");
    println!("in WASM-compiled crates (use web_time:: instead).");
    println!();

    let check_result = match seaglass_script_tools::wasm::time::check(&repo_root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(1);
        }
    };

    for crate_report in &check_result.crates {
        if crate_report.findings.is_empty() {
            println!("  PASS: {}", crate_report.crate_name);
        } else {
            println!("  FAIL: {}", crate_report.crate_name);
            for finding in &crate_report.findings {
                println!(
                    "    {}:{}: {}",
                    finding.path, finding.line_number, finding.line
                );
            }
            println!();
        }
    }

    println!();
    let failures = check_result.failure_count();
    if failures == 0 {
        println!("All WASM-compiled crates use web_time instead of std::time::Instant.");
        std::process::ExitCode::SUCCESS
    } else {
        println!("{failures} crate(s) have bare std::time::Instant/SystemTime usage.");
        println!();
        println!("Fix: replace 'use std::time::Instant' with 'use web_time::Instant'");
        println!("     or 'std::time::Instant::now()' with 'web_time::Instant::now()'.");
        println!();
        println!("If the code is native-only, gate it with:");
        println!("  #[cfg(not(target_arch = \"wasm32\"))]");
        std::process::ExitCode::from(capped_exit_code(failures))
    }
}

fn capped_exit_code(failure_count: u64) -> u8 {
    let capped_failure_count = failure_count.min(u64::from(u8::MAX));
    match u8::try_from(capped_failure_count) {
        Ok(exit_code) => exit_code,
        Err(_) => u8::MAX,
    }
}

#[cfg(test)]
mod tests {
    const NO_FAILURES: u64 = 0;
    const ONE_FAILURE: u64 = 1;
    const EXIT_CODE_MAX_AS_COUNT: u64 = u8::MAX as u64;
    const ABOVE_EXIT_CODE_MAX: u64 = EXIT_CODE_MAX_AS_COUNT.saturating_add(ONE_FAILURE);

    #[test]
    fn capped_exit_code_preserves_small_failure_counts() {
        assert_eq!(super::capped_exit_code(NO_FAILURES), 0);
        assert_eq!(super::capped_exit_code(ONE_FAILURE), 1);
    }

    #[test]
    fn capped_exit_code_saturates_large_failure_counts() {
        assert_eq!(super::capped_exit_code(ABOVE_EXIT_CODE_MAX), u8::MAX);
    }
}
