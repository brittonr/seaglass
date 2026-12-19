//! Reproducible content-addressed pipeline bundle compiler and verifier (`seaglass-cli compile`).

pub mod bundle;

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Execution mode for `seaglass-cli compile`.
#[derive(Debug, Clone)]
pub enum CompileMode {
    Compile {
        pipeline_path: std::path::PathBuf,
        out_dir: std::path::PathBuf,
        lib_paths: Vec<std::path::PathBuf>,
        overwrite: bool,
    },
    Verify {
        bundle_dir: std::path::PathBuf,
    },
}

/// Parsed options for `seaglass-cli compile`.
#[derive(Debug, Clone)]
pub struct Options {
    pub mode: CompileMode,
    pub is_json: bool,
}

/// Machine-readable report emitted by `seaglass-cli compile --json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CompileCommandReport {
    pub schema_version: String,
    pub action: String,
    pub bundle_dir: String,
    pub verified: bool,
    pub bundle_digest_b3: String,
    pub manifest: bundle::CompiledBundleManifest,
}

/// Extract validated options from `clap::ArgMatches`.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let pipeline = matches.get_one::<String>("pipeline").cloned();
    let out_dir = matches.get_one::<String>("out").cloned();
    let verify_dir = matches.get_one::<String>("verify").cloned();
    let is_json = matches.get_flag("json");

    if let Some(dir) = verify_dir {
        if pipeline.is_some() || out_dir.is_some() {
            return Err(Error::InvalidArguments {
                message: "--verify cannot be combined with a pipeline input or --out".to_string(),
            });
        }
        return Ok(Options {
            mode: CompileMode::Verify {
                bundle_dir: std::path::PathBuf::from(dir),
            },
            is_json,
        });
    }

    let Some(pipeline_path) = pipeline else {
        return Err(Error::InvalidArguments {
            message: "expected <PIPELINE.ncl> --out <DIR> or --verify <DIR>".to_string(),
        });
    };
    let Some(out_dir) = out_dir else {
        return Err(Error::InvalidArguments {
            message: "--out <DIR> is required when compiling a pipeline".to_string(),
        });
    };
    let lib_paths = crate::cli::shell::args::lib_paths_from_matches(matches)?;
    Ok(Options {
        mode: CompileMode::Compile {
            pipeline_path: std::path::PathBuf::from(pipeline_path),
            out_dir: std::path::PathBuf::from(out_dir),
            lib_paths,
            overwrite: matches.get_flag("overwrite"),
        },
        is_json,
    })
}

/// Imperative shell: handle `seaglass-cli compile`.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let report = run_compile(&options)?;
    if options.is_json {
        let rendered =
            serde_json::to_string_pretty(&report).map_err(|err| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(format!(
                    "failed to serialize compile report: {err}"
                )),
            })?;
        println!("{rendered}");
    } else {
        print!("{}", format_text_report(&report));
    }
    Ok(())
}

/// Execute compile or verify mode and return a structured report.
pub fn run_compile(options: &Options) -> Result<CompileCommandReport> {
    match &options.mode {
        CompileMode::Compile {
            pipeline_path,
            out_dir,
            lib_paths,
            overwrite,
        } => {
            let manifest = compile_pipeline_bundle(
                pipeline_path.as_path(),
                out_dir.as_path(),
                lib_paths.as_slice(),
                *overwrite,
            )?;
            Ok(CompileCommandReport {
                schema_version: bundle::BUNDLE_MANIFEST_SCHEMA_VERSION.to_string(),
                action: "compile".to_string(),
                bundle_dir: out_dir.to_string_lossy().to_string(),
                verified: true,
                bundle_digest_b3: manifest.bundle_digest_b3.clone(),
                manifest,
            })
        }
        CompileMode::Verify { bundle_dir } => {
            let manifest = bundle::verify_bundle_dir(bundle_dir.as_path())?;
            Ok(CompileCommandReport {
                schema_version: bundle::BUNDLE_MANIFEST_SCHEMA_VERSION.to_string(),
                action: "verify".to_string(),
                bundle_dir: bundle_dir.to_string_lossy().to_string(),
                verified: true,
                bundle_digest_b3: manifest.bundle_digest_b3.clone(),
                manifest,
            })
        }
    }
}

