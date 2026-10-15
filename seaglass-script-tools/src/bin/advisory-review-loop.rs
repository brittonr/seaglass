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
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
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
        tigerstyle::ignored_result,
        tigerstyle::ambient_clock,
        tigerstyle::unchecked_narrowing,
        tigerstyle::magic_number,
        tigerstyle::module_file_count,
        tigerstyle::clone_then_borrow,
        tigerstyle::compound_condition,
        tigerstyle::platform_dependent_cast,
        reason = "workspace Tiger Style rollout keeps script-tool shells explicit while targeted cleanup continues"
    )
)]

use std::collections::BTreeSet;
use std::ffi::OsStr;

use seaglass_script_tools::advisory_review::{
    build_artifacts, parse_policy, AdvisoryPolicy, DocumentSnapshot, RepositorySnapshot,
};

const DEFAULT_POLICY_PATH: &str = "advisory-review/generated/policy.json";
const DEFAULT_RECEIPT_FILE: &str = "advisory-review-loop.json";
const DEFAULT_MODE: &str = "dry-run";
const FAILURE_EXIT_CODE: u8 = 1;
const PACKET_FILE_EXTENSION: &str = "md";
const ARG_ROOT: &str = "--root";
const ARG_MODE: &str = "--mode";
const ARG_POLICY: &str = "--policy";
const ARG_WRITE_REPORT: &str = "--write-report";
const ARG_WRITE_PACKETS: &str = "--write-packets";
const ARG_WRITE_RECEIPT: &str = "--write-receipt";
const ARG_HELP: &str = "--help";
const GIT_STATUS_ARGS: [&str; 3] = ["status", "--short", "--untracked-files=all"];

#[derive(Debug)]
struct Args {
    root: Option<std::path::PathBuf>,
    mode: String,
    policy: std::path::PathBuf,
    write_report: Option<std::path::PathBuf>,
    write_packets: Option<std::path::PathBuf>,
    write_receipt: Option<std::path::PathBuf>,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("advisory-review-loop failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

// r[impl advisory-review.bounded-dry-run-loop]
fn run() -> Result<std::process::ExitCode, Box<dyn std::error::Error>> {
    let args = parse_args()?;
    let root = match args.root {
        Some(root) => root,
        None => seaglass_script_tools::paths::current_repo_root()?,
    };
    let policy_path = absolutize(&root, &args.policy);
    let policy_text = std::fs::read_to_string(&policy_path)?;
    let policy = parse_policy(&policy_text)?;
    let report_path = args.write_report.map_or_else(
        || root.join(&policy.default_report),
        |path| absolutize(&root, &path),
    );
    let packet_dir = args.write_packets.map_or_else(
        || root.join(&policy.default_packet_dir),
        |path| absolutize(&root, &path),
    );
    let receipt_path = args.write_receipt.map_or_else(
        || {
            root.join(&policy.loop_policy.receipt_dir)
                .join(DEFAULT_RECEIPT_FILE)
        },
        |path| absolutize(&root, &path),
    );
    let snapshot = read_snapshot(&root, &policy)?;
    let report_display = seaglass_script_tools::paths::normalize_relative_path(&root, &report_path);
    let packet_display = seaglass_script_tools::paths::normalize_relative_path(&root, &packet_dir);
    let artifacts = build_artifacts(
        &policy,
        &snapshot,
        &args.mode,
        &report_display,
        &packet_display,
    )?;

    write_outputs(&root, &report_path, &packet_dir, &receipt_path, &artifacts)?;
    println!("status={}", artifacts.receipt.status);
    if let Some(reason) = &artifacts.receipt.stop_reason {
        println!("stop_reason={reason}");
    }
    println!("report={}", report_path.display());
    println!("receipt={}", receipt_path.display());
    Ok(std::process::ExitCode::SUCCESS)
}

fn parse_args() -> Result<Args, String> {
    let mut args = std::env::args().skip(1);
    let mut parsed = Args {
        root: None,
        mode: DEFAULT_MODE.to_owned(),
        policy: std::path::PathBuf::from(DEFAULT_POLICY_PATH),
        write_report: None,
        write_packets: None,
        write_receipt: None,
    };

    while let Some(arg) = args.next() {
        match arg.as_str() {
            ARG_HELP => return Err(usage()),
            ARG_ROOT => parsed.root = Some(next_path(&mut args, ARG_ROOT)?),
            ARG_MODE => parsed.mode = next_value(&mut args, ARG_MODE)?,
            ARG_POLICY => parsed.policy = next_path(&mut args, ARG_POLICY)?,
            ARG_WRITE_REPORT => parsed.write_report = Some(next_path(&mut args, ARG_WRITE_REPORT)?),
            ARG_WRITE_PACKETS => {
                parsed.write_packets = Some(next_path(&mut args, ARG_WRITE_PACKETS)?);
            }
            ARG_WRITE_RECEIPT => {
                parsed.write_receipt = Some(next_path(&mut args, ARG_WRITE_RECEIPT)?);
            }
            other => return Err(format!("unknown argument `{other}`\n{}", usage())),
        }
    }
    Ok(parsed)
}

fn next_value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("{flag} requires a non-empty value"))
}

