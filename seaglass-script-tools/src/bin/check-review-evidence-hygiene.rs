#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const FAILURE_EXIT_CODE: u8 = 1;

fn main() -> std::process::ExitCode {
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => match seaglass_script_tools::paths::current_repo_root() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(FAILURE_EXIT_CODE);
            }
        },
    };
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!seaglass_script_tools::review_evidence_hygiene::success_message().is_empty());

    match seaglass_script_tools::review_evidence_hygiene::check(&repo_root) {
        Ok(report) => {
            println!(
                "{}: active_changes={} review_indexes={} hygiene_doc={}",
                seaglass_script_tools::review_evidence_hygiene::success_message(),
                report.active_changes_checked,
                report.review_indexes_checked,
                report.hygiene_doc
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}
