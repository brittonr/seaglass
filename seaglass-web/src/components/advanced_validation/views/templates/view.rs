use dioxus::prelude::*;
use seaglass_validation_viewmodel::validation_service_types::ValidationTemplate;

type Category = (
    &'static str,
    Vec<(&'static str, &'static str, &'static str)>,
);

/// Built-in template categories for validation rules.
fn builtin_template_categories() -> Vec<Category> {
    vec![
        (
            "Data Quality",
            vec![
                (
                    "completeness",
                    "Data Completeness Check",
                    "Ensure required fields are not null or empty",
                ),
                (
                    "uniqueness",
                    "Uniqueness Validation",
                    "Check for duplicate values in key columns",
                ),
                (
                    "range",
                    "Value Range Check",
                    "Validate numeric values fall within expected ranges",
                ),
            ],
        ),
        (
            "Format Validation",
            vec![
                (
                    "email",
                    "Email Format",
                    "Validate email addresses follow standard format",
                ),
                (
                    "phone",
                    "Phone Number Format",
                    "Check phone numbers match expected patterns",
                ),
                (
                    "date",
                    "Date Format",
                    "Ensure dates follow specified format",
                ),
            ],
        ),
        (
            "Business Rules",
            vec![
                (
                    "age",
                    "Age Validation",
                    "Check age is within valid range (0-150)",
                ),
                (
                    "currency",
                    "Currency Amount",
                    "Validate monetary values are positive and properly formatted",
                ),
                (
                    "percentage",
                    "Percentage Values",
                    "Ensure percentage values are between 0 and 100",
                ),
            ],
        ),
    ]
}

#[component]
pub fn ValidationTemplatesView(on_template_select: EventHandler<ValidationTemplate>) -> Element {
    let template_categories = builtin_template_categories();

    rsx! {
        div {
            class: "templates-view",
            "data-testid": "templates-view",

            div {
                class: "templates-header",
                h3 { "📋 Validation Templates" }
                p { "Choose from pre-built validation templates to quickly create common rules" }
            }

            for (category_name, templates) in template_categories {
                div {
                    key: "{category_name}",
                    class: "template-category",

                    h4 {
                        class: "template-category-header",
                        "{category_name}"
                    }

                    div {
                        class: "templates-grid",

                        for (template_id, template_name, template_desc) in templates {
                            div {
                                key: "{template_id}",
                                class: "card card-hover p-lg cursor-pointer",
                                onclick: move |_| {
                                    tracing::debug!("Selected template: {}", template_name);
                                },
                                onmouseenter: move |_| {},
                                onmouseleave: move |_| {},

                                h5 {
                                    class: "template-card__name",
                                    "{template_name}"
                                }
                                p {
                                    class: "template-card__description",
                                    "{template_desc}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    const CATEGORY_COUNT: usize = 3;

    #[test]
    fn builtin_template_categories_include_data_quality() {
        let categories = super::builtin_template_categories();

        assert_eq!(categories.len(), CATEGORY_COUNT);
        assert!(categories
            .iter()
            .any(|(name, _templates)| *name == "Data Quality"));
    }

    #[test]
    fn builtin_template_categories_reject_empty_template_groups() {
        let categories = super::builtin_template_categories();

        assert!(categories
            .iter()
            .all(|(_name, templates)| !templates.is_empty()),);
    }
}
