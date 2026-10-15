#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::function_length,
        tigerstyle::too_many_parameters,
        tigerstyle::assertion_density,
        tigerstyle::renamed_imports,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::ambiguous_params,
        tigerstyle::numeric_units,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fallible_int_fallback,
        tigerstyle::sentinel_fallback,
        tigerstyle::catch_all_on_enum,
        tigerstyle::no_panic,
        tigerstyle::no_unwrap,
        tigerstyle::usize_in_public_api,
        tigerstyle::bool_naming,
        tigerstyle::multi_lock_ordering,
        tigerstyle::raw_arithmetic_overflow,
        tigerstyle::explicit_defaults,
        tigerstyle::compound_assertion,
        tigerstyle::unbounded_loop,
        tigerstyle::drop_must_use,
        tigerstyle::unchecked_division,
        tigerstyle::no_recursion,
        tigerstyle::ignored_result,
        tigerstyle::ambient_clock,
        tigerstyle::unchecked_narrowing,
        tigerstyle::magic_number,
        tigerstyle::module_file_count,
        tigerstyle::clone_then_borrow,
        tigerstyle::compound_condition,
        tigerstyle::platform_dependent_cast,
        reason = "scheduled rail runner is an imperative repository shell around pure scheduling plans"
    )
)]

use seaglass_script_tools::browser::e2e::scheduling::{
    render_scheduled_rail_coverage, render_scheduled_rail_report, ExecutionMode,
    ScheduledRailGroup, ScheduledRailOptions, ScheduledRailPlan,
};
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitStatus};

