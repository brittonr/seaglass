//! Main row for transformation selection and add action.

use dioxus::prelude::*;

#[derive(Props, Clone, PartialEq)]
pub(super) struct Props {
    pub available_transformations: Vec<String>,
    pub available_columns: Vec<String>,
    pub selected_transformation: Signal<String>,
    pub column_name_signal: Signal<String>,
    pub params_signal: Signal<String>,
    pub output_mode_signal: Signal<String>,
    pub custom_column_signal: Signal<String>,
    pub is_show_column_select: bool,
    pub on_add: EventHandler<()>,
}

#[component]
pub(super) fn MainRow(props: Props) -> Element {
    let (mut sel, mut col, mut mode, mut custom) = (
        props.selected_transformation,
        props.column_name_signal,
        props.output_mode_signal,
        props.custom_column_signal,
    );
    let suggest = move || {
        if mode.read().as_str() == "newcolumn" && !col.read().is_empty() {
            custom.set(format!("{}_{}", col.read(), sel().to_lowercase()));
        }
    };
    let on_col = {
        let mut s = suggest;
        move |value: String| {
            col.set(value);
            s();
        }
    };
    let on_sel = {
        let mut s = suggest;
        let mut params = props.params_signal;
        move |value: String| {
            tracing::info!("Transformation selected: '{value}'");
            params.set(String::new());
            custom.set(String::new());
            sel.set(value.clone());
            let kind: seaglass_types::parsed::TransformationType =
                value.parse().expect("infallible transformation name");
            let dataset_scoped = kind.is_data_operation();
            let is_new_column = !dataset_scoped
                && seaglass_display_model::transformation_ui_model::default_output_mode(&value)
                    == "new_column";
            mode.set(if is_new_column { "newcolumn" } else { "replace" }.into());
            s();
        }
    };

    rsx! {
        div {
            class: "transformation-main-row",
            div {
                "data-testid": "transform-type-select",
                seaglass_ui::components::SearchableSelect {
                    options: props.available_transformations.clone(),
                    value: sel(),
                    on_change: on_sel,
                    placeholder: "Select transformation",
                    class: "compact",
                }
            }
            if props.is_show_column_select {
                div {
                    "data-testid": "transform-column-select",
                    crate::components::column::select::view::View {
                        value: col.read().clone(),
                        on_change: on_col,
                        available_columns: props.available_columns.clone(),
                        placeholder: "Select source column".to_string(),
                        class: "transformation-column-select compact-inline".to_string(),
                    }
                }
            }
            button {
                class: "btn btn-primary btn-icon btn-sm",
                "data-testid": "transform-add-button",
                onclick: move |_| props.on_add.call(()),
                "+"
            }
        }
    }
}
