//! Reactive action dispatchers for process-port catalog, preview, discover, and hot-reload.

use dioxus::prelude::*;

pub(super) fn spawn_refresh_catalog(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    url: String,
    config_paths: Vec<String>,
) {
    debug_assert_ne!(url, "");
    debug_assert!(config_paths.len() <= 256);
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = if config_paths.is_empty() {
            crate::services::processports::fetch_process_ports(&url).await
        } else {
            crate::services::processports::attach_process_ports(
                &url,
                &crate::services::processports::DaemonAttachRequestDto { config_paths },
            )
            .await
        };
        let mut guard = state_signal.write();
        match result {
            Ok(catalog) => {
                guard.set_providers(crate::services::processports::map_daemon_catalog_to_studio(
                    &catalog,
                ));
                guard.status_message = Some(format!(
                    "Loaded {} attached process-port provider(s).",
                    catalog.provider_count
                ));
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_run_preview(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    url: String,
    request: crate::services::processports::DaemonLivePreviewRequestDto,
) {
    debug_assert_ne!(url, "");
    debug_assert!(request.max_rows > 0);
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = crate::services::processports::evaluate_live_preview(&url, &request).await;
        let mut guard = state_signal.write();
        match result {
            Ok(response) => {
                let row_count = response.total_row_count;
                let mapped_preview =
                    crate::services::processports::map_daemon_preview_to_studio(&response);
                let datalog_summary =
                    crate::services::offload::build_datalog_summary_from_preview(&mapped_preview);
                guard.set_preview(mapped_preview);
                guard.set_streaming_telemetry(
                    crate::services::processports::map_daemon_preview_telemetry(&response),
                );
                guard.set_datalog_contracts(datalog_summary);
                guard.status_message = Some(format!(
                    "Live preview evaluated ({row_count} total row(s))."
                ));
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_discover_ports(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    url: String,
) {
    debug_assert_ne!(url, "");
    let is_http = url.starts_with("http://") || url.starts_with("https://");
    debug_assert!(is_http || !url.is_empty());
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = crate::services::processports::discover_process_ports(&url).await;
        let mut guard = state_signal.write();
        match result {
            Ok(discovered) => {
                let summary =
                    crate::services::processports::map_daemon_discover_to_attestation_summary(
                        &discovered,
                    );
                guard.set_attestation_summary(summary);
                guard.is_loading = false;
                guard.status_message = Some(format!(
                    "Discovered {} descriptor(s) ({} pinned match, {} drift).",
                    discovered.discovered_count,
                    discovered.pinned_match_count,
                    discovered.pinned_drift_count
                ));
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_reload_ports(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    url: String,
) {
    debug_assert_ne!(url, "");
    let is_http = url.starts_with("http://") || url.starts_with("https://");
    debug_assert!(is_http || !url.is_empty());
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = crate::services::processports::reload_process_ports(&url).await;
        let mut guard = state_signal.write();
        match result {
            Ok(reloaded) => {
                let (providers, summary) =
                    crate::services::processports::map_daemon_reload_to_studio(&reloaded);
                guard.set_providers(providers);
                guard.set_attestation_summary(summary);
                guard.status_message = Some(format!(
                    "Hot-reloaded {} provider(s) ({} pinned, {} drifted).",
                    reloaded.reloaded_count, reloaded.pinned_count, reloaded.drifted_count
                ));
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}
