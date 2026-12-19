//! Unified capability-checked connector catalog CLI command (`seaglass-cli connections`).

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Stable schema version for `seaglass-cli connections --json` output.
pub const CONNECTIONS_CATALOG_SCHEMA_VERSION: &str = "seaglass.connections-catalog.v1";

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_none<T>() -> Option<T> {
    None
}

/// Parsed options for `seaglass-cli connections`.
#[derive(Debug, Clone)]
pub struct Options {
    pub provider_port_paths: Vec<std::path::PathBuf>,
    pub discover_roots: Vec<std::path::PathBuf>,
    pub is_json: bool,
}

/// Capability-checked connector catalog entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConnectorCatalogEntry {
    pub name: String,
    pub kind: String,
    #[serde(default = "default_empty_vec")]
    pub uri_schemes: Vec<String>,
    pub can_read: bool,
    pub can_write: bool,
    pub supports_streaming: bool,
    pub supports_pushdown: bool,
    pub security_posture: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub attestation_status: Option<String>,
}

/// Machine-readable report emitted by `seaglass-cli connections --json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConnectionsCatalogReport {
    pub schema_version: String,
    pub builtin_count: u32,
    pub external_port_count: u32,
    pub discovered_count: u32,
    #[serde(default = "default_empty_vec")]
    pub connectors: Vec<ConnectorCatalogEntry>,
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub discovered: Vec<crate::cli::commands::processports::DiscoveredProcessPortReportEntry>,
}

/// Extract options from `clap::ArgMatches`.
pub fn extract_options(matches: &clap::ArgMatches) -> Options {
    let provider_port_paths = matches
        .get_many::<String>("provider-port")
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    let discover_roots = matches
        .get_many::<String>("discover")
        .map(|vals| vals.map(std::path::PathBuf::from).collect())
        .unwrap_or_default();
    Options {
        provider_port_paths,
        discover_roots,
        is_json: matches.get_flag("json"),
    }
}

/// Imperative shell: handle `seaglass-cli connections`.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches);
    let report = build_catalog(&options)?;
    if options.is_json {
        let rendered =
            serde_json::to_string_pretty(&report).map_err(|err| Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(format!(
                    "failed to serialize connections catalog: {err}"
                )),
            })?;
        println!("{rendered}");
    } else {
        print!("{}", format_text_catalog(&report));
    }
    Ok(())
}

/// Functional core: built-in capability-checked connector definitions.
pub fn builtin_connectors() -> Vec<ConnectorCatalogEntry> {
    vec![
        builtin_entry(
            "local-file",
            &["file://", "path"],
            (true, true, true, true),
            "sandboxed-relative-paths, no-symlink-escape, atomic-write",
        ),
        builtin_entry(
            "duckdb",
            &["duckdb://"],
            (true, true, true, true),
            "local-file-bounded, parameterized-sql, secret-ref-only",
        ),
        builtin_entry(
            "sqlite",
            &["sqlite://"],
            (true, true, false, true),
            "local-file-bounded, parameterized-sql, secret-ref-only",
        ),
        builtin_entry(
            "postgres",
            &["postgres://", "postgresql://"],
            (true, true, true, true),
            "tls-required, credential-ref-only, explicit-timeout-and-idempotency",
        ),
        builtin_entry(
            "mysql",
            &["mysql://"],
            (true, true, true, true),
            "tls-required, credential-ref-only, explicit-timeout-and-idempotency",
        ),
        builtin_entry(
            "s3",
            &["s3://"],
            (true, true, true, true),
            "bucket-prefix-scoped, credential-ref-only, no-inline-secrets",
        ),
        builtin_entry(
            "http-webhook",
            &["https://", "http://"],
            (false, true, false, false),
            "host-allowlist, tls-default, bounded-payload, idempotency-header",
        ),
    ]
}

fn builtin_entry(
    name: &str,
    schemes: &[&str],
    caps: (bool, bool, bool, bool),
    security_posture: &str,
) -> ConnectorCatalogEntry {
    ConnectorCatalogEntry {
        name: name.to_string(),
        kind: "builtin".to_string(),
        uri_schemes: schemes.iter().map(|scheme| (*scheme).to_string()).collect(),
        can_read: caps.0,
        can_write: caps.1,
        supports_streaming: caps.2,
        supports_pushdown: caps.3,
        security_posture: security_posture.to_string(),
        attestation_status: None,
    }
}