const ARTIFACT_DIR_FLAG: &str = "--artifact-dir";
const DRY_RUN_FLAG: &str = "--dry-run";
const EXECUTE_FLAG: &str = "--execute";
const EXPECTED_TEST_FLAG: &str = "--expected-test";
const INCLUDE_LIVE_FLAG: &str = "--include-live";
const SUCCESS_EXIT_CODE: i32 = 0;
const FAILURE_EXIT_CODE: i32 = 1;
const APP_SERVE_SCRIPT: &str = "scripts/serve-app.sh";
const APP_STOP_ARG: &str = "--stop";
const APP_DAEMON_ARG: &str = "--daemon";
const PRECLEAN_LOG: &str = "preclean.log";
const STARTUP_LOG: &str = "startup.log";
const TEARDOWN_LOG: &str = "teardown.log";
const TEARDOWN_STATUS: &str = "teardown-status.txt";
const PRECONDITIONS_FILE: &str = "preconditions.txt";
const COMMAND_FILE: &str = "command.txt";
const STATUS_PLANNED: &str = "planned";
const STATUS_STARTED: &str = "started";
const STATUS_DRY_RUN: &str = "dry-run";
const STATUS_PASS: &str = "pass";
const STATUS_FAIL: &str = "fail";
const MARKER_PENDING: &str = "pending";
const MARKER_NOT_STARTED: &str = "not-started";
const MARKER_STARTED: &str = "started";
const MARKER_FINISHED: &str = "finished";
const PHASE_PRECLEAN: &str = "preclean";
const PHASE_STARTUP: &str = "startup";
const PHASE_TEARDOWN: &str = "teardown";
const RETRIES_FILE: &str = "retries.jsonl";
const TIMINGS_FILE: &str = "timings.jsonl";
const CARGO_TARGET_DIR_ENV: &str = "CARGO_TARGET_DIR";
const RUSTC_WRAPPER_ENV: &str = "RUSTC_WRAPPER";
const RETRY_JSONL_ENV: &str = "SEAGLASS_RETRY_JSONL";
const TIMING_JSONL_ENV: &str = "SEAGLASS_TIMING_JSONL";
const TARGET_DIR_VALUE: &str = "target";

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliOptions {
    execute: bool,
    plan_options: ScheduledRailOptions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExecutionGroups {
    parallel: Vec<ScheduledRailGroup>,
    serial: Vec<ScheduledRailGroup>,
}

fn main() {
    let cli = parse_args(std::env::args().skip(1)).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });
    let repo_root = std::env::current_dir().unwrap_or_else(|error| {
        eprintln!("failed to resolve current directory: {error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });
    let plan = seaglass_script_tools::browser::e2e::scheduling::plan_scheduled_rail(
        &repo_root,
        cli.plan_options,
    )
    .unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });

    write_plan_artifacts(&repo_root, &plan, cli.execute).unwrap_or_else(|error| {
        eprintln!("failed to write scheduled rail artifacts: {error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });
    println!("{}", render_scheduled_rail_report(&plan));

    if cli.execute {
        let status = execute_plan(&repo_root, &plan).unwrap_or_else(|error| {
            eprintln!("scheduled rail execution failed: {error}");
            FAILURE_EXIT_CODE
        });
        std::process::exit(status);
    }
    std::process::exit(SUCCESS_EXIT_CODE);
}

fn parse_args<I>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = String>,
{
    let mut execute = false;
    let mut plan_options = ScheduledRailOptions::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            DRY_RUN_FLAG => execute = false,
            EXECUTE_FLAG => execute = true,
            INCLUDE_LIVE_FLAG => plan_options.include_live = true,
            ARTIFACT_DIR_FLAG => {
                plan_options.artifact_dir = iter
                    .next()
                    .ok_or_else(|| format!("{ARTIFACT_DIR_FLAG} requires a value"))?;
            }
            EXPECTED_TEST_FLAG => {
                plan_options.expected_tests.push(
                    iter.next()
                        .ok_or_else(|| format!("{EXPECTED_TEST_FLAG} requires a value"))?,
                );
            }
            other => return Err(format!("unsupported scheduled rail argument: {other}")),
        }
    }
    Ok(CliOptions {
        execute,
        plan_options,
    })
}

fn write_plan_artifacts(
    repo_root: &Path,
    plan: &ScheduledRailPlan,
    execute: bool,
) -> std::io::Result<()> {
    let artifact_dir = repo_root.join(&plan.artifact_dir);
    std::fs::create_dir_all(&artifact_dir)?;
    std::fs::write(
        repo_root.join(&plan.report_path),
        render_scheduled_rail_report(plan),
    )?;
    std::fs::write(
        repo_root.join(&plan.coverage_path),
        render_scheduled_rail_coverage(plan),
    )?;
    let json = serde_json::to_string_pretty(plan).map_err(std::io::Error::other)?;
    std::fs::write(repo_root.join(&plan.plan_json_path), json)?;
    for group in &plan.groups {
        write_group_artifacts(repo_root, group, execute)?;
    }
    Ok(())
}

fn write_group_artifacts(
    repo_root: &Path,
    group: &ScheduledRailGroup,
    execute: bool,
) -> std::io::Result<()> {
    let group_dir = repo_root
        .join(&group.log_path)
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "group log path has no parent",
            )
        })?;
    std::fs::create_dir_all(&group_dir)?;
    std::fs::write(group_dir.join(COMMAND_FILE), shell_join(&group.command))?;
    std::fs::write(repo_root.join(&group.tests_path), group.tests.join("\n"))?;
    let (status, start_marker, end_marker) = if execute {
        (STATUS_PLANNED, MARKER_PENDING, MARKER_PENDING)
    } else {
        (STATUS_DRY_RUN, MARKER_NOT_STARTED, MARKER_NOT_STARTED)
    };
    write_group_status(
        &repo_root.join(&group.status_path),
        status,
        None,
        start_marker,
        end_marker,
    )?;
    Ok(())
}

fn require_omp_browser() -> std::io::Result<()> {
    let port = std::env::var("SEAGLASS_OMP_BROWSER_PORT").unwrap_or_else(|_| "8234".to_string());
    let url = format!("http://127.0.0.1:{port}/v1/tabs");
    let output = Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--max-time", "5", &url])
        .output()?;
    let healthy = output.status.success()
        && serde_json::from_slice::<serde_json::Value>(&output.stdout)
            .ok()
            .and_then(|body| body.get("tabs")?.as_array().cloned())
            .is_some();
    if healthy {
        Ok(())
    } else {
        Err(std::io::Error::other(format!(
            "OMP browser bridge unavailable at {url}; in OMP JavaScript Eval load %load ./scripts/omp-browser-bridge.js and run await runOmpBrowserRail({{ command: ['./scripts/run-scheduled-browser-ui-rail.sh', '--execute'] }})"
        )))
    }
}

