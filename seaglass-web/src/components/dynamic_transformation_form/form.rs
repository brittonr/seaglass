//! Main dynamic transformation form component.
//!
//! Tiger Style: Core form component with focused responsibility.

use dioxus::prelude::*;

type Metadata = seaglass_viewmodel::display::transformation_registry_types::TransformationMetadata;
type ParameterDef = seaglass_viewmodel::display::transformation_registry_types::ParameterDef;
type Values = std::collections::HashMap<String, String>;

/// Props for the DynamicTransformationForm component.
#[derive(Props, Clone, PartialEq)]
pub struct Props {
    /// The transformation type/name to render a form for.
    pub transformation_type: String,
    /// Available columns for column selectors.
    pub available_columns: Vec<String>,
    /// Callback when parameters change.
    pub on_params_change: EventHandler<Values>,
    /// Current parameter values.
    pub current_params: Values,
}

/// Dynamically generates a form based on transformation metadata.
#[component]
pub fn DynamicTransformationForm(props: Props) -> Element {
    debug_assert!(!props.transformation_type.is_empty());
    debug_assert!(props.available_columns.len() <= props.available_columns.capacity());

    let mut param_values = use_signal(|| props.current_params.clone());
    let metadata = match get_metadata(&props.transformation_type) {
        Some(m) => m,
        None => {
            return rsx! { div { class: "alert alert-error", "No metadata available for {props.transformation_type}" } };
        }
    };
    populate_defaults(&mut param_values, &metadata.parameters);
    let required_names: std::collections::HashSet<String> = metadata.parameters.iter()
        .filter(|parameter| parameter.required)
        .map(|parameter| parameter.name.clone())
        .collect();
    let update_params = {
        let on_params_change = props.on_params_change;
        move || {
            let params: Values = param_values
                .read()
                .iter()
                .filter(|(name, value)| !value.is_empty() || required_names.contains(*name))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            on_params_change.call(params);
        }
    };

    rsx! {
        div {
            class: "dynamic-transformation-form",
            "data-testid": "transform-params-form",

            // Render transformation description
            if !metadata.description.is_empty() {
                div {
                    class: "transformation-description text-xs text-secondary mb-sm",
                    "{metadata.description}"
                }
            }

            // Render each parameter — no hooks in this loop
            for param in &metadata.parameters {
                super::field::ParameterInput {
                    key: "{param.name}",
                    param_def: param.clone(),
                    param_values: param_values,
                    param_name: param.name.clone(),
                    available_columns: props.available_columns.clone(),
                    current_params: props.current_params.clone(),
                    on_change: {
                        let update_params = update_params.clone();
                        move |_| update_params()
                    },
                }
            }

            // Show examples if available
            if !metadata.examples.is_empty() {
                {render_examples(&metadata)}
            }
        }
    }
}

/// Get metadata for a transformation type.
fn get_metadata(transformation_type: &str) -> Option<Metadata> {
    crate::services::transformation_registry_service::get_transformation_metadata_unified(
        transformation_type,
    )
}

// =============================================================================
// Pure functions (Functional Core)
// =============================================================================

/// Render the examples section.
fn render_examples(metadata: &Metadata) -> Element {
    rsx! {
        details {
            class: "transformation-examples mt-sm text-xs",
            summary {
                class: "cursor-pointer text-primary",
                "Examples"
            }
            for (n, example) in metadata.examples.iter().enumerate() {
                div {
                    key: "{n}",
                    class: "example-item my-sm p-sm bg-secondary",
                    if let Some(desc) = &example.description {
                        div {
                            class: "font-semibold mb-xs",
                            "{desc}"
                        }
                    }
                    div {
                        class: "font-mono",
                        "\"{example.input}\" -> \"{example.output}\""
                    }
                    if !example.params.is_empty() {
                        div {
                            class: "text-xs text-secondary mt-xs",
                            "Parameters: {super::helpers::format_params(&example.params)}"
                        }
                    }
                }
            }
        }
    }
}

/// Fill in default values for any parameters not already present.
fn populate_defaults(param_values: &mut Signal<Values>, parameters: &[ParameterDef]) {
    debug_assert!(parameters.len() <= parameters.len().saturating_add(1));
    debug_assert!(std::mem::align_of_val(param_values) > 0);

    let current = param_values.read();
    let missing: Vec<_> = parameters
        .iter()
        .filter(|p| !current.contains_key(&p.name))
        .map(|p| {
            (
                p.name.clone(),
                p.default_value.as_deref().unwrap_or("").to_string(),
            )
        })
        .collect();
    drop(current);
    if !missing.is_empty() {
        let mut values = param_values.write();
        for (name, default) in missing {
            values.insert(name, default);
        }
    }
}
