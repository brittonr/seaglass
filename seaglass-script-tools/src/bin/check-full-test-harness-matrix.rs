#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const METADATA_ONLY_FLAG: &str = "--metadata-only";
const REPORT_FLAG: &str = "--report";
const MODEL_FLAG: &str = "--model";
const HELP_FLAG: &str = "--help";
const USAGE: &str = "usage: check-full-test-harness-matrix [--metadata-only|--report|--model]";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    Summary,
    Report,
    Model,
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    debug_assert!(!METADATA_ONLY_FLAG.is_empty());
    debug_assert!(args.iter().all(|arg| !arg.contains('\0')));
    let mode = parse_mode(&args).unwrap_or_else(|| {
        eprintln!("{USAGE}");
        std::process::exit(1);
    });
    if matches!(args.as_slice(), [flag] if flag == HELP_FLAG) {
        println!("{USAGE}");
        return;
    }

    let repo_root = resolve_repo_root().unwrap_or_else(|error| {
        eprintln!("failed to resolve repository root: {error}");
        std::process::exit(1);
    });
    match seaglass_script_tools::full_test_harness_matrix::run_analysis(&repo_root) {
        Ok(analysis) => render_success(mode, &analysis),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn parse_mode(args: &[String]) -> Option<OutputMode> {
    match args {
        [] => Some(OutputMode::Summary),
        [flag] if flag == METADATA_ONLY_FLAG => Some(OutputMode::Summary),
        [flag] if flag == REPORT_FLAG => Some(OutputMode::Report),
        [flag] if flag == MODEL_FLAG => Some(OutputMode::Model),
        [flag] if flag == HELP_FLAG => Some(OutputMode::Summary),
        _ => None,
    }
}

fn render_success(
    mode: OutputMode,
    analysis: &seaglass_script_tools::full_test_harness_matrix::Analysis,
) {
    match mode {
        OutputMode::Summary => {
            println!(
                "full test harness matrix valid: workspace-members={} workspace-areas={} required-matrix-tokens={} policy-fingerprint-algorithm={} policy-fingerprint-domain={} policy-fingerprint-digest={}",
                analysis.report.workspace_members,
                analysis.report.workspace_areas,
                analysis.report.required_matrix_tokens,
                analysis.policy_fingerprint.algorithm,
                analysis.policy_fingerprint.domain,
                analysis.policy_fingerprint.digest
            );
        }
        OutputMode::Report => {
            println!(
                "{}",
                seaglass_script_tools::full_test_harness_matrix::render_selection_report(
                    &analysis.selection_model
                )
            );
        }
        OutputMode::Model => {
            println!(
                "{}",
                seaglass_script_tools::full_test_harness_matrix::render_selection_model(
                    &analysis.selection_model
                )
            );
        }
    }
}

fn resolve_repo_root() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    if let Ok(root) = std::env::var("ROOT") {
        Ok(std::path::PathBuf::from(root))
    } else {
        Ok(seaglass_script_tools::paths::current_repo_root()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn only_the_documented_modes_are_accepted() {
        // The README documents `--metadata-only`; the usage line documents every mode.
        assert_eq!(parse_mode(&args(&[])), Some(OutputMode::Summary));
        assert_eq!(parse_mode(&args(&[METADATA_ONLY_FLAG])), Some(OutputMode::Summary));
        assert_eq!(parse_mode(&args(&[REPORT_FLAG])), Some(OutputMode::Report));
        assert_eq!(parse_mode(&args(&[MODEL_FLAG])), Some(OutputMode::Model));
        assert_eq!(parse_mode(&args(&[HELP_FLAG])), Some(OutputMode::Summary));
        for refused in [
            args(&["--bogus"]),
            args(&[REPORT_FLAG, MODEL_FLAG]),
            args(&[METADATA_ONLY_FLAG, REPORT_FLAG]),
        ] {
            assert_eq!(parse_mode(&refused), None, "{refused:?}");
        }
    }
}