fn next_path(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<std::path::PathBuf, String> {
    next_value(args, flag).map(std::path::PathBuf::from)
}

fn usage() -> String {
    format!(
        "usage: advisory-review-loop [{ARG_ROOT} PATH] [{ARG_MODE} dry-run|assisted] [{ARG_POLICY} PATH] [{ARG_WRITE_REPORT} PATH] [{ARG_WRITE_PACKETS} DIR] [{ARG_WRITE_RECEIPT} PATH]"
    )
}

fn absolutize(root: &std::path::Path, path: &std::path::Path) -> std::path::PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn read_snapshot(
    root: &std::path::Path,
    policy: &AdvisoryPolicy,
) -> Result<RepositorySnapshot, Box<dyn std::error::Error>> {
    let dirty_status = git_status(root)?;
    let active_cairn_changes = active_cairn_changes(root)?;
    let documents = read_candidate_documents(root, policy)?;
    Ok(RepositorySnapshot {
        dirty_status,
        active_cairn_changes,
        documents,
    })
}

fn git_status(root: &std::path::Path) -> Result<String, Box<dyn std::error::Error>> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(GIT_STATUS_ARGS)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git status failed: {stderr}").into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn active_cairn_changes(root: &std::path::Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let changes_dir = root.join(".cairn/changes");
    if !changes_dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = std::fs::read_dir(changes_dir)?;
    let mut changes = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        changes.push(entry.file_name().to_string_lossy().into_owned());
    }
    changes.sort();
    Ok(changes)
}

fn read_candidate_documents(
    root: &std::path::Path,
    policy: &AdvisoryPolicy,
) -> Result<Vec<DocumentSnapshot>, Box<dyn std::error::Error>> {
    let mut paths = BTreeSet::new();
    for source in &policy.candidate_sources {
        paths.insert(source.path.clone());
    }

    let mut documents = Vec::with_capacity(paths.len());
    for relative_path in paths {
        let path = root.join(&relative_path);
        match std::fs::read_to_string(&path) {
            Ok(text) => documents.push(DocumentSnapshot {
                path: relative_path,
                text,
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(documents)
}

fn write_outputs(
    root: &std::path::Path,
    report_path: &std::path::Path,
    packet_dir: &std::path::Path,
    receipt_path: &std::path::Path,
    artifacts: &seaglass_script_tools::advisory_review::ReviewArtifacts,
) -> Result<(), Box<dyn std::error::Error>> {
    ensure_parent(report_path)?;
    std::fs::write(report_path, &artifacts.report)?;
    std::fs::create_dir_all(packet_dir)?;
    remove_stale_packets(packet_dir)?;
    for packet in &artifacts.packets {
        std::fs::write(packet_dir.join(&packet.file_name), &packet.content)?;
    }
    write_assisted_plan(root, artifacts)?;
    ensure_parent(receipt_path)?;
    let mut receipt = serde_json::to_string_pretty(&artifacts.receipt)?;
    receipt.push('\n');
    std::fs::write(receipt_path, receipt)?;
    Ok(())
}

fn write_assisted_plan(
    root: &std::path::Path,
    artifacts: &seaglass_script_tools::advisory_review::ReviewArtifacts,
) -> std::io::Result<()> {
    let Some(plan) = &artifacts.assisted_plan else {
        return Ok(());
    };
    let output_dir = absolutize(root, std::path::Path::new(&plan.output_dir));
    for draft in &plan.files {
        let path = output_dir.join(&draft.relative_path);
        ensure_parent(&path)?;
        std::fs::write(path, &draft.content)?;
    }
    Ok(())
}

fn ensure_parent(path: &std::path::Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn remove_stale_packets(packet_dir: &std::path::Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(packet_dir)? {
        let path = entry?.path();
        if path.extension().and_then(OsStr::to_str) == Some(PACKET_FILE_EXTENSION) {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}