/// Assemble built-in connectors plus any discovered or attached external process ports.
pub fn build_catalog(options: &Options) -> Result<ConnectionsCatalogReport> {
    let mut connectors = builtin_connectors();
    let builtin_count = u32::try_from(connectors.len()).unwrap_or(u32::MAX);

    let discovered = discover_entries(options.discover_roots.as_slice())?;
    let external_entries = attach_port_entries(options.provider_port_paths.as_slice())?;
    let external_port_count = u32::try_from(external_entries.len()).unwrap_or(u32::MAX);
    let discovered_count = u32::try_from(discovered.len()).unwrap_or(u32::MAX);
    connectors.extend(external_entries);

    Ok(ConnectionsCatalogReport {
        schema_version: CONNECTIONS_CATALOG_SCHEMA_VERSION.to_string(),
        builtin_count,
        external_port_count,
        discovered_count,
        connectors,
        discovered,
    })
}

fn discover_entries(
    roots: &[std::path::PathBuf],
) -> Result<Vec<crate::cli::commands::processports::DiscoveredProcessPortReportEntry>> {
    debug_assert_ne!(CONNECTIONS_CATALOG_SCHEMA_VERSION, "");
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    debug_assert_ne!(roots.len(), 0);
    let raw = seaglass_runtime::process_ports::discover_authorized_process_ports(roots).map_err(
        |err| Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: Error::operator_failure_reason(err.to_string()),
        },
    )?;
    Ok(raw
        .into_iter()
        .map(
            |entry| crate::cli::commands::processports::DiscoveredProcessPortReportEntry {
                config_path: entry.config_path.to_string_lossy().to_string(),
                provider_names: entry.provider_names,
                executable_blake3_pinned: entry.executable_blake3_pinned,
                executable_blake3_live: entry.executable_blake3_live,
                attestation_status: entry.attestation_status.as_str().to_string(),
            },
        )
        .collect())
}

fn attach_port_entries(paths: &[std::path::PathBuf]) -> Result<Vec<ConnectorCatalogEntry>> {
    debug_assert_ne!(CONNECTIONS_CATALOG_SCHEMA_VERSION, "");
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    debug_assert_ne!(paths.len(), 0);
    let session =
        seaglass_runtime::process_ports::attach_process_ports_from_files(paths).map_err(|err| {
            Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Execution,
                reason: Error::operator_failure_reason(err.to_string()),
            }
        })?;
    let mut entries = Vec::with_capacity(session.manifests().len());
    for manifest in session.manifests() {
        let provider_name = manifest.provider.name.as_str();
        let streaming = manifest
            .provider
            .capabilities
            .contains(&seaglass_registry_model::ProviderCapability::ChunkedStreaming);
        let can_read = !manifest.source_endpoints.is_empty();
        let can_write = !manifest.sink_endpoints.is_empty();
        entries.push(ConnectorCatalogEntry {
            name: provider_name.to_string(),
            kind: "process-port".to_string(),
            uri_schemes: vec![format!("provider://{provider_name}")],
            can_read,
            can_write,
            supports_streaming: streaming,
            supports_pushdown: can_read,
            security_posture: "env-clear, capability-attenuated, process-isolated".to_string(),
            attestation_status: Some("attached".to_string()),
        });
    }
    Ok(entries)
}

/// Format a deterministic human-readable connector catalog table.
pub fn format_text_catalog(report: &ConnectionsCatalogReport) -> String {
    debug_assert_ne!(report.schema_version, "");
    debug_assert!(
        u32::try_from(report.connectors.len()).unwrap_or(u32::MAX) >= report.builtin_count
    );
    let mut out = String::new();
    out.push_str(&format!(
        "Seaglass Connectors ({} built-in, {} attached process-port(s), {} discovered)\n",
        report.builtin_count, report.external_port_count, report.discovered_count
    ));
    out.push_str(
        "NAME            KIND          SCHEMES                     R  W  STRM  PUSH  SECURITY\n",
    );
    out.push_str(
        "--------------  ------------  --------------------------  -  -  ----  ----  --------\n",
    );
    for entry in &report.connectors {
        let schemes = entry.uri_schemes.join(", ");
        out.push_str(&format!(
            "{:<14}  {:<12}  {:<26}  {}  {}  {:<4}  {:<4}  {}\n",
            entry.name,
            entry.kind,
            schemes,
            yes_no(entry.can_read),
            yes_no(entry.can_write),
            yes_no(entry.supports_streaming),
            yes_no(entry.supports_pushdown),
            entry.security_posture,
        ));
    }
    if !report.discovered.is_empty() {
        out.push_str("\nDiscovered Process-Port Descriptors:\n");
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
    out
}

const fn yes_no(flag: bool) -> &'static str {
    if flag {
        "Y"
    } else {
        "-"
    }
}

#[cfg(test)]
mod tests;