fn execute_plan(repo_root: &Path, plan: &ScheduledRailPlan) -> std::io::Result<i32> {
    let artifact_dir = repo_root.join(&plan.artifact_dir);
    require_omp_browser()?;
    let preconditions_path = artifact_dir.join(PRECONDITIONS_FILE);
    std::fs::write(&preconditions_path, "")?;

    let preclean_command = app_command_display(&[APP_STOP_ARG]);
    let preclean_status =
        run_app_command(repo_root, &[APP_STOP_ARG], &artifact_dir.join(PRECLEAN_LOG));
    match preclean_status {
        Ok(status) => append_precondition_status(
            &preconditions_path,
            PHASE_PRECLEAN,
            &preclean_command,
            status,
        )?,
        Err(error) => {
            append_precondition_error(
                &preconditions_path,
                PHASE_PRECLEAN,
                &preclean_command,
                &error.to_string(),
            )?;
            write_log_line(
                &artifact_dir.join(PRECLEAN_LOG),
                &format!("preclean ignored: {error}\n"),
            )?;
        }
    }

    let startup_command = app_command_display(&[APP_DAEMON_ARG]);
    let startup_status = run_app_command(
        repo_root,
        &[APP_DAEMON_ARG],
        &artifact_dir.join(STARTUP_LOG),
    )?;
    append_precondition_status(
        &preconditions_path,
        PHASE_STARTUP,
        &startup_command,
        startup_status,
    )?;
    if !startup_status.success() {
        write_teardown(repo_root, &artifact_dir)?;
        return Ok(FAILURE_EXIT_CODE);
    }

    let execution_groups = execution_groups(&plan.groups);
    let parallel_status =
        run_parallel_groups(repo_root, &artifact_dir, &execution_groups.parallel)?;
    let serial_status = run_serial_groups(repo_root, &artifact_dir, &execution_groups.serial)?;
    write_teardown(repo_root, &artifact_dir)?;
    Ok(merge_status(parallel_status, serial_status))
}

fn execution_groups(groups: &[ScheduledRailGroup]) -> ExecutionGroups {
    let mut parallel = Vec::new();
    let mut serial = Vec::new();
    for group in groups {
        match group.execution {
            ExecutionMode::Parallel => parallel.push(group.clone()),
            ExecutionMode::Serial => serial.push(group.clone()),
        }
    }
    ExecutionGroups { parallel, serial }
}

fn run_parallel_groups(
    repo_root: &Path,
    artifact_dir: &Path,
    groups: &[ScheduledRailGroup],
) -> std::io::Result<i32> {
    let results = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for group in groups {
            let repo_root = repo_root.to_path_buf();
            let artifact_dir = artifact_dir.to_path_buf();
            let group = group.clone();
            handles.push(scope.spawn(move || run_group(&repo_root, &artifact_dir, &group)));
        }
        handles
            .into_iter()
            .map(|handle| handle.join())
            .collect::<Vec<_>>()
    });
    let mut final_status = SUCCESS_EXIT_CODE;
    for result in results {
        let status = match result {
            Ok(group_status) => group_status?,
            Err(_) => FAILURE_EXIT_CODE,
        };
        final_status = merge_status(final_status, status);
    }
    Ok(final_status)
}

fn run_serial_groups(
    repo_root: &Path,
    artifact_dir: &Path,
    groups: &[ScheduledRailGroup],
) -> std::io::Result<i32> {
    let mut final_status = SUCCESS_EXIT_CODE;
    for group in groups {
        let status = run_group(repo_root, artifact_dir, group)?;
        final_status = merge_status(final_status, status);
    }
    Ok(final_status)
}

fn merge_status(left: i32, right: i32) -> i32 {
    if left == SUCCESS_EXIT_CODE && right == SUCCESS_EXIT_CODE {
        SUCCESS_EXIT_CODE
    } else {
        FAILURE_EXIT_CODE
    }
}

