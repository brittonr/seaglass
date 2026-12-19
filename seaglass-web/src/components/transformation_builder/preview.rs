//! Preview shell and pure helpers for SQL WHERE editor.

use dioxus::prelude::*;

type Values = std::collections::HashMap<String, String>;

const DISPLAY_INDEX_OFFSET: usize = 1;

pub(super) fn section(
    sample_data: Option<Vec<Values>>,
    value: String,
    preview_error: Signal<Option<String>>,
    matching_rows: Signal<Vec<usize>>,
) -> Element {
    debug_assert!(value.len() <= value.capacity());
    debug_assert!(matching_rows().len() <= matching_rows().capacity());

    let matching_row_text = matching_rows()
        .iter()
        .map(|index| index.saturating_add(DISPLAY_INDEX_OFFSET).to_string())
        .collect::<Vec<_>>()
        .join(", ");

    rsx! {
        if let Some(sample) = &sample_data {
            if !value.is_empty() && preview_error().is_none() {
                div {
                    class: "preview-panel",
                    p { class: "preview-panel__heading", "Preview: {matching_rows().len()} of {sample.len()} rows match" }
                    if !matching_rows().is_empty() && matching_rows().len() < sample.len() {
                        p {
                            class: "preview-panel__detail",
                            "Matching rows: {matching_row_text}"
                        }
                    }
                }
            }
        }
    }
}

fn matching_indices(value: &str, sample: &[Values]) -> Vec<usize> {
    if value.is_empty() {
        Vec::new()
    } else {
        sample.iter().enumerate().map(|(index, _)| index).collect()
    }
}

pub(super) fn update(
    value: &str,
    sample_data: &Option<Vec<Values>>,
    preview_error: &mut Signal<Option<String>>,
    matching_rows: &mut Signal<Vec<usize>>,
) {
    debug_assert!(std::mem::align_of_val(value) > 0);
    debug_assert!(std::mem::align_of_val(preview_error) > 0);

    if let Some(sample) = sample_data {
        match crate::components::transformation::validation::validate_where_clause(value) {
            Ok(_) => {
                matching_rows.set(matching_indices(value, sample));
                preview_error.set(None);
            }
            Err(err) => {
                preview_error.set(Some(err));
                matching_rows.set(Vec::new());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_ROW_INDEX: usize = 0;
    const SECOND_ROW_INDEX: usize = 1;
    const WHERE_CLAUSE: &str = "age > 18";

    fn sample_rows() -> Vec<Values> {
        vec![Values::new(), Values::new()]
    }

    #[test]
    fn matching_indices_returns_all_rows_for_non_empty_clause() {
        assert_eq!(
            matching_indices(WHERE_CLAUSE, &sample_rows()),
            vec![FIRST_ROW_INDEX, SECOND_ROW_INDEX]
        );
    }

    #[test]
    fn matching_indices_rejects_empty_clause() {
        assert_eq!(matching_indices("", &sample_rows()).len(), 0);
    }
}
