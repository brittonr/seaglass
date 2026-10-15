use super::*;
use crate::visual::regression::ergonomics;

const CODEGEN_PACKAGE: &str = "seaglass-nickel-codegen";
const CONSTANTS_PACKAGE: &str = "seaglass-constants";
const BOMBADIL_PROGRAM: &str = "bombadil";
const LOCAL_WEB_ORIGIN: &str = "http://localhost:8080";
const VISUAL_CAPTURES_PATH: &str = "tests/visual/captures";
const VISUAL_BASELINES_PATH: &str = "tests/visual/baselines";
const VISUAL_PNG_EXTENSION: &str = "png";
const UPDATE_VISUAL_BASELINES_USAGE: &str = "Usage: scripts/update_visual_baselines.sh [--dry-run|--execute] --baseline <name> [--baseline <name> ...]\n\nDry-run is the default. Broad updates such as --all are rejected; select each expected baseline explicitly.";

pub fn generate_constants_main() -> Result<()> {
    debug_assert!(CODEGEN_PACKAGE.starts_with("seaglass-"));
    debug_assert!(CONSTANTS_PACKAGE.starts_with("seaglass-"));

    if self_test("generate-constants") {
        return Ok(());
    }
    let repo = project_root()?;
    println!("Building codegen binary...");
    command_status_in(
        &repo,
        "cargo",
        &[
            "build",
            "-p",
            CODEGEN_PACKAGE,
            "--bin",
            "seaglass-codegen",
            "--quiet",
        ],
    )?;
    println!("Running codegen...");
    command_status_in(
        &repo,
        "cargo",
        &[
            "run",
            "-p",
            CODEGEN_PACKAGE,
            "--bin",
            "seaglass-codegen",
            "--quiet",
        ],
    )?;
    println!("Verifying compilation...");
    command_status_in(
        &repo,
        "cargo",
        &["check", "-p", CONSTANTS_PACKAGE, "--quiet"],
    )?;
    println!("Done. Generated constants are in seaglass-constants/src/generated/");
    Ok(())
}

pub fn visual_regression_main() -> Result<()> {
    if self_test("visual-regression") {
        return Ok(());
    }
    let port = std::env::var("SEAGLASS_OMP_BROWSER_PORT").unwrap_or_else(|_| "8234".to_string());
    let url = format!("http://127.0.0.1:{port}/v1/tabs");
    let ready = std::process::Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--max-time", "5", &url])
        .output()?;
    if !ready.status.success()
        || serde_json::from_slice::<serde_json::Value>(&ready.stdout)
            .ok()
            .and_then(|body| body.get("tabs")?.as_array().cloned())
            .is_none()
    {
        return Err(Error::Message(format!(
            "OMP browser bridge unavailable at {url}; run this script as a child of runOmpBrowserRail in active OMP JavaScript Eval"
        )));
    }
    let repo = project_root()?;
    let mut command = std::process::Command::new("cargo");
    command.current_dir(repo).args([
        "nextest",
        "run",
        "-p",
        "seaglass-test-harness",
        "-E",
        "test(visual_) & not(binary(postgres_live) | binary(s3_live) | binary(http_webhook_live))",
        "--run-ignored",
        "all",
        "--build-jobs",
        "1",
    ]);
    command.args(std::env::args().skip(1));
    command_status(command)
}