fn run_app_command(
    repo_root: &Path,
    args: &[&str],
    log_path: &Path,
) -> std::io::Result<ExitStatus> {
    let output = Command::new(repo_root.join(APP_SERVE_SCRIPT))
        .current_dir(repo_root)
        .args(args)
        .output()?;
    write_output(log_path, &output)?;
    Ok(output.status)
}

fn run_group(
    repo_root: &Path,
    artifact_dir: &Path,
    group: &ScheduledRailGroup,
) -> std::io::Result<i32> {
    let status_path = repo_root.join(&group.status_path);
    write_group_status(
        &status_path,
        STATUS_STARTED,
        None,
        MARKER_STARTED,
        MARKER_PENDING,
    )?;
    let Some((program, args)) = group.command.split_first() else {
        write_group_status(
            &status_path,
            STATUS_FAIL,
            Some(FAILURE_EXIT_CODE),
            MARKER_STARTED,
            MARKER_FINISHED,
        )?;
        return Ok(FAILURE_EXIT_CODE);
    };
    let output = Command::new(program)
        .current_dir(repo_root)
        .args(args)
        .arg("--build-jobs")
        .arg("1")
        .env(CARGO_TARGET_DIR_ENV, TARGET_DIR_VALUE)
        .env(RUSTC_WRAPPER_ENV, "")
        .env(RETRY_JSONL_ENV, artifact_dir.join(RETRIES_FILE))
        .env(TIMING_JSONL_ENV, artifact_dir.join(TIMINGS_FILE))
        .output()?;
    write_output(&repo_root.join(&group.log_path), &output)?;
    let status = exit_code(output.status);
    let status_label = if status == SUCCESS_EXIT_CODE {
        STATUS_PASS
    } else {
        STATUS_FAIL
    };
    write_group_status(
        &status_path,
        status_label,
        Some(status),
        MARKER_STARTED,
        MARKER_FINISHED,
    )?;
    Ok(status)
}

fn write_group_status(
    path: &Path,
    status: &str,
    exit_code: Option<i32>,
    start_marker: &str,
    end_marker: &str,
) -> std::io::Result<()> {
    let mut lines = vec![
        format!("status={status}"),
        format!("start_marker={start_marker}"),
        format!("end_marker={end_marker}"),
    ];
    if let Some(code) = exit_code {
        lines.push(format!("exit_code={code}"));
    }
    std::fs::write(path, format!("{}\n", lines.join("\n")))
}

fn write_teardown(repo_root: &Path, artifact_dir: &Path) -> std::io::Result<()> {
    let command = app_command_display(&[APP_STOP_ARG]);
    let status = run_app_command(repo_root, &[APP_STOP_ARG], &artifact_dir.join(TEARDOWN_LOG))?;
    append_precondition_status(
        &artifact_dir.join(PRECONDITIONS_FILE),
        PHASE_TEARDOWN,
        &command,
        status,
    )?;
    let label = if status.success() {
        STATUS_PASS
    } else {
        STATUS_FAIL
    };
    std::fs::write(
        artifact_dir.join(TEARDOWN_STATUS),
        format!("teardown={label}\n"),
    )
}

fn app_command_display(args: &[&str]) -> String {
    let mut command = vec![APP_SERVE_SCRIPT.to_string()];
    command.extend(args.iter().map(|arg| (*arg).to_string()));
    shell_join(&command)
}

fn append_precondition_status(
    path: &Path,
    phase: &str,
    command: &str,
    status: ExitStatus,
) -> std::io::Result<()> {
    let label = if status.success() {
        STATUS_PASS
    } else {
        STATUS_FAIL
    };
    append_precondition_line(
        path,
        &format!(
            "phase={phase}\ncommand={command}\nstatus={label}\nexit_code={}\n",
            exit_code(status)
        ),
    )
}

fn append_precondition_error(
    path: &Path,
    phase: &str,
    command: &str,
    error: &str,
) -> std::io::Result<()> {
    append_precondition_line(
        path,
        &format!("phase={phase}\ncommand={command}\nstatus={STATUS_FAIL}\nerror={error}\n"),
    )
}

