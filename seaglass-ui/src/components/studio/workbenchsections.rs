//! Pure Dioxus sections for Hybrid Offload Status and Semantic Table Diff Summary.

use dioxus::prelude::*;

const BYTES_PER_MIB: u64 = 1_048_576;

#[component]
pub(super) fn HybridOffloadStatusSection(
    status: super::workbenchmodel::HybridOffloadStatusDto,
) -> Element {
    let mode_variant = match status.execution_mode {
        super::workbenchmodel::OffloadExecutionMode::LocalWasm => {
            crate::components::badges::BadgeVariant::Info
        }
        super::workbenchmodel::OffloadExecutionMode::DaemonOffload => {
            crate::components::badges::BadgeVariant::Primary
        }
    };
    let mode_label = status.execution_mode.badge_label();
    let payload_label = format_bytes_label(status.payload_bytes);
    let threshold_label = format_bytes_label(status.threshold_bytes);
    let receipt_prefix = status.receipt_prefix().map(str::to_string);

    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Secondary,
            padding: crate::components::cards::CardPadding::Small,
            class: "studio-hybrid-offload".to_string(),
            div { class: "studio-section-title", "Hybrid Execution Plane" }
            div { class: "studio-toolbar-row",
                crate::components::badges::Badge {
                    variant: mode_variant,
                    scale: crate::components::badges::BadgeSize::Small,
                    "{mode_label}"
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Secondary,
                    scale: crate::components::badges::BadgeSize::Small,
                    "Payload: {payload_label} / Threshold: {threshold_label}"
                }
                if status.is_daemon_reachable {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Success,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Daemon Reachable"
                    }
                } else {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Warning,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Daemon Offline"
                    }
                }
                if status.is_out_of_core_active {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Warning,
                        scale: crate::components::badges::BadgeSize::Small,
                        "OOC STREAMING"
                    }
                }
                if let Some(chunks) = status.chunks_processed {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Chunks: {chunks}"
                    }
                }
                if let Some(rows_out) = status.rows_out {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Rows Out: {rows_out}"
                    }
                }
                if let Some(prefix) = receipt_prefix {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Success,
                        scale: crate::components::badges::BadgeSize::Small,
                        "B3 {prefix}"
                    }
                }
            }
            if !status.reason.is_empty() {
                div { class: "studio-offload-reason", "{status.reason}" }
            }
        }
    }
}

#[component]
pub(super) fn TableDiffSummarySection(diff: super::workbenchmodel::TableDiffSummaryDto) -> Element {
    let has_drift = diff.has_drift();
    let schema_drift = diff.schema_drift_count();
    let receipt_prefix = diff.receipt_prefix().map(str::to_string);

    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Default,
            padding: crate::components::cards::CardPadding::Small,
            class: "studio-table-diff".to_string(),
            div { class: "studio-section-header",
                span { class: "studio-section-title", "Semantic Table Diff Summary" }
                if has_drift {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Warning,
                        scale: crate::components::badges::BadgeSize::Small,
                        "DRIFT DETECTED"
                    }
                } else {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Success,
                        scale: crate::components::badges::BadgeSize::Small,
                        "IDENTICAL"
                    }
                }
                if diff.are_values_redacted {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Secondary,
                        scale: crate::components::badges::BadgeSize::Small,
                        "VALUES REDACTED"
                    }
                }
                if let Some(prefix) = receipt_prefix {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "RECEIPT B3 {prefix}"
                    }
                }
            }
            div { class: "studio-toolbar-row",
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Success,
                    scale: crate::components::badges::BadgeSize::Small,
                    "+{diff.added_rows} added"
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Error,
                    scale: crate::components::badges::BadgeSize::Small,
                    "-{diff.removed_rows} removed"
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Warning,
                    scale: crate::components::badges::BadgeSize::Small,
                    "~{diff.modified_rows} modified"
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Secondary,
                    scale: crate::components::badges::BadgeSize::Small,
                    "={diff.unchanged_rows} unchanged"
                }
                if schema_drift > 0 {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Warning,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Schema Drift: {schema_drift}"
                    }
                }
            }
            if !diff.added_columns.is_empty() {
                div { class: "studio-diff-schema-line", "Added cols: {diff.added_columns.join(\", \")}" }
            }
            if !diff.removed_columns.is_empty() {
                div { class: "studio-diff-schema-line", "Removed cols: {diff.removed_columns.join(\", \")}" }
            }
            for change in diff.type_changes {
                div {
                    key: "{change.column}",
                    class: "studio-diff-type-change",
                    "Type drift · {change.column}: {change.left_type} -> {change.right_type}"
                }
            }
        }
    }
}

fn format_bytes_label(bytes: u64) -> String {
    if bytes >= BYTES_PER_MIB {
        let mib = bytes / BYTES_PER_MIB;
        format!("{mib} MiB")
    } else if bytes >= 1024 {
        let kib = bytes / 1024;
        format!("{kib} KiB")
    } else {
        format!("{bytes} B")
    }
}
