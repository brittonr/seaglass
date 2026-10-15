//! Transformation controls panel for adding new transformations.

mod params;
mod row;
mod secondary;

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
    pub on_add: EventHandler<()>,
}

pub(super) fn should_show_column_select(transformation_type: &str) -> bool {
    use seaglass_types::parsed::TransformationType;
    let kind: TransformationType = transformation_type.parse().expect("infallible transformation name");
    kind.requires_source_column()
        && !matches!(kind, TransformationType::RemoveColumn | TransformationType::ReorderColumns)
}

#[component]
pub(super) fn TransformationControls(props: Props) -> Element {
    let is_show_column_select = should_show_column_select(&(props.selected_transformation)());
    let selected_kind: seaglass_types::parsed::TransformationType =
        (props.selected_transformation)().parse().expect("infallible transformation name");
    rsx! {
        div {
            class: "transformation-controls-panel compact",
            "data-testid": "transformation-controls",
            row::MainRow {
                available_transformations: props.available_transformations.clone(),
                available_columns: props.available_columns.clone(),
                selected_transformation: props.selected_transformation,
                column_name_signal: props.column_name_signal,
                output_mode_signal: props.output_mode_signal,
                params_signal: props.params_signal,
                custom_column_signal: props.custom_column_signal,
                is_show_column_select,
                on_add: props.on_add,
            }
            secondary::Secondary {
                available_columns: props.available_columns.clone(),
                selected_transformation: props.selected_transformation,
                params_signal: props.params_signal,
                output_mode_signal: props.output_mode_signal,
                custom_column_signal: props.custom_column_signal,
                is_show_output_mode: !selected_kind.is_data_operation(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN_SCOPED_TRANSFORMATION: &str = "UpperCase";
    const UNKNOWN_TRANSFORMATION: &str = "UnknownCustomTransform";
    const EMPTY_TRANSFORMATION: &str = "";
    const DATASET_SCOPED_TRANSFORMATIONS: &[&str] = &[
        "Filter", "Sort", "Deduplicate", "SqlQuery", "Join", "ComputedColumn", "Aggregate", "GroupBy",
    ];

    #[test]
    fn column_scoped_transformations_show_column_select() {
        assert!(should_show_column_select(COLUMN_SCOPED_TRANSFORMATION));
    }

    #[test]
    fn source_aggregates_show_column_but_dataset_transforms_do_not() {
        for kind in ["Sum", "Count", "Average", "Min", "Max"] {
            assert!(should_show_column_select(kind), "{kind} requires a source column");
        }
        assert!(!should_show_column_select("ComputedColumn"));
    }

    #[test]
    fn dataset_scoped_transformations_hide_column_select() {
        for transformation in DATASET_SCOPED_TRANSFORMATIONS {
            assert!(!should_show_column_select(transformation));
        }
    }

    #[test]
    fn unknown_or_empty_transformations_fail_open_to_column_select() {
        assert!(should_show_column_select(UNKNOWN_TRANSFORMATION));
        assert!(should_show_column_select(EMPTY_TRANSFORMATION));
    }

    #[test]
    fn registry_picker_form_and_add_create_valid_configs() {
        use crate::services::transformation_registry_service as service;
        use seaglass_viewmodel::display::transformation_params_logic::serialize_registry_params;
        use std::collections::HashMap;
        let available = service::get_available_transformation_names();
        for (name, column, values, required_field) in [
            ("SqlQuery", "", HashMap::from([("query".to_string(), "SELECT id, name FROM input".to_string())]), "query"),
            ("Filter", "", HashMap::from([("where_clause".to_string(), "id > 1".to_string())]), "where_clause"),
            ("FillNull", "category", HashMap::from([("value".to_string(), "A, B".to_string())]), "value"),
            ("PadRight", "category", HashMap::from([
                ("length".to_string(), "10".to_string()), ("fill_char".to_string(), " ".to_string())
            ]), "length"),
            ("Sum", "amount", HashMap::new(), "group_by"),
            ("ComputedColumn", "", HashMap::from([
                ("expression".to_string(), "amount * 2".to_string()),
                ("output_column".to_string(), "total".to_string()),
            ]), "output_column"),
        ] {
            assert!(available.iter().any(|entry| entry == name), "{name} missing from picker");
            assert_eq!(should_show_column_select(name), !column.is_empty());
            let metadata = service::get_transformation_metadata(name).unwrap().unwrap();
            assert!(metadata.parameters.iter().any(|parameter| parameter.name == required_field));
            let params = serialize_registry_params(&values);
            let created = service::create_transformation(service::TransformationCreateRequest {
                kind: name,
                column,
                params: &params,
                separator: ",",
            }).unwrap();
            assert_eq!(created.type_name.as_str(), name);
            if name == "PadRight" {
                assert_eq!(created.params.unwrap()["fill_char"], " ");
            } else if name == "Filter" {
                assert_eq!(created.where_clause.as_deref(), Some("id > 1"));
            } else if name == "ComputedColumn" {
                assert_eq!(created.output_mode,
                    seaglass_types::pipeline::OutputMode::CustomColumn("total".to_string()));
            }
        }
    }
}
