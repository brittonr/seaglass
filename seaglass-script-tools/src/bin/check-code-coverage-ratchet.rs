#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const METADATA_ONLY_FLAG: &str = "--metadata-only";
const CHECK_SUMMARY_FLAG: &str = "--check-summary";
const DEFAULT_SUMMARY_FLAG: &str = "--check-default-summary";
const USAGE: &str = "usage: check-code-coverage-ratchet [--metadata-only|--check-summary <path>|--check-default-summary]";
const ROOT_ENV: &str = "ROOT";
const EXPECTED_CHECK_SUMMARY_ARGS: usize = 2;

fn main() {
    debug_assert!(!USAGE.is_empty());
    debug_assert!(!ROOT_ENV.is_empty());

    let args = std::env::args().skip(1).collect::<Vec<_>>();
    debug_assert!(args.iter().all(|arg| !arg.contains('\0')));
    let repo_root = resolve_repo_root().unwrap_or_else(|error| {
        eprintln!("failed to resolve repository root: {error}");
        std::process::exit(1);
    });
    debug_assert!(!repo_root.as_os_str().is_empty());

    let result = match args.as_slice() {
        [] => seaglass_script_tools::coverage::ratchet::policy_check(&repo_root),
        [flag] if flag == METADATA_ONLY_FLAG => {
            seaglass_script_tools::coverage::ratchet::policy_check(&repo_root)
        }
        [flag] if flag == DEFAULT_SUMMARY_FLAG => {
            let path = seaglass_script_tools::coverage::ratchet::default_summary_path(&repo_root);
            seaglass_script_tools::coverage::ratchet::check_summary(&repo_root, &path)
        }
        [flag, path] if flag == CHECK_SUMMARY_FLAG => {
            debug_assert_eq!(args.len(), EXPECTED_CHECK_SUMMARY_ARGS);
            seaglass_script_tools::coverage::ratchet::check_summary(
                &repo_root,
                &std::path::PathBuf::from(path),
            )
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(1);
        }
    };

    match result {
        Ok(report) => {
            print_report(report);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn print_report(report: seaglass_script_tools::coverage::ratchet::Report) {
    debug_assert!(report.thresholds.lines_percent.is_finite());
    debug_assert!(report.thresholds.functions_percent.is_finite());
    debug_assert!(report.thresholds.regions_percent.is_finite());

    if let Some(observed) = report.observed {
        debug_assert!(observed.lines_percent.is_finite());
        debug_assert!(observed.functions_percent.is_finite());
        debug_assert!(observed.regions_percent.is_finite());
        println!(
            "code coverage ratchet ok: lines={:.2}% functions={:.2}% regions={:.2}% thresholds=({:.2},{:.2},{:.2})",
            observed.lines_percent,
            observed.functions_percent,
            observed.regions_percent,
            report.thresholds.lines_percent,
            report.thresholds.functions_percent,
            report.thresholds.regions_percent,
        );
        return;
    }
    println!(
        "code coverage ratchet metadata ok: thresholds=({:.2},{:.2},{:.2})",
        report.thresholds.lines_percent,
        report.thresholds.functions_percent,
        report.thresholds.regions_percent,
    );
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    debug_assert!(!ROOT_ENV.is_empty());

    if let Ok(root) = std::env::var(ROOT_ENV) {
        Ok(std::path::PathBuf::from(root))
    } else {
        Ok(seaglass_script_tools::paths::current_repo_root()?)
    }
}
