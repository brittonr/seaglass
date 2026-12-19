#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const ROOT_ENV: &str = "ROOT";
const USAGE: &str = "usage: check-example-fixture-coverage";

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
    match seaglass_script_tools::example::fixture::coverage::run_check(&repo_root) {
        Ok(report) => {
            debug_assert_eq!(report.discovered_fixtures, report.manifest_entries);
            debug_assert!(report.positive_fixtures > 0);
            debug_assert!(report.negative_fixtures > 0);
            debug_assert!(report.inventory_only_fixtures > 0);
            debug_assert!(report.executed_fixtures > 0);
            debug_assert!(report.expected_runtime_failures > 0);
            debug_assert!(report.output_exact_oracles > 0);
            debug_assert!(report.expected_runtime_failure_oracles > 0);
            println!(
                "example fixture coverage valid: discovered={} manifest={} coverage-kinds={} execution-kinds={} positive={} negative={} inventory-only={} executed={} expected-runtime-failures={} oracle-levels={} oracle-contract-only={} oracle-expected-runtime-failure={} oracle-inventory-only={} oracle-output-exact={} oracle-runtime-smoke={}",
                report.discovered_fixtures,
                report.manifest_entries,
                report.coverage_kinds,
                report.execution_kinds,
                report.positive_fixtures,
                report.negative_fixtures,
                report.inventory_only_fixtures,
                report.executed_fixtures,
                report.expected_runtime_failures,
                report.oracle_levels,
                report.contract_only_oracles,
                report.expected_runtime_failure_oracles,
                report.inventory_only_oracles,
                report.output_exact_oracles,
                report.runtime_smoke_oracles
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
