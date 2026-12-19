#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const ROOT_ENV: &str = "ROOT";
const USAGE: &str = "usage: check-example-surface-classification";

fn main() {
    debug_assert!(!USAGE.is_empty());
    debug_assert!(!ROOT_ENV.is_empty());

    let args = std::env::args().skip(1).collect::<Vec<_>>();
    debug_assert!(args.iter().all(|arg| !arg.contains('\0')));
    if !args.is_empty() {
        eprintln!("{USAGE}");
        std::process::exit(1);
    }

    let repo_root = resolve_repo_root().unwrap_or_else(|error| {
        eprintln!("failed to resolve repository root: {error}");
        std::process::exit(1);
    });
    debug_assert!(!repo_root.as_os_str().is_empty());
    match seaglass_script_tools::example::surface::classification::run_check(&repo_root) {
        Ok(report) => {
            debug_assert_eq!(report.discovered_surfaces, report.manifest_entries);
            debug_assert!(report.public_surfaces > 0);
            debug_assert!(report.test_like_diagnostics > 0);
            println!(
                "example surface classification valid: discovered={} manifest={} classes={} statuses={} public={} internal={} diagnostic={} legacy={} generated={} test-like-diagnostics={}",
                report.discovered_surfaces,
                report.manifest_entries,
                report.class_count,
                report.status_count,
                report.public_surfaces,
                report.internal_surfaces,
                report.diagnostic_surfaces,
                report.legacy_surfaces,
                report.generated_surfaces,
                report.test_like_diagnostics
            );
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    debug_assert!(!ROOT_ENV.is_empty());

    if let Ok(root) = std::env::var(ROOT_ENV) {
        Ok(std::path::PathBuf::from(root))
    } else {
        Ok(seaglass_script_tools::paths::current_repo_root()?)
    }
}
