//! Process-port inspection, binary attestation reporting, and Studio live-preview CLI command.

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Parsed options for `seaglass-cli process-ports`.
#[derive(Debug, Clone)]
pub struct Options {
    pub provider_port_paths: Vec<std::path::PathBuf>,
    pub discover_roots: Vec<std::path::PathBuf>,
    pub pipeline_path: Option<String>,
    pub max_rows: u32,
    pub is_json: bool,
    pub lib_paths: Vec<std::path::PathBuf>,
}

/// Machine-readable discovered process-port descriptor entry with live attestation status.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiscoveredProcessPortReportEntry {
    pub config_path: String,
    #[serde(default = "default_empty_vec")]
    pub provider_names: Vec<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_pinned: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_live: Option<String>,
    pub attestation_status: String,
}

/// Machine-readable report emitted by `seaglass-cli process-ports --json`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProcessPortsInspectReport {
    pub provider_count: u32,
    #[serde(default = "default_empty_vec")]
    pub providers: Vec<seaglass_viewmodel::preview::StudioProviderCatalogEntry>,
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub discovered: Vec<DiscoveredProcessPortReportEntry>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub attestation_summary: Option<seaglass_viewmodel::preview::StudioAttestationSummary>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub preview: Option<seaglass_viewmodel::preview::StudioLivePreview>,
}

/// Extract validated options from `clap::ArgMatches`.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    debug_assert!(matches.ids().count() <= 16);
    let provider_port_paths: Vec<std::path::PathBuf> = matches
        .get_many::<String>("provider-port")
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    let discover_roots: Vec<std::path::PathBuf> = matches
        .get_many::<String>("discover")
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    if provider_port_paths.is_empty() && discover_roots.is_empty() {
        return Err(Error::InvalidArguments {
            message: "at least one --provider-port <FILE> or --discover <DIR> option is required"
                .to_string(),
        });
    }
    let max_rows = match matches.get_one::<String>("max-rows") {
        Some(raw) => raw.parse::<u32>().map_err(|_| Error::InvalidArguments {
            message: format!("invalid --max-rows value '{raw}': expected positive integer"),
        })?,
        None => seaglass_viewmodel::preview::DEFAULT_STUDIO_PREVIEW_MAX_ROWS,
    };
    let lib_paths = crate::cli::shell::args::lib_paths_from_matches(matches)?;
    debug_assert!(!provider_port_paths.is_empty() || !discover_roots.is_empty());
    Ok(Options {
        provider_port_paths,
        discover_roots,
        pipeline_path: matches.get_one::<String>("pipeline").cloned(),
        max_rows,
        is_json: matches.get_flag("json"),
        lib_paths,
    })
}

/// Handle `seaglass-cli process-ports`.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let report = run_inspect(&options)?;
    if options.is_json {
        let rendered =
            serde_json::to_string_pretty(&report).map_err(|err| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(format!(
                    "failed to serialize process-ports report: {err}"
                )),
            })?;
        println!("{rendered}");
    } else {
        print!("{}", format_text_report(&report));
    }
    Ok(())
}

/// Discover and/or handshake process ports, resolve attestation pins, and optionally evaluate a live preview.
pub fn run_inspect(options: &Options) -> Result<ProcessPortsInspectReport> {
    debug_assert!(!options.provider_port_paths.is_empty() || !options.discover_roots.is_empty());
    let (discovered, attestation_summary) = if options.discover_roots.is_empty() {
        (Vec::new(), None)
    } else {
        let raw = seaglass_runtime::process_ports::discover_authorized_process_ports(
            options.discover_roots.as_slice(),
        )
        .map_err(|err| Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(err.to_string()),
        })?;
        let summary = seaglass_viewmodel::preview::summarize_discovered_attestation(&raw);
        let mapped = raw
            .into_iter()
            .map(|entry| DiscoveredProcessPortReportEntry {
                config_path: entry.config_path.to_string_lossy().to_string(),
                provider_names: entry.provider_names,
                executable_blake3_pinned: entry.executable_blake3_pinned,
                executable_blake3_live: entry.executable_blake3_live,
                attestation_status: entry.attestation_status.as_str().to_string(),
            })
            .collect();
        (mapped, Some(summary))
    };

    if options.provider_port_paths.is_empty() {
        return Ok(ProcessPortsInspectReport {
            provider_count: 0,
            providers: Vec::new(),
            discovered,
            attestation_summary,
            preview: None,
        });
    }

    let session = seaglass_runtime::process_ports::attach_process_ports_from_files(
        options.provider_port_paths.as_slice(),
    )
    .map_err(|err| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: Error::operator_failure_reason(err.to_string()),
    })?;
    let pinned = resolve_config_attestations(options.provider_port_paths.as_slice(), &session)?;
    let manifests: Vec<seaglass_registry_model::PluginManifest> =
        session.manifests().into_iter().cloned().collect();
    let providers =
        seaglass_viewmodel::preview::project_provider_catalog_with_attestation(&manifests, &pinned);
    let preview = match options.pipeline_path.as_deref() {
        Some(pipeline_path) => {
            let evaluated = evaluate_preview(
                pipeline_path,
                options.lib_paths.as_slice(),
                &session,
                options.max_rows,
            )?;
            Some(match attestation_summary.clone() {
                Some(summary) => evaluated.with_attestation_summary(summary),
                None => evaluated,
            })
        }
        None => None,
    };
    let provider_count = u32::try_from(providers.len()).unwrap_or(u32::MAX);
    debug_assert_eq!(
        usize::try_from(provider_count).unwrap_or(usize::MAX),
        providers.len()
    );
    Ok(ProcessPortsInspectReport {
        provider_count,
        providers,
        discovered,
        attestation_summary,
        preview,
    })
}