pub fn run_bombadil_main() -> Result<()> {
    debug_assert!(BOMBADIL_PROGRAM.starts_with('b'));
    debug_assert!(LOCAL_WEB_ORIGIN.starts_with("http://"));

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--self-test") {
        println!("run-bombadil self-test ok");
        return Ok(());
    }
    let repo = project_root()?;
    let origin = LOCAL_WEB_ORIGIN;
    let status = std::process::Command::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}", origin])
        .output()?;
    if !String::from_utf8_lossy(&status.stdout).contains("200") {
        return Err(Error::Message(format!(
            "ERROR: seaglass-web not running at {origin}\nStart it with: dx serve --package seaglass-web --port 8080"
        )));
    }
    if !command_exists("bombadil") {
        return Err(Error::Message(
            "ERROR: bombadil not found. Enter the devshell first.".to_string(),
        ));
    }
    let output = repo.join("target/bombadil-results");
    std::fs::create_dir_all(&output)?;
    let duration_secs = std::env::var("DURATION").unwrap_or_else(|_| "60".to_string());
    println!("Running Bombadil against {origin} for {duration_secs}s...");
    println!("Output: {}", output.display());
    let mut bombadil_args = vec![
        "test".to_string(),
        origin.to_string(),
        "seaglass-web/tests/bombadil_spec.ts".to_string(),
        "--output-path".to_string(),
        output.display().to_string(),
        "--headless".to_string(),
        "--exit-on-violation".to_string(),
        "--width".to_string(),
        "1280".to_string(),
        "--height".to_string(),
        "800".to_string(),
    ];
    if args.first().is_some_and(|arg| arg == "--headed") {
        bombadil_args.retain(|arg| arg != "--headless");
    }
    let status = std::process::Command::new("timeout")
        .arg(duration_secs)
        .arg(BOMBADIL_PROGRAM)
        .args(bombadil_args)
        .status()?;
    if status.success() {
        Ok(())
    } else if status.code() == Some(124) {
        println!("Bombadil completed (timeout reached — this is normal)");
        Ok(())
    } else {
        Err(Error::CommandFailed {
            program: "bombadil".to_string(),
            status: status.code().unwrap_or(1),
        })
    }
}

pub fn update_visual_baselines_main() -> Result<()> {
    debug_assert!(std::path::Path::new(VISUAL_CAPTURES_PATH)
        .components()
        .next()
        .is_some());
    debug_assert!(std::path::Path::new(VISUAL_BASELINES_PATH)
        .components()
        .next()
        .is_some());

    if self_test("update-visual-baselines") {
        return Ok(());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{UPDATE_VISUAL_BASELINES_USAGE}");
        return Ok(());
    }

    let parsed = ergonomics::parse_approval_args(&args).map_err(update_visual_baselines_error)?;
    let repo = project_root()?;
    let captures = repo.join(VISUAL_CAPTURES_PATH);
    if !captures.is_dir() {
        return Err(Error::Message(
            "No captures found in tests/visual/captures\nRun visual_regression.sh --capture first."
                .to_string(),
        ));
    }

    let capture_files = visual_capture_file_names(&captures)?;
    let plan = ergonomics::plan_baseline_approval(ergonomics::ApprovalRequest {
        mode: parsed.mode,
        requested_baselines: &parsed.requested_baselines,
        capture_files: &capture_files,
        facts: ergonomics::VISUAL_CAPTURE_FACTS,
        captures_dir: ergonomics::default_captures_dir(),
        baselines_dir: ergonomics::default_baselines_dir(),
    })
    .map_err(update_visual_baselines_error)?;

    println!("{}", ergonomics::render_approval_plan(&plan));
    match plan.mode {
        ergonomics::ApprovalMode::DryRun => {
            println!("No files updated. Re-run with --execute after reviewing the exact plan.");
            Ok(())
        }
        ergonomics::ApprovalMode::Execute => execute_visual_baseline_plan(&repo, &plan),
    }
}

fn visual_capture_file_names(captures: &std::path::Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(captures)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        if entry.path().extension() != Some(std::ffi::OsStr::new(VISUAL_PNG_EXTENSION)) {
            continue;
        }
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

fn execute_visual_baseline_plan(
    repo: &std::path::Path,
    plan: &ergonomics::ApprovalPlan,
) -> Result<()> {
    debug_assert!(matches!(plan.mode, ergonomics::ApprovalMode::Execute));
    std::fs::create_dir_all(repo.join(VISUAL_BASELINES_PATH))?;
    for update in &plan.updates {
        std::fs::copy(
            repo.join(&update.capture_path),
            repo.join(&update.baseline_path),
        )?;
        println!("Updated {}", update.baseline_path);
    }
    println!(
        "\nUpdated {} baseline(s). Review with: git diff --stat",
        plan.updates.len()
    );
    println!("Commit when ready.");
    Ok(())
}

fn update_visual_baselines_error(error: ergonomics::ApprovalDiagnostic) -> Error {
    Error::Message(format!("{error}\n{UPDATE_VISUAL_BASELINES_USAGE}"))
}