fn append_precondition_line(path: &Path, line: &str) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")
}

fn write_output(path: &Path, output: &std::process::Output) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::File::create(path)?;
    file.write_all(&output.stdout)?;
    file.write_all(&output.stderr)?;
    Ok(())
}

fn write_log_line(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, line)
}

fn exit_code(status: ExitStatus) -> i32 {
    status.code().unwrap_or(FAILURE_EXIT_CODE)
}

fn shell_join(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if arg.chars().all(is_shell_safe_char) {
                arg.clone()
            } else {
                format!("'{}'", arg.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_shell_safe_char(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, '-' | '_' | '.' | '/' | ':' | '=' | '+')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_defaults_to_dry_run() {
        let args: Vec<String> = Vec::new();

        let options = parse_args(args).expect("args parse");

        assert!(!options.execute);
        assert!(!options.plan_options.include_live);
    }

    #[test]
    fn parse_args_accepts_execute_include_live_and_artifacts() {
        let options = parse_args(vec![
            EXECUTE_FLAG.to_string(),
            INCLUDE_LIVE_FLAG.to_string(),
            ARTIFACT_DIR_FLAG.to_string(),
            "target/custom-scheduled".to_string(),
            EXPECTED_TEST_FLAG.to_string(),
            "interaction_add_node".to_string(),
        ])
        .expect("args parse");

        assert!(options.execute);
        assert!(options.plan_options.include_live);
        assert_eq!(options.plan_options.artifact_dir, "target/custom-scheduled");
        assert_eq!(
            options.plan_options.expected_tests,
            vec!["interaction_add_node".to_string()]
        );
    }

    #[test]
    fn parse_args_rejects_missing_artifact_value() {
        let error = parse_args(vec![ARTIFACT_DIR_FLAG.to_string()]).expect_err("missing value");

        assert!(error.contains(ARTIFACT_DIR_FLAG));
    }

    #[test]
    fn shell_join_quotes_filter_expression() {
        let joined = shell_join(&[
            "cargo".to_string(),
            "nextest".to_string(),
            "test(a) | test(b)".to_string(),
        ]);

        assert!(joined.contains("'test(a) | test(b)'"));
    }

    #[test]
    fn execution_groups_partition_parallel_and_serial() {
        let groups = vec![
            group("parallel-fresh-tab", ExecutionMode::Parallel),
            group("serial-storage", ExecutionMode::Serial),
        ];

        let partitioned = execution_groups(&groups);

        assert_eq!(
            partitioned.parallel.len(),
            groups
                .iter()
                .filter(|group| group.execution == ExecutionMode::Parallel)
                .count()
        );
        assert_eq!(
            partitioned.serial.len(),
            groups
                .iter()
                .filter(|group| group.execution == ExecutionMode::Serial)
                .count()
        );
        assert_eq!(partitioned.parallel[0].id, "parallel-fresh-tab");
        assert_eq!(partitioned.serial[0].id, "serial-storage");
    }

    #[test]
    fn merge_status_preserves_any_failure() {
        assert_eq!(
            merge_status(SUCCESS_EXIT_CODE, SUCCESS_EXIT_CODE),
            SUCCESS_EXIT_CODE
        );
        assert_eq!(
            merge_status(SUCCESS_EXIT_CODE, FAILURE_EXIT_CODE),
            FAILURE_EXIT_CODE
        );
        assert_eq!(
            merge_status(FAILURE_EXIT_CODE, SUCCESS_EXIT_CODE),
            FAILURE_EXIT_CODE
        );
    }

    fn group(id: &str, execution: ExecutionMode) -> ScheduledRailGroup {
        ScheduledRailGroup {
            id: id.to_string(),
            execution,
            reason: "fixture".to_string(),
            command: vec!["cargo".to_string()],
            command_display: "cargo".to_string(),
            log_path: format!("target/fixture/{id}/nextest.log"),
            status_path: format!("target/fixture/{id}/status.txt"),
            tests_path: format!("target/fixture/{id}/tests.txt"),
            tests: vec![format!("{id}_test")],
        }
    }
}
