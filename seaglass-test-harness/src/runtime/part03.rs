#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn parse_app_state_reset_response(result: &str) -> Result<AppStateResetSnapshot, HarnessError> {
    let response: AppStateResetHookResponse = serde_json::from_str(result).map_err(|error| {
        HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "app state reset response parse failed: {error}"
        )))
    })?;

    if !response.found {
        return Err(HarnessError::AppStateResetUnavailable {
            reason: response
                .error
                .unwrap_or_else(|| "app state reset test hook missing".to_owned()),
        });
    }

    let snapshot = response
        .state
        .ok_or_else(|| HarnessError::AppStateResetUnavailable {
            reason: "app state reset hook returned no state".to_owned(),
        })?;
    if snapshot.ok {
        Ok(snapshot)
    } else {
        Err(HarnessError::AppStateResetFailed {
            reason: snapshot
                .error
                .unwrap_or_else(|| "app state reset returned ok=false".to_owned()),
        })
    }
}

fn parse_app_state_response(result: &str) -> Result<AppStateSnapshot, HarnessError> {
    let response: AppStateHookResponse = serde_json::from_str(result).map_err(|error| {
        app_state_unavailable(format!("app state response parse failed: {error}"))
    })?;

    if !response.found {
        return Err(app_state_unavailable(
            response
                .error
                .unwrap_or_else(|| "app state test hook missing".to_owned()),
        ));
    }

    let state = response
        .state
        .ok_or_else(|| app_state_unavailable("app state hook returned no state"))?;
    parse_app_state_snapshot(state)
}

fn parse_app_state_snapshot(value: serde_json::Value) -> Result<AppStateSnapshot, HarnessError> {
    require_app_state_shape(&value)?;
    let snapshot: AppStateSnapshot = serde_json::from_value(value).map_err(|error| {
        app_state_unavailable(format!("app state snapshot shape invalid: {error}"))
    })?;
    if snapshot.schema_version == APP_STATE_SCHEMA_VERSION {
        Ok(snapshot)
    } else {
        Err(HarnessError::AppStateUnsupportedVersion {
            version: snapshot.schema_version,
        })
    }
}

fn parse_app_readiness_response(result: &str) -> Result<AppReadinessSnapshot, HarnessError> {
    let response: AppReadinessHookResponse = serde_json::from_str(result).map_err(|error| {
        app_readiness_unavailable(format!("app readiness response parse failed: {error}"))
    })?;

    if !response.found {
        return Err(app_readiness_unavailable(
            response
                .error
                .unwrap_or_else(|| "app readiness test hook missing".to_owned()),
        ));
    }

    let state = response
        .state
        .ok_or_else(|| app_readiness_unavailable("app readiness hook returned no state"))?;
    parse_app_readiness_snapshot(state)
}