/// Compile a `.ncl` pipeline into a deterministic, content-addressed bundle directory.
pub fn compile_pipeline_bundle(
    pipeline_path: &std::path::Path,
    out_dir: &std::path::Path,
    lib_paths: &[std::path::PathBuf],
    overwrite: bool,
) -> Result<bundle::CompiledBundleManifest> {
    if !pipeline_path.is_file() {
        return Err(Error::InputFileNotFound {
            path: pipeline_path.to_path_buf(),
        });
    }
    prepare_output_dir(out_dir, overwrite)?;

    let source_bytes = std::fs::read(pipeline_path).map_err(|err| Error::InputDataRead {
        path: pipeline_path.to_path_buf(),
        source: Box::new(err),
    })?;
    let pipeline =
        seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths(pipeline_path, lib_paths)
            .map_err(|err| Error::PipelineValidation {
                details: err.to_string(),
            })?;
    seaglass_runtime::executor_compat::validate_node_roles(&pipeline).map_err(|err| {
        Error::PipelineValidation {
            details: err.to_string(),
        }
    })?;
    let spec = pipeline.durable_spec();
    let canonical_plan_bytes =
        serde_json::to_vec_pretty(&spec).map_err(|err| Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(format!(
                "failed to encode canonical pipeline plan: {err}"
            )),
        })?;
    let requirements = bundle::extract_requirements(&spec);
    let artifacts = vec![
        artifact_digest(bundle::PIPELINE_SOURCE_ARTIFACT, &source_bytes),
        artifact_digest(bundle::CANONICAL_PLAN_ARTIFACT, &canonical_plan_bytes),
    ];
    let body = bundle::BundleManifestBody {
        schema_version: bundle::BUNDLE_MANIFEST_SCHEMA_VERSION.to_string(),
        requirements,
        artifacts,
    };
    let bundle_digest_b3 = bundle::compute_bundle_digest(&body)?;
    let manifest = bundle::CompiledBundleManifest {
        schema_version: body.schema_version,
        requirements: body.requirements,
        artifacts: body.artifacts,
        bundle_digest_b3,
    };
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|err| Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(format!("failed to encode manifest: {err}")),
        })?;

    write_bundle_file(
        &out_dir.join(bundle::PIPELINE_SOURCE_ARTIFACT),
        &source_bytes,
    )?;
    write_bundle_file(
        &out_dir.join(bundle::CANONICAL_PLAN_ARTIFACT),
        &canonical_plan_bytes,
    )?;
    write_bundle_file(
        &out_dir.join(bundle::BUNDLE_MANIFEST_FILENAME),
        &manifest_bytes,
    )?;

    bundle::verify_bundle_dir(out_dir)
}

fn prepare_output_dir(out_dir: &std::path::Path, overwrite: bool) -> Result<()> {
    if let Ok(meta) = std::fs::symlink_metadata(out_dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(Error::PipelineValidation {
                details: format!(
                    "compile --out '{}' exists and is not a regular directory",
                    out_dir.display()
                ),
            });
        }
        let has_entries = std::fs::read_dir(out_dir)
            .map_err(Error::from)?
            .next()
            .is_some();
        if has_entries && !overwrite {
            return Err(Error::OutputExists {
                path: out_dir.to_path_buf(),
            });
        }
    } else {
        std::fs::create_dir_all(out_dir).map_err(|err| Error::OutputWrite {
            path: out_dir.to_path_buf(),
            source: Box::new(err),
        })?;
    }
    Ok(())
}

fn artifact_digest(relative_path: &str, bytes: &[u8]) -> bundle::BundleArtifactDigest {
    bundle::BundleArtifactDigest {
        relative_path: relative_path.to_string(),
        size_bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        blake3: seaglass_runtime::process_ports::process_port_blake3_hex(bytes),
    }
}

fn write_bundle_file(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).map_err(|err| Error::OutputWrite {
        path: path.to_path_buf(),
        source: Box::new(err),
    })
}

/// Format a human-readable summary of a compile or verify run.
pub fn format_text_report(report: &CompileCommandReport) -> String {
    let mut out = String::new();
    let label = if report.action == "verify" {
        "Verified"
    } else {
        "Compiled"
    };
    out.push_str(&format!(
        "[OK] {label} Seaglass pipeline bundle: {}\n",
        report.bundle_dir
    ));
    out.push_str(&format!(
        "  bundle_digest_b3 : {}\n",
        report.bundle_digest_b3
    ));
    out.push_str(&format!(
        "  formats          : {} -> {}\n",
        report.manifest.requirements.input_format, report.manifest.requirements.output_format
    ));
    out.push_str(&format!(
        "  connectors       : {}\n",
        report.manifest.requirements.required_connectors.join(", ")
    ));
    out.push_str(&format!(
        "  nodes/rules      : {} node(s), {} validation rule(s)\n",
        report.manifest.requirements.node_count, report.manifest.requirements.validation_rule_count
    ));
    for artifact in &report.manifest.artifacts {
        out.push_str(&format!(
            "  artifact         : {} ({} bytes, b3:{})\n",
            artifact.relative_path,
            artifact.size_bytes,
            &artifact.blake3[..16.min(artifact.blake3.len())]
        ));
    }
    out
}

#[cfg(test)]
mod tests;
