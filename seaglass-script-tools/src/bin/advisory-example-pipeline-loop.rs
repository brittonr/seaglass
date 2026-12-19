const FAILURE_EXIT_CODE: u8 = 1;
const SHELL: &str = "sh";
const SHELL_COMMAND_FLAG: &str = "-c";
const EXAMPLE_PIPELINES_DIR: &str = "examples/pipelines";
const NICKEL_FILE_EXTENSION: &str = "ncl";
const MAX_EXAMPLE_PIPELINE_SCAN_COUNT: usize = 512;

type AdvisoryAction = seaglass_script_tools::advisory_example_pipeline_loop::Action;
type ExampleFixtureScan = seaglass_script_tools::advisory_example_pipeline_loop::ExampleFixtureScan;

fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let action = match seaglass_script_tools::advisory_example_pipeline_loop::plan(&args) {
        Ok(action) => action,
        Err(error) => {
            eprintln!("advisory-example-pipeline-loop failed: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT_CODE);
        }
    };
    match run_action(action) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("advisory-example-pipeline-loop failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run_action(
    action: AdvisoryAction,
) -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    match action {
        AdvisoryAction::Print(text) => {
            println!("{text}");
            Ok(std::process::ExitCode::SUCCESS)
        }
        AdvisoryAction::PrintCandidateGuide => print_candidate_guide(),
        AdvisoryAction::Execute(commands) => execute_commands(&commands),
    }
}

fn print_candidate_guide() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let scans = read_example_pipeline_scans()?;
    println!(
        "{}",
        seaglass_script_tools::advisory_example_pipeline_loop::render_candidate_guide(&scans)
    );
    Ok(std::process::ExitCode::SUCCESS)
}

fn read_example_pipeline_scans() -> Result<Vec<ExampleFixtureScan>, Box<dyn std::error::Error>> {
    debug_assert!(!EXAMPLE_PIPELINES_DIR.is_empty());
    debug_assert!(!NICKEL_FILE_EXTENSION.is_empty());
    debug_assert!(MAX_EXAMPLE_PIPELINE_SCAN_COUNT > 0);

    let mut scans = Vec::new();
    let entries = std::fs::read_dir(EXAMPLE_PIPELINES_DIR).map_err(|source| {
        std::io::Error::new(
            source.kind(),
            format!("could not read {EXAMPLE_PIPELINES_DIR}: {source}"),
        )
    })?;
    for entry_result in entries {
        let entry = entry_result?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some(NICKEL_FILE_EXTENSION) {
            continue;
        }
        let contents = std::fs::read_to_string(&path).map_err(|source| {
            std::io::Error::new(
                source.kind(),
                format!(
                    "could not read example pipeline {}: {source}",
                    path.display()
                ),
            )
        })?;
        if scans.len() >= MAX_EXAMPLE_PIPELINE_SCAN_COUNT {
            return Err(format!(
                "too many example pipeline fixtures; cap is {MAX_EXAMPLE_PIPELINE_SCAN_COUNT}"
            )
            .into());
        }
        scans.push(ExampleFixtureScan::new(
            path.to_string_lossy().into_owned(),
            contents,
        ));
    }
    scans.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(scans)
}

fn execute_commands(
    commands: &[String],
) -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    for command in commands {
        println!("$ {command}");
        let status = std::process::Command::new(SHELL)
            .arg(SHELL_COMMAND_FLAG)
            .arg(command)
            .status()?;
        if !status.success() {
            return Ok(std::process::ExitCode::from(FAILURE_EXIT_CODE));
        }
    }
    Ok(std::process::ExitCode::SUCCESS)
}