fn evaluate_preview(
    pipeline_path: &str,
    lib_paths: &[std::path::PathBuf],
    session: &seaglass_runtime::process_ports::ProcessPortSession,
    max_rows: u32,
) -> Result<seaglass_viewmodel::preview::StudioLivePreview> {
    debug_assert_ne!(pipeline_path, "");
    let pipeline =
        seaglass_runtime::load_and_validate_pipeline_with_paths(pipeline_path, lib_paths).map_err(
            |err| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(err.to_string()),
            },
        )?;
    let mut exec_options = seaglass_runtime::ExecutionOptions::new();
    exec_options.dry_run = true;
    exec_options.provider_host = Some(session.capability());
    let result = seaglass_runtime::execute_spec_with_optional_input(
        pipeline.durable_spec(),
        None,
        exec_options,
    )
    .map_err(|err| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: Error::operator_failure_reason(err.to_string()),
    })?;
    let preview = seaglass_viewmodel::preview::project_live_preview(&result, max_rows, true);
    debug_assert!(preview.is_dry_run);
    Ok(preview)
}

fn resolve_config_attestations(
    paths: &[std::path::PathBuf],
    session: &seaglass_runtime::process_ports::ProcessPortSession,
) -> Result<std::collections::BTreeMap<String, String>> {
    debug_assert_ne!(paths.len(), 0);
    let mut digests = Vec::with_capacity(paths.len());
    for path in paths {
        let config =
            seaglass_runtime::process_ports::decode_process_port_config_file(path.as_path())
                .map_err(|err| Error::InvalidArguments {
                    message: err.to_string(),
                })?;
        digests.push((path.clone(), config.executable_blake3));
    }
    let mut mapped = std::collections::BTreeMap::new();
    if digests.len() == 1 {
        if let (Some(digest), Some(manifest)) = (digests[0].1.clone(), session.manifests().first())
        {
            mapped.insert(manifest.provider.name.clone(), digest);
        }
        return Ok(mapped);
    }
    for (path, maybe_digest) in digests {
        let Some(digest) = maybe_digest else {
            continue;
        };
        let probe = seaglass_runtime::process_ports::attach_process_ports_from_files(&[path])
            .map_err(|err| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(err.to_string()),
            })?;
        if let Some(manifest) = probe.manifests().first() {
            mapped.insert(manifest.provider.name.clone(), digest);
        }
    }
    debug_assert!(mapped.len() <= paths.len());
    Ok(mapped)
}

/// Format a human-readable summary of discovered/attached providers, attestation status, diagnostics, and lineage.
pub fn format_text_report(report: &ProcessPortsInspectReport) -> String {
    debug_assert_eq!(
        usize::try_from(report.provider_count).unwrap_or(usize::MAX),
        report.providers.len()
    );
    let mut out = String::new();
    if !report.discovered.is_empty() {
        out.push_str(&format!(
            "Discovered Process-Port Descriptors: {}\n",
            report.discovered.len()
        ));
        for entry in &report.discovered {
            let names = if entry.provider_names.is_empty() {
                "<unnamed>".to_string()
            } else {
                entry.provider_names.join(", ")
            };
            out.push_str(&format!(
                "  - {} [attestation: {}] ({})\n",
                names, entry.attestation_status, entry.config_path
            ));
        }
    }
    if report.provider_count > 0 || report.discovered.is_empty() {
        out.push_str(&format!(
            "Attached Process-Port Providers: {}\n",
            report.provider_count
        ));
    }
    for provider in &report.providers {
        let pin_status = if provider.attestation_pinned {
            "pinned"
        } else {
            "unpinned"
        };
        out.push_str(&format!(
            "  - {} v{} [attestation: {}] (sources={}, transforms={}, sinks={})\n",
            provider.name,
            provider.version,
            pin_status,
            provider.source_endpoints.len(),
            provider.transform_endpoints.len(),
            provider.sink_endpoints.len(),
        ));
    }
    if let Some(preview) = &report.preview {
        append_preview_report(&mut out, preview);
    }
    debug_assert_ne!(out.len(), 0);
    out
}

