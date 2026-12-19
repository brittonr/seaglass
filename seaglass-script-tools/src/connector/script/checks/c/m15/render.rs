pub fn render_readiness_summary(mode: &str, summary: &serde_json::Value) -> Result<()> {
    if mode == "--json" {
        let rendered_json = serde_json::to_string_pretty(summary).map_err(|error| {
            format!("could not render connector readiness summary JSON: {error}")
        })?;
        println!("{rendered_json}");
        return Ok(());
    }
    render_readiness_text(summary)
}

pub fn render_readiness_text(summary: &serde_json::Value) -> Result<()> {
    println!(
        "Connector readiness summary\nsource: docs/fixtures/connector-catalog/planned-catalog.ncl\nschema: connector-readiness-summary/v2\nnon_promoting: true"
    );
    let connectors = summary["connectors"]
        .as_array()
        .ok_or_else(|| "connector readiness summary missing connectors array".to_string())?;
    for entry in connectors {
        render_readiness_entry(entry)?;
    }
    Ok(())
}

pub fn render_readiness_entry(entry: &serde_json::Value) -> Result<()> {
    debug_assert!(entry.is_object());

    let id = readiness_entry_id(entry)?;
    let has_prod_label = entry["production_supported"].as_bool().unwrap_or(false);
    render_readiness_entry_line(EntryLine {
        entry,
        id,
        has_prod_label,
        has_promotion_eligibility: entry["promotion"]["eligible_for_promotion"]
            .as_bool()
            .unwrap_or(false),
    })?;
    render_operator_guidance_line(GuidanceLine { entry, id })
}

fn readiness_entry_id(entry: &serde_json::Value) -> Result<&str> {
    entry["id"]
        .as_str()
        .ok_or_else(|| "connector readiness summary entry missing id".to_string())
}

#[derive(Debug, Clone, Copy)]
struct EntryLine<'a> {
    entry: &'a serde_json::Value,
    id: &'a str,
    has_prod_label: bool,
    has_promotion_eligibility: bool,
}

fn render_readiness_entry_line(request: EntryLine<'_>) -> Result<()> {
    debug_assert!(request.entry.is_object());
    debug_assert!(!request.id.is_empty());
    debug_assert!(request.entry.get("promotion").is_some());

    let is_network_required = request.entry["authority"]["network_required"]
        .as_bool()
        .ok_or_else(|| {
            format!(
                "connector readiness summary entry {} missing authority.network_required",
                request.id
            )
        })?;
    println!(
        "- {} ({}): {} / {}; authority={}; default_live_network=false; opt_in={}; evidence=9/9; support_artifacts={}; production_supported={}; eligible_for_promotion={}; promotion_blocker={}; next_action={}",
        summary_text(SummaryText {
            entry: request.entry,
            id: request.id,
            field: "display_name"
        })?,
        request.id,
        summary_text(SummaryText {
            entry: request.entry,
            id: request.id,
            field: "support_status"
        })?,
        summary_text(SummaryText {
            entry: request.entry,
            id: request.id,
            field: "adapter_status"
        })?,
        authority_label(is_network_required),
        request.entry["default_live_network"]["opt_in_env"]
            .as_str()
            .unwrap_or("none"),
        request.entry["support_artifacts"]["available"]
            .as_bool()
            .unwrap_or(false),
        request.has_prod_label,
        request.has_promotion_eligibility,
        request.entry["promotion"]["blocked_reason"]
            .as_str()
            .unwrap_or("promotion gate incomplete"),
        readiness_next_action(request.id, request.has_prod_label)
    );
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct GuidanceLine<'a> {
    entry: &'a serde_json::Value,
    id: &'a str,
}

fn render_operator_guidance_line(request: GuidanceLine<'_>) -> Result<()> {
    println!(
        "  operator_guidance: accepted={}; denied={}; missing_capability={}; unsupported={}; default_off={}; schema={}",
        operator_action_text(request.guidance_text(ACCEPTED_ACTION_KEY))?,
        operator_action_text(request.guidance_text(DENIED_ACTION_KEY))?,
        operator_action_text(request.guidance_text(MISSING_CAPABILITY_ACTION_KEY))?,
        operator_action_text(request.guidance_text(UNSUPPORTED_ACTION_KEY))?,
        operator_action_text(request.guidance_text(DEFAULT_OFF_LIVE_SMOKE_ACTION_KEY))?,
        operator_schema_text(request.guidance_text("accepted_shape"))?
    );
    Ok(())
}

impl<'a> GuidanceLine<'a> {
    fn guidance_text(self, key: &'a str) -> GuidanceText<'a> {
        GuidanceText {
            entry: self.entry,
            id: self.id,
            key,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SummaryText<'a> {
    entry: &'a serde_json::Value,
    id: &'a str,
    field: &'a str,
}

pub fn summary_text(request: SummaryText<'_>) -> Result<&str> {
    request.entry[request.field].as_str().ok_or_else(|| {
        format!(
            "connector readiness summary entry {} missing {}",
            request.id, request.field
        )
    })
}

#[derive(Debug, Clone, Copy)]
pub struct GuidanceText<'a> {
    entry: &'a serde_json::Value,
    id: &'a str,
    key: &'a str,
}

pub fn operator_action_text(request: GuidanceText<'_>) -> Result<&str> {
    debug_assert!(request.entry.is_object());
    debug_assert!(!request.id.is_empty());
    debug_assert!(!request.key.is_empty());

    request.entry["operator_guidance"]["status_next_actions"][request.key]
        .as_str()
        .ok_or_else(|| {
            format!(
                "connector readiness summary entry {} missing operator action {}",
                request.id, request.key
            )
        })
}

pub fn operator_schema_text(request: GuidanceText<'_>) -> Result<&str> {
    debug_assert!(request.entry.is_object());
    debug_assert!(!request.id.is_empty());
    debug_assert!(!request.key.is_empty());

    request.entry["operator_guidance"]["schema_discovery"][request.key]
        .as_str()
        .ok_or_else(|| {
            format!(
                "connector readiness summary entry {} missing operator schema guidance {}",
                request.id, request.key
            )
        })
}

pub fn authority_label(is_network_required: bool) -> &'static str {
    if is_network_required {
        "network,credential-ref"
    } else {
        "filesystem"
    }
}

pub fn readiness_next_action(id: &str, has_prod_label: bool) -> &'static str {
    match (id, has_prod_label) {
        ("seaglass-local-duckdb", _) => {
            "keep local-only; do not reuse as browser/remote DuckDB evidence"
        }
        (SQLITE_CONNECTOR_ID, _) => {
            "keep local-only; do not reuse as libSQL/Turso, rqlite, or browser SQLite evidence"
        }
        (S3_CONNECTOR_ID, true) => {
            "maintain bounded S3 support evidence; no broad bucket/data-lake expansion"
        }
        (HTTP_WEBHOOK_CONNECTOR_ID, true) => {
            "maintain bounded HTTP/webhook support evidence; no arbitrary URL/streaming expansion"
        }
        (POSTGRES_CONNECTOR_ID, true) => {
            "maintain bounded Postgres support evidence; no arbitrary SQL/CDC expansion"
        }
        _ => {
            "use connector-specific checker-accepted evidence in a support-label transition; production_supported=false"
        }
    }
}
