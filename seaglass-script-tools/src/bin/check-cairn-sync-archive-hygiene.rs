#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_script_tools::cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;
use seaglass_script_tools::paths;

const REQUIRE_NO_ACTIVE_CHANGES_ARG: &str = "--require-no-active-changes";
const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const ARCHIVE_PREFIX_ARG: &str = "--archive-prefix";
const FLAG_STEP: usize = 1;
const OPTION_VALUE_OFFSET: usize = 1;
const OPTION_STEP: usize = 2;

fn main() -> std::process::ExitCode {
    let options = match options_from_args(std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE);
        }
    };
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
    debug_assert!(!cairn_sync_archive_hygiene::success_message().is_empty());

    match cairn_sync_archive_hygiene::check(&repo_root, &options) {
        Ok(report) => {
            println!(
                "{}: active_changes={} archives={} archive_specs={} accepted_specs={} materialized_requirements={} archived_tasks={}",
                cairn_sync_archive_hygiene::success_message(),
                report.active_change_count,
                report.archive_count,
                report.archive_spec_count,
                report.accepted_spec_count,
                report.materialized_requirement_count,
                report.archived_tasks_count
            );
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
        }
    }
}

fn options_from_args(args: Vec<String>) -> Result<cairn_sync_archive_hygiene::Options, String> {
    debug_assert!(!REQUIRE_NO_ACTIVE_CHANGES_ARG.is_empty());
    debug_assert!(!ARCHIVE_PREFIX_ARG.is_empty());

    let mut should_require_no_active_changes = false;
    let mut archive_name_prefix = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == REQUIRE_NO_ACTIVE_CHANGES_ARG {
            should_require_no_active_changes = true;
            index = index.saturating_add(FLAG_STEP);
        } else if arg == ARCHIVE_PREFIX_ARG {
            let Some(prefix) = args.get(index.saturating_add(OPTION_VALUE_OFFSET)) else {
                return Err(format!("{ARCHIVE_PREFIX_ARG} requires a value"));
            };
            archive_name_prefix = Some(prefix.clone());
            index = index.saturating_add(OPTION_STEP);
        } else {
            return Err(format!("unknown argument {arg}"));
        }
    }
    Ok(cairn_sync_archive_hygiene::Options {
        require_no_active_changes: should_require_no_active_changes,
        archive_name_prefix,
    })
}
