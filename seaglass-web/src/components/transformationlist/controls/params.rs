//! Dynamic parameter renderer bridge for transformation controls.

use dioxus::prelude::*;

type Values = std::collections::HashMap<String, String>;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub transformation_type: String,
    pub params_string: String,
    pub available_columns: Vec<String>,
    pub on_params_change: EventHandler<String>,
}

#[component]
pub(super) fn Renderer(props: Props) -> Element {
    let transformation_type = props.transformation_type.clone();
    if transformation_type.is_empty() {
        return rsx! {};
    }
    let params_map =
        seaglass_viewmodel::display::transformation_params_logic::parse_params_string(
            seaglass_viewmodel::display::transformation_params_logic::ParseParamsInput {
                transformation_type: &transformation_type,
                params_str: &props.params_string,
                separator_str: "",
            },
        );
    rsx! {
        crate::components::dynamic_transformation_form::DynamicTransformationForm {
            key: "{transformation_type}",
            transformation_type: transformation_type.clone(),
            available_columns: props.available_columns,
            current_params: params_map,
            on_params_change: move |new_params: Values| {
                props.on_params_change.call(
                    seaglass_viewmodel::display::transformation_params_logic::serialize_registry_params(&new_params)
                );
            },
        }
    }
}
