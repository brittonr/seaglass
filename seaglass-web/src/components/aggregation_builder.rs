use dioxus::prelude::*;
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports Seaglass UI adapters instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        reason = "the web composition imports the Seaglass input adapter instead of crossing the boundary into Rats"
    )
)]
use seaglass_ui::components::inputs::Input;
use seaglass_viewmodel::display::aggregation_logic::*;
use seaglass_viewmodel::display::style_builders;

fn aggregation_index(index: usize) -> Option<u64> {
    match u64::try_from(index) {
        Ok(index) => Some(index),
        Err(_) => {
            tracing::error!("Aggregation index {} does not fit in u64", index);
            None
        }
    }
}

/// Sync aggregation state to the parent component.
/// Encapsulates the repeated update-serialize-set-emit pattern.
fn sync_aggregations(
    aggregations: &mut Signal<Vec<AggregationConfig>>,
    value_signal: &mut Signal<String>,
    on_change: &EventHandler<()>,
    updated: Vec<AggregationConfig>,
) {
    aggregations.set(updated.clone());
    if let Ok(json) = serialize_aggregations(&updated) {
        value_signal.set(json);
        on_change.call(());
    }
}

#[component]
pub fn AggregationBuilderInput(
    mut value_signal: Signal<String>,
    available_columns: Vec<String>,
    on_change: EventHandler<()>,
) -> Element {
    let mut aggregations = use_signal(|| parse_aggregations(&value_signal.read()));

    let available_functions = aggregation_function_options();

    rsx! {
        div {
            class: "aggregation-builder-input",
            "data-testid": "aggregation-builder",
            style: "border: 1px solid var(--color-border-primary); padding: var(--space-md);",
            div {
                class: "aggregation-header",
                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: var(--space-md);",
                span { class: "text-sm font-medium", "Aggregations" }
                {
                    let cols = available_columns.clone();
                    rsx! {
                        Button {
                            variant: ButtonVariant::Secondary,
                            scale: ButtonSize::Small,
                            class: "btn-ghost",
                            onclick: move |_| {
                                let default_col = cols.first().cloned().unwrap_or("*".to_string());
                                let updated = add_aggregation(&aggregations(), &default_col);
                                sync_aggregations(&mut aggregations, &mut value_signal, &on_change, updated);
                            },
                            "\u{2795} Add"
                        }
                    }
                }
            }
            AggregationList {
                aggregations, value_signal, on_change,
                available_columns, available_functions,
            }
        }
    }
}

/// Pure: available aggregation function options
fn aggregation_function_options() -> Vec<(&'static str, &'static str)> {
    vec![
        ("count", "Count"),
        ("sum", "Sum"),
        ("avg", "Average"),
        ("min", "Minimum"),
        ("max", "Maximum"),
        ("count_distinct", "Count Distinct"),
    ]
}

/// Aggregation rows with empty state and JSON preview
#[component]
fn AggregationList(
    aggregations: Signal<Vec<AggregationConfig>>,
    value_signal: Signal<String>,
    on_change: EventHandler<()>,
    available_columns: Vec<String>,
    available_functions: Vec<(&'static str, &'static str)>,
) -> Element {
    rsx! {
        div { class: "aggregation-list", style: "{style_builders::aggregation_list_style()}",
            if aggregations().is_empty() {
                div { class: "text-xs text-secondary text-center",
                    style: "padding: var(--space-xl);",
                    "No aggregations defined. Click 'Add' to create one."
                }
            }
            for (idx, agg) in aggregations().iter().enumerate() {
                AggregationRow {
                    key: "agg-{agg.column}-{agg.function}",
                    agg: agg.clone(), idx, aggregations, value_signal, on_change,
                    available_columns: available_columns.clone(),
                    available_functions: available_functions.clone(),
                }
            }
        }
        if !aggregations().is_empty() {
            details { class: "mt-xs", style: "font-size: var(--font-size-xs);",
                summary { class: "cursor-pointer text-secondary", "View JSON" }
                pre { class: "bg-secondary p-xs text-xs",
                    style: "{style_builders::preview_container_style()}",
                    "{format_aggregation_json(&aggregations())}"
                }
            }
        }
    }
}

/// Single aggregation row: column, function, alias, remove.
#[component]
fn AggregationRow(
    agg: AggregationConfig,
    idx: usize,
    mut aggregations: Signal<Vec<AggregationConfig>>,
    mut value_signal: Signal<String>,
    on_change: EventHandler<()>,
    available_columns: Vec<String>,
    available_functions: Vec<(&'static str, &'static str)>,
) -> Element {
    rsx! {
        div {
            class: "aggregation-row",
            style: "display: grid; grid-template-columns: 1fr 1fr 1fr auto; gap: var(--space-md); align-items: center; padding: var(--space-md); background: var(--color-bg-secondary);",
            div {
                select {
                    class: "form-select", value: "{agg.column}",
                    onchange: move |e| {
                        let Some(index) = aggregation_index(idx) else {
                            return;
                        };
                        if let Some(updated) =
                            update_aggregation_column(&aggregations(), index, &e.value())
                        {
                            sync_aggregations(&mut aggregations, &mut value_signal, &on_change, updated);
                        }
                    },
                    option { value: "*", "All rows (*)" }
                    for col in &available_columns {
                        option { key: "{col}", value: "{col}", "{col}" }
                    }
                }
            }
            div {
                select {
                    class: "form-select", value: "{agg.function}",
                    onchange: move |e| {
                        let Some(index) = aggregation_index(idx) else {
                            return;
                        };
                        if let Some(updated) =
                            update_aggregation_function(&aggregations(), index, &e.value())
                        {
                            sync_aggregations(&mut aggregations, &mut value_signal, &on_change, updated);
                        }
                    },
                    for (value, label) in &available_functions {
                        option { key: "{value}", value: "{value}", "{label}" }
                    }
                }
            }
            div {
                Input {
                    class: "form-input",
                    placeholder: "Alias",
                    value: agg.alias.clone(),
                    oninput: move |value: String| {
                        let Some(index) = aggregation_index(idx) else {
                            return;
                        };
                        if let Some(updated) =
                            update_aggregation_alias(&aggregations(), index, &value)
                        {
                            sync_aggregations(&mut aggregations, &mut value_signal, &on_change, updated);
                        }
                    },
                }
            }
            Button {
                variant: ButtonVariant::Error,
                scale: ButtonSize::Small,
                class: "btn-ghost",
                onclick: move |_| {
                    let Some(index) = aggregation_index(idx) else {
                        return;
                    };
                    if let Some(updated) = remove_aggregation(&aggregations(), index) {
                        sync_aggregations(&mut aggregations, &mut value_signal, &on_change, updated);
                    }
                },
                "✕"
            }
        }
    }
}
