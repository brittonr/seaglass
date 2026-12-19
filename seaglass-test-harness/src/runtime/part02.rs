fn visual_source_test_name(baseline_name: &str) -> &str {
    for source in VISUAL_SOURCE_TESTS {
        if source.baseline_name == baseline_name {
            return source.source_test;
        }
    }
    baseline_name
}

fn visual_whole_page_rationale(_baseline_name: &str) -> &'static str {
    DEFAULT_WHOLE_PAGE_RATIONALE
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn conversion_error<T: std::fmt::Display>(field: &str, value: T, target: &str) -> HarnessError {
    HarnessError::Driver(crate::driver::DriverError::Other(format!(
        "{field} value {value} does not fit in {target}"
    )))
}

fn checked_i32(value: i64, field: &str) -> Result<i32, HarnessError> {
    i32::try_from(value).map_err(|_| conversion_error(field, value, "i32"))
}

fn checked_u32(value: u64, field: &str) -> Result<u32, HarnessError> {
    u32::try_from(value).map_err(|_| conversion_error(field, value, "u32"))
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppIdleStateSnapshot {
    pub is_idle: bool,
    pub pending_total: u64,
    pub pending_pipeline_execution: u64,
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::numeric_units, reason = "the camelCase JSON compatibility field counts pending file-import operations rather than a physical quantity"))]
    pub pending_file_import: u64,
    pub pending_command_application: u64,
    pub pending_render_settle: u64,
    pub pending_labels: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppIdleHookResponse {
    found: bool,
    error: Option<String>,
    state: Option<AppIdleStateSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateResetSnapshot {
    pub ok: bool,
    pub node_count: u64,
    pub transformation_count: u64,
    pub can_undo: bool,
    pub can_redo: bool,
    pub error: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppStateResetHookResponse {
    found: bool,
    error: Option<String>,
    state: Option<AppStateResetSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub schema_version: u32,
    pub node_count: u64,
    pub transformation_count: u64,
    pub selected_node_id: Option<String>,
    pub command_palette_open: bool,
    pub flow: AppStateFlowSnapshot,
    pub table: AppStateTableSnapshot,
    pub pending: AppStatePendingSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateFlowSnapshot {
    pub available: bool,
    pub edge_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateTableSnapshot {
    pub available: bool,
    pub ready: bool,
    pub node_id: Option<String>,
    pub row_count: Option<u64>,
    pub column_count: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatePendingSnapshot {
    pub total: u64,
    pub labels: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppStateHookResponse {
    found: bool,
    error: Option<String>,
    state: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppReadinessSnapshot {
    pub schema_version: u32,
    pub generation: u64,
    pub wasm_boot: AppReadinessMilestone,
    pub fixture_load: AppReadinessMilestone,
    pub pipeline_execution: AppReadinessMilestone,
    pub data_table_render: AppReadinessMilestone,
    pub file_import: AppReadinessMilestone,
    pub autosave_idle: AppReadinessMilestone,
    pub demo_evidence: AppReadinessMilestone,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppReadinessMilestone {
    pub state: AppReadinessStatus,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppReadinessStatus {
    Unavailable,
    Pending,
    Ready,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppReadinessMilestoneName {
    WasmBoot,
    FixtureLoad,
    PipelineExecution,
    DataTableRender,
    FileImport,
    AutosaveIdle,
    DemoEvidence,
}

impl AppReadinessMilestoneName {
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WasmBoot => "wasm_boot",
            Self::FixtureLoad => "fixture_load",
            Self::PipelineExecution => "pipeline_execution",
            Self::DataTableRender => "data_table_render",
            Self::FileImport => "file_import",
            Self::AutosaveIdle => "autosave_idle",
            Self::DemoEvidence => "demo_evidence",
        }
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
    const fn milestone(self, snapshot: &AppReadinessSnapshot) -> &AppReadinessMilestone {
        match self {
            Self::WasmBoot => &snapshot.wasm_boot,
            Self::FixtureLoad => &snapshot.fixture_load,
            Self::PipelineExecution => &snapshot.pipeline_execution,
            Self::DataTableRender => &snapshot.data_table_render,
            Self::FileImport => &snapshot.file_import,
            Self::AutosaveIdle => &snapshot.autosave_idle,
            Self::DemoEvidence => &snapshot.demo_evidence,
        }
    }
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppReadinessHookResponse {
    found: bool,
    error: Option<String>,
    state: Option<serde_json::Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct JsonPointFields<'a> {
    x_field: &'a str,
    y_field: &'a str,
}

const JSON_POINT_XY: JsonPointFields<'static> = JsonPointFields {
    x_field: "x",
    y_field: "y",
};

fn parse_json_point(
    json: &serde_json::Value,
    fields: JsonPointFields<'_>,
) -> Result<(u32, u32), HarnessError> {
    let x = checked_u32(
        json[fields.x_field].as_u64().unwrap_or_default(),
        fields.x_field,
    )?;
    let y = checked_u32(
        json[fields.y_field].as_u64().unwrap_or_default(),
        fields.y_field,
    )?;
    Ok((x, y))
}

fn parse_json_rect(json: &serde_json::Value) -> Result<ElementRect, HarnessError> {
    Ok(ElementRect {
        x: checked_i32(json["x"].as_i64().unwrap_or_default(), "x")?,
        y: checked_i32(json["y"].as_i64().unwrap_or_default(), "y")?,
        width: checked_u32(json["w"].as_u64().unwrap_or_default(), "w")?,
        height: checked_u32(json["h"].as_u64().unwrap_or_default(), "h")?,
    })
}

fn parse_optional_click_target(result: &str) -> Result<Option<(u32, u32)>, HarnessError> {
    if result == "null" || result.is_empty() {
        return Ok(None);
    }

    let coords: serde_json::Value = serde_json::from_str(result).map_err(|error| {
        HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "failed to parse click coords: {error}"
        )))
    })?;
    parse_json_point(&coords, JSON_POINT_XY).map(Some)
}

fn parse_app_idle_response(result: &str) -> Result<AppIdleStateSnapshot, HarnessError> {
    let response: AppIdleHookResponse = serde_json::from_str(result).map_err(|error| {
        HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "app idle response parse failed: {error}"
        )))
    })?;

    if !response.found {
        return Err(HarnessError::AppIdleUnavailable {
            reason: response
                .error
                .unwrap_or_else(|| "app idle test hook missing".to_owned()),
        });
    }

    response
        .state
        .ok_or_else(|| HarnessError::AppIdleUnavailable {
            reason: "app idle hook returned no state".to_owned(),
        })
}
