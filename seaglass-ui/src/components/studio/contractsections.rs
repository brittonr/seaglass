//! Pure Dioxus sections for Datalog Contracts, Lineage, and Bidirectional `.ncl` Patch Diffs.

use dioxus::prelude::*;

#[component]
pub(super) fn DatalogContractSummarySection(
    summary: super::workbenchmodel::DatalogContractSummaryDto,
) -> Element {
    let receipt_prefix = summary.receipt_prefix().map(str::to_string);
    let edge_count = summary.provenance_edges.len();

    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Default,
            padding: crate::components::cards::CardPadding::Small,
            class: "studio-datalog-contracts".to_string(),
            div { class: "studio-section-header",
                span { class: "studio-section-title", "Datalog Contracts & Lineage" }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Success,
                    scale: crate::components::badges::BadgeSize::Small,
                    "Pass: {summary.contracts_passed}"
                }
                if summary.contracts_failed > 0 {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Error,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Fail: {summary.contracts_failed}"
                    }
                } else {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Secondary,
                        scale: crate::components::badges::BadgeSize::Small,
                        "Fail: 0"
                    }
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Info,
                    scale: crate::components::badges::BadgeSize::Small,
                    "Edges: {edge_count}"
                }
                if let Some(prefix) = receipt_prefix {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "B3 {prefix}"
                    }
                }
            }
            for (idx, violation) in summary.violations.into_iter().enumerate() {
                div {
                    key: "{idx}",
                    class: "studio-contract-violation",
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Error,
                        scale: crate::components::badges::BadgeSize::Small,
                        "{violation.rule_id}"
                    }
                    span { "{violation.target}: {violation.message}" }
                }
            }
            for (idx, edge) in summary.provenance_edges.into_iter().enumerate() {
                div {
                    key: "{idx}",
                    class: "studio-provenance-edge",
                    span { "{edge.source_column} -> {edge.target_column}" }
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "{edge.derivation_op}"
                    }
                    if let Some(rule_id) = edge.rule_id {
                        crate::components::badges::Badge {
                            variant: crate::components::badges::BadgeVariant::Secondary,
                            scale: crate::components::badges::BadgeSize::Small,
                            "{rule_id}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn NickelPatchDiffSection(
    patch_preview: super::workbenchmodel::NickelPatchPreviewDto,
    is_loading: bool,
    on_apply_nickel_patch: Option<EventHandler<()>>,
    on_discard_nickel_patch: Option<EventHandler<()>>,
) -> Element {
    let source_prefix = patch_preview.source_digest_prefix().map(str::to_string);
    let hunk_count = patch_preview.hunks.len();

    rsx! {
        crate::components::cards::Card {
            variant: crate::components::cards::CardVariant::Default,
            padding: crate::components::cards::CardPadding::Small,
            class: "studio-nickel-patch-diff".to_string(),
            div { class: "studio-section-header",
                span { class: "studio-section-title", "Bidirectional .ncl Patch Diff ({hunk_count} hunk(s))" }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Success,
                    scale: crate::components::badges::BadgeSize::Small,
                    "+{patch_preview.added_line_count}"
                }
                crate::components::badges::Badge {
                    variant: crate::components::badges::BadgeVariant::Error,
                    scale: crate::components::badges::BadgeSize::Small,
                    "-{patch_preview.removed_line_count}"
                }
                if !patch_preview.direction.is_empty() {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Secondary,
                        scale: crate::components::badges::BadgeSize::Small,
                        "{patch_preview.direction}"
                    }
                }
                if let Some(prefix) = source_prefix {
                    crate::components::badges::Badge {
                        variant: crate::components::badges::BadgeVariant::Info,
                        scale: crate::components::badges::BadgeSize::Small,
                        "B3 {prefix}"
                    }
                }
            }
            if patch_preview.hunks.is_empty() {
                div { class: "studio-empty-state", "No pending .ncl line differences." }
            } else {
                for (idx, hunk) in patch_preview.hunks.into_iter().enumerate() {
                    div {
                        key: "{idx}",
                        class: "studio-nickel-hunk",
                        div { class: "studio-nickel-hunk-header",
                            span { "@@ lines {hunk.line_start}..{hunk.line_end} @@" }
                            if let Some(prefix) = hunk.digest_prefix() {
                                crate::components::badges::Badge {
                                    variant: crate::components::badges::BadgeVariant::Secondary,
                                    scale: crate::components::badges::BadgeSize::Small,
                                    "hunk {prefix}"
                                }
                            }
                        }
                        for (b_idx, line) in hunk.before_lines.into_iter().enumerate() {
                            div { key: "b-{b_idx}", class: "studio-diff-line-removed", "- {line}" }
                        }
                        for (a_idx, line) in hunk.after_lines.into_iter().enumerate() {
                            div { key: "a-{a_idx}", class: "studio-diff-line-added", "+ {line}" }
                        }
                    }
                }
            }
            if patch_preview.has_unapplied_changes {
                div { class: "studio-toolbar-row",
                    if let Some(handler) = on_apply_nickel_patch {
                        crate::components::buttons::Button {
                            variant: crate::components::buttons::ButtonVariant::Primary,
                            scale: crate::components::buttons::ButtonSize::Small,
                            is_disabled: is_loading,
                            onclick: move |_| handler.call(()),
                            "Apply .ncl Patch"
                        }
                    }
                    if let Some(handler) = on_discard_nickel_patch {
                        crate::components::buttons::Button {
                            variant: crate::components::buttons::ButtonVariant::Secondary,
                            scale: crate::components::buttons::ButtonSize::Small,
                            is_disabled: is_loading,
                            onclick: move |_| handler.call(()),
                            "Discard Diff"
                        }
                    }
                }
            }
        }
    }
}