fn append_preview_report(
    out: &mut String,
    preview: &seaglass_viewmodel::preview::StudioLivePreview,
) {
    debug_assert!(preview.total_row_count >= u32::try_from(preview.rows.len()).unwrap_or(u32::MAX));
    out.push_str(&format!(
        "Live Preview: {} total row(s), {} diagnostic(s), {} provenance edge(s)\n",
        preview.total_row_count,
        preview.diagnostics.len(),
        preview.provenance_edges.len(),
    ));
    if let Some(telemetry) = &preview.streaming_telemetry {
        out.push_str(&format!(
            "  telemetry: batches={:?}, transport={:?}, projected_columns={:?}\n",
            telemetry.batches_processed,
            telemetry.handoff_transport,
            telemetry.projected_columns_count,
        ));
    }
    for diag in &preview.diagnostics {
        out.push_str(&format!(
            "  [{}] {} ({:?}, {:?}): {}\n",
            diag.severity, diag.code, diag.row_index, diag.column, diag.message
        ));
    }
    for edge in &preview.provenance_edges {
        out.push_str(&format!(
            "  lineage: {} -> {} via {}\n",
            edge.source_column, edge.target_column, edge.derivation_op
        ));
    }
    debug_assert_ne!(out.len(), 0);
}

#[cfg(test)]
mod tests {
    use super::{format_text_report, run_inspect, Options, ProcessPortsInspectReport};

    #[test]
    fn text_report_renders_provider_attestation_and_provenance_edges() {
        let report = ProcessPortsInspectReport {
            provider_count: 1,
            providers: vec![seaglass_viewmodel::preview::StudioProviderCatalogEntry {
                name: "ledger-port".to_string(),
                version: "1.0.0".to_string(),
                display_name: "Ledger Port".to_string(),
                description: "Typed provider".to_string(),
                adapter: seaglass_registry_model::ProviderAdapterKind::Process,
                capabilities: Vec::new(),
                executable_blake3: Some("a".repeat(64)),
                attestation_pinned: true,
                source_endpoints: Vec::new(),
                sink_endpoints: Vec::new(),
                transform_endpoints: Vec::new(),
            }],
            discovered: Vec::new(),
            attestation_summary: None,
            preview: Some(seaglass_viewmodel::preview::StudioLivePreview {
                columns: Vec::new(),
                rows: Vec::new(),
                total_row_count: 3,
                is_truncated: false,
                is_dry_run: true,
                diagnostics: Vec::new(),
                provenance_edges: vec![seaglass_viewmodel::preview::StudioProvenanceEdge {
                    source_column: "raw_amt".to_string(),
                    target_column: "net_amt".to_string(),
                    derivation_op: "round_2dp".to_string(),
                    rule_id: Some("R1".to_string()),
                }],
                pinned_diagnostic_count: 0,
                error_diagnostic_count: 0,
                warning_diagnostic_count: 0,
                is_validation_passed: true,
                validation_error_count: 0,
                streaming_telemetry: Some(seaglass_viewmodel::preview::StudioStreamingTelemetry {
                    batches_processed: Some(3),
                    handoff_transport: Some("memfd_sealed".to_string()),
                    projected_columns_count: Some(2),
                }),
                attestation_summary: None,
            }),
        };
        let rendered = format_text_report(&report);
        assert!(rendered.contains("ledger-port v1.0.0 [attestation: pinned]"));
        assert!(rendered.contains("lineage: raw_amt -> net_amt via round_2dp"));
        assert!(rendered.contains("telemetry: batches=Some(3)"));
    }

    #[test]
    fn discover_option_lists_descriptors_with_live_attestation_status() {
        let root = tempfile::tempdir().expect("discover root");
        let bin = root.path().join("sample-port");
        std::fs::write(&bin, b"sample-port-bytes").expect("write bin");
        let digest = seaglass_runtime::process_ports::process_port_blake3_hex(b"sample-port-bytes");
        let descriptor = serde_json::json!({
            "schema_version": seaglass_runtime::process_ports::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": bin.to_string_lossy(),
            "executable_blake3": digest,
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 1048576,
            "max_rows": 1000,
            "max_payload_bytes": 1048576,
            "allowed_capabilities": ["source_read", "process_spawn"]
        });
        std::fs::write(
            root.path().join("sample.process-port.json"),
            serde_json::to_vec_pretty(&descriptor).expect("encode descriptor"),
        )
        .expect("write descriptor");

        let report = run_inspect(&Options {
            provider_port_paths: Vec::new(),
            discover_roots: vec![root.path().to_path_buf()],
            pipeline_path: None,
            max_rows: seaglass_viewmodel::preview::DEFAULT_STUDIO_PREVIEW_MAX_ROWS,
            is_json: false,
            lib_paths: Vec::new(),
        })
        .expect("run discover");
        assert_eq!(report.discovered.len(), 1);
        assert_eq!(report.discovered[0].attestation_status, "pinned_match");
        let summary = report.attestation_summary.as_ref().expect("summary");
        assert_eq!(summary.discovered_count, 1);
        assert_eq!(summary.pinned_match_count, 1);
        let rendered = format_text_report(&report);
        assert!(rendered.contains("sample [attestation: pinned_match]"));
    }
}