fn parse_app_readiness_snapshot(
    value: serde_json::Value,
) -> Result<AppReadinessSnapshot, HarnessError> {
    require_app_readiness_shape(&value)?;
    let snapshot: AppReadinessSnapshot = serde_json::from_value(value).map_err(|error| {
        app_readiness_unavailable(format!("app readiness snapshot shape invalid: {error}"))
    })?;
    if snapshot.schema_version != APP_READINESS_SCHEMA_VERSION {
        return Err(HarnessError::AppReadinessUnsupportedVersion {
            version: snapshot.schema_version,
        });
    }
    if snapshot.generation != APP_READINESS_GENERATION {
        return Err(HarnessError::AppReadinessStaleGeneration {
            generation: snapshot.generation,
        });
    }
    Ok(snapshot)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn require_app_state_shape(value: &serde_json::Value) -> Result<(), HarnessError> {
    require_app_state_field(value, "schemaVersion")?;
    require_app_state_field(value, "nodeCount")?;
    require_app_state_field(value, "transformationCount")?;
    require_app_state_field(value, "selectedNodeId")?;
    require_app_state_field(value, "commandPaletteOpen")?;
    let flow = require_app_state_field(value, "flow")?;
    require_app_state_field(flow, "available")?;
    require_app_state_field(flow, "edgeCount")?;
    let table = require_app_state_field(value, "table")?;
    require_app_state_field(table, "available")?;
    require_app_state_field(table, "ready")?;
    require_app_state_field(table, "nodeId")?;
    require_app_state_field(table, "rowCount")?;
    require_app_state_field(table, "columnCount")?;
    let pending = require_app_state_field(value, "pending")?;
    require_app_state_field(pending, "total")?;
    require_app_state_field(pending, "labels")?;
    Ok(())
}

fn require_app_state_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a serde_json::Value, HarnessError> {
    value
        .get(field)
        .ok_or_else(|| app_state_unavailable(format!("app state snapshot missing field: {field}")))
}

fn app_state_unavailable(reason: impl Into<String>) -> HarnessError {
    HarnessError::AppStateUnavailable {
        reason: reason.into(),
    }
}

fn require_app_readiness_shape(value: &serde_json::Value) -> Result<(), HarnessError> {
    require_app_readiness_field(value, "schemaVersion")?;
    require_app_readiness_field(value, "generation")?;
    require_app_readiness_milestone(value, "wasmBoot")?;
    require_app_readiness_milestone(value, "fixtureLoad")?;
    require_app_readiness_milestone(value, "pipelineExecution")?;
    require_app_readiness_milestone(value, "dataTableRender")?;
    require_app_readiness_milestone(value, "fileImport")?;
    require_app_readiness_milestone(value, "autosaveIdle")?;
    require_app_readiness_milestone(value, "demoEvidence")?;
    require_app_readiness_field(value, "errors")?;
    Ok(())
}

fn require_app_readiness_milestone(
    value: &serde_json::Value,
    field: &'static str,
) -> Result<(), HarnessError> {
    let milestone = require_app_readiness_field(value, field)?;
    require_app_readiness_field(milestone, "state")?;
    require_app_readiness_field(milestone, "detail")?;
    Ok(())
}

fn require_app_readiness_field<'a>(
    value: &'a serde_json::Value,
    field: &'static str,
) -> Result<&'a serde_json::Value, HarnessError> {
    value.get(field).ok_or_else(|| {
        app_readiness_unavailable(format!("app readiness snapshot missing field: {field}"))
    })
}

fn app_readiness_unavailable(reason: impl Into<String>) -> HarnessError {
    HarnessError::AppReadinessUnavailable {
        reason: reason.into(),
    }
}

fn app_idle_timeout_error(timeout: std::time::Duration, state: Option<AppIdleStateSnapshot>) -> HarnessError {
    let (pending_total, pending_labels) = match state {
        Some(snapshot) => (snapshot.pending_total, snapshot.pending_labels),
        None => (0, Vec::new()),
    };

    HarnessError::AppIdleTimeout {
        timeout,
        pending_total,
        pending_labels,
    }
}

fn app_state_timeout_error(
    timeout: std::time::Duration,
    condition: String,
    state: Option<AppStateSnapshot>,
) -> HarnessError {
    match state {
        Some(snapshot) => HarnessError::AppStateTimeout {
            timeout,
            condition,
            node_count: Some(snapshot.node_count),
            selected_node_id: snapshot.selected_node_id,
            pending_labels: snapshot.pending.labels,
        },
        None => HarnessError::AppStateTimeout {
            timeout,
            condition,
            node_count: None,
            selected_node_id: None,
            pending_labels: Vec::new(),
        },
    }
}

fn app_readiness_timeout_error(
    timeout: std::time::Duration,
    milestone: AppReadinessMilestoneName,
    state: Option<AppReadinessSnapshot>,
) -> HarnessError {
    match state {
        Some(snapshot) => {
            let observed = milestone.milestone(&snapshot);
            HarnessError::AppReadinessTimeout {
                timeout,
                milestone: milestone.label().to_owned(),
                last_state: Some(format!("{:?}: {}", observed.state, observed.detail)),
                errors: snapshot.errors,
            }
        }
        None => HarnessError::AppReadinessTimeout {
            timeout,
            milestone: milestone.label().to_owned(),
            last_state: None,
            errors: Vec::new(),
        },
    }
}

fn app_readiness_error(
    milestone: AppReadinessMilestoneName,
    snapshot: AppReadinessSnapshot,
) -> HarnessError {
    let observed = milestone.milestone(&snapshot);
    HarnessError::AppReadinessError {
        milestone: milestone.label().to_owned(),
        detail: observed.detail.clone(),
        errors: snapshot.errors,
    }
}
