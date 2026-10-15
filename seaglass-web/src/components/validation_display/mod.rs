//! Imperative shell: validation display component for rendering validation results and exports.

use dioxus::prelude::*;

mod dialog;
mod export;
mod indicator;
mod issues;
mod model;

pub use dialog::ValidationDialog;
pub use indicator::ColumnValidationIndicator;

#[derive(Props, Clone, PartialEq)]
pub struct PanelProps {
    pub validation_result: model::ResultData,
    pub show_details: Option<bool>,
    pub show_download: Option<bool>,
    pub pipeline_name: Option<String>,
    pub operation_context: Option<String>,
}

#[component]
pub fn ValidationDisplay(props: PanelProps) -> Element {
    let is_show_details = props.show_details.unwrap_or(true);
    let is_show_download = props.show_download.unwrap_or(true);
    let expanded_issues = use_signal(std::collections::HashSet::<u64>::new);
    let show_menu = use_signal(|| false);

    if props.validation_result.issues.is_empty() {
        return rsx! {};
    }

    let issue_groups = model::groups(&props.validation_result);

    rsx! {
        div { class: "validation-display my-sm",
            "data-testid": "validation-display",

            if should_show_header(&issue_groups, is_show_download) {
                div { class: "validation-header flex justify-between items-center mb-sm",
                    issues::SummaryHeader { tally: issue_groups.tally() }
                    if is_show_download {
                        export::Menu {
                            show_menu,
                            result: props.validation_result.clone(),
                            pipeline_name: props.pipeline_name.clone(),
                            operation_context: props.operation_context.clone(),
                        }
                    }
                }
            }

            issues::SectionList {
                issues: issue_groups.errors,
                kind: model::ERROR_SECTION,
                expanded_issues,
                visibility: model::SectionVisibility {
                    show_details: is_show_details,
                    always_visible: true,
                },
            }
            issues::SectionList {
                issues: issue_groups.warnings,
                kind: model::WARNING_SECTION,
                expanded_issues,
                visibility: model::SectionVisibility {
                    show_details: is_show_details,
                    always_visible: false,
                },
            }
            issues::SectionList {
                issues: issue_groups.infos,
                kind: model::INFO_SECTION,
                expanded_issues,
                visibility: model::SectionVisibility {
                    show_details: is_show_details,
                    always_visible: false,
                },
            }
        }
    }
}

fn should_show_header(issue_groups: &model::IssueGroups, is_show_download: bool) -> bool {
    debug_assert!(issue_groups.errors.len() <= issue_groups.errors.capacity());
    debug_assert!(issue_groups.warnings.len() <= issue_groups.warnings.capacity());
    !issue_groups.errors.is_empty() || !issue_groups.warnings.is_empty() || is_show_download
}
