use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::CrossPipelineValidationType;

fn parse_type(value: &str) -> CrossPipelineValidationType {
    match value {
        "ExactMatch" => CrossPipelineValidationType::ExactMatch,
        "FuzzyMatch" => CrossPipelineValidationType::FuzzyMatch,
        "RangeCheck" => CrossPipelineValidationType::RangeCheck,
        "RowCount" => CrossPipelineValidationType::RowCount,
        "Aggregation" => CrossPipelineValidationType::Aggregation,
        _ => CrossPipelineValidationType::ExactMatch,
    }
}

struct Selection<'a> {
    source_pipeline: &'a str,
    target_pipeline: &'a str,
}

fn can_run(selection: Selection<'_>) -> bool {
    !selection.source_pipeline.is_empty() && !selection.target_pipeline.is_empty()
}

#[component]
pub fn CrossPipelineView(
    available_pipelines: Vec<String>,
    available_columns: Vec<String>,
    on_validation_run: EventHandler<(String, String, CrossPipelineValidationType)>,
) -> Element {
    debug_assert!(available_columns.len() <= available_columns.capacity());

    let source_pipeline = use_signal(String::new);
    let target_pipeline = use_signal(String::new);
    let validation_type = use_signal(|| CrossPipelineValidationType::ExactMatch);

    rsx! {
        div {
            class: "cross-pipeline-view",
            "data-testid": "cross-pipeline-view",

            div {
                class: "cross-pipeline-header",
                h3 { "🔗 Cross-Pipeline Validation" }
                p { "Validate data consistency across multiple pipelines" }
            }

            div {
                class: "cross-pipeline-config",
                PipelineSelectors { source_pipeline, target_pipeline, available_pipelines }
                ValidationTypeSelector { validation_type }
                button {
                    class: "btn btn-primary btn-full-width",
                    onclick: move |_| {
                        if can_run(Selection {
                            source_pipeline: &source_pipeline(),
                            target_pipeline: &target_pipeline(),
                        }) {
                            on_validation_run.call((source_pipeline(), target_pipeline(), validation_type()));
                        }
                    },
                    "🚀 Run Validation"
                }
            }

            div { class: "cross-pipeline-placeholder", p { "Validation results will appear here" } }
        }
    }
}

#[component]
fn PipelineSelectors(
    mut source_pipeline: Signal<String>,
    mut target_pipeline: Signal<String>,
    available_pipelines: Vec<String>,
) -> Element {
    rsx! {
        div {
            class: "cross-pipeline-grid",
            div {
                label { class: "form-label", "Source Pipeline" }
                select {
                    class: "form-select",
                    value: "{source_pipeline()}",
                    onchange: move |event| { source_pipeline.set(event.value()); },
                    option { value: "", "Select source..." }
                    for pipeline in &available_pipelines {
                        option { key: "{pipeline}", value: "{pipeline}", "{pipeline}" }
                    }
                }
            }
            div {
                label { class: "form-label", "Target Pipeline" }
                select {
                    class: "form-select",
                    value: "{target_pipeline()}",
                    onchange: move |event| { target_pipeline.set(event.value()); },
                    option { value: "", "Select target..." }
                    for pipeline in &available_pipelines {
                        option { key: "{pipeline}", value: "{pipeline}", "{pipeline}" }
                    }
                }
            }
        }
    }
}

#[component]
fn ValidationTypeSelector(mut validation_type: Signal<CrossPipelineValidationType>) -> Element {
    rsx! {
        div {
            class: "form-field",
            label { class: "form-label", "Validation Type" }
            select {
                class: "form-select",
                value: "{validation_type():?}",
                onchange: move |event| {
                    validation_type.set(parse_type(&event.value()));
                },
                option { value: "ExactMatch", "Exact Match" }
                option { value: "FuzzyMatch", "Fuzzy Match" }
                option { value: "RangeCheck", "Range Check" }
                option { value: "RowCount", "Row Count" }
                option { value: "Aggregation", "Aggregation" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_type_accepts_known_value() {
        assert_eq!(
            super::parse_type("Aggregation"),
            super::CrossPipelineValidationType::Aggregation,
        );
    }

    #[test]
    fn parse_type_defaults_unknown_value() {
        assert_eq!(
            super::parse_type("unknown"),
            super::CrossPipelineValidationType::ExactMatch,
        );
    }

    #[test]
    fn can_run_accepts_source_and_target() {
        assert!(super::can_run(super::Selection {
            source_pipeline: "source",
            target_pipeline: "target",
        }));
    }

    #[test]
    fn can_run_rejects_missing_target() {
        assert!(!super::can_run(super::Selection {
            source_pipeline: "source",
            target_pipeline: "",
        }));
    }
}
