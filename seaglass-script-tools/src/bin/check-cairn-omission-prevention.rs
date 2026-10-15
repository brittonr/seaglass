#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::cairn::omission::prevention as cairn_omission_prevention;
use seaglass_script_tools::paths;

const GENERAL_FAILURE_EXIT_CODE: u8 = 1;

fn main() -> std::process::ExitCode {
    let repo_root = match std::env::var_os("ROOT") {
        Some(root) => std::path::PathBuf::from(root),
        None => match paths::current_repo_root() {
            Ok(root) => root,
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE);
            }
        },
    };
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!cairn_omission_prevention::success_message().is_empty());

    match cairn_omission_prevention::check(&repo_root) {
        Ok(report) => {
            println!(
                "{}: active_changes={} task_files={} design_files={} metrics_doc={}",
                cairn_omission_prevention::success_message(),
                report.active_changes_checked,
                report.task_files_checked,
                report.design_files_checked,
                report.metrics_doc
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}
