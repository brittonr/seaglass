use dioxus::prelude::*;

fn columns_text(available_columns: &[String]) -> String {
    available_columns.join(", ")
}

#[component]
pub fn CustomRuleForm(
    state: seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    available_columns: Vec<String>,
    on_state_change: EventHandler<
        seaglass_viewmodel::display::rule_builder_state::RuleBuilderState,
    >,
) -> Element {
    let current_state = state.clone();
    let expression_text = current_state.custom_expression_text.clone();
    let columns_list = columns_text(&available_columns);

    rsx! {
        div {
            class: "custom-rule-container",
            "data-testid": "custom-rule-form",

            h3 {
                class: "custom-rule-header",
                "🛠️ Custom Expression"
            }

            div {
                class: "form-field",
                label {
                    class: "form-label",
                    "Expression",
                    span { class: "required-marker", " *" }
                }
                textarea {
                    class: "form-textarea form-textarea-large",
                    value: expression_text,
                    placeholder: "Enter your custom validation expression...",
                    oninput: {
                        let current_state = current_state.clone();
                        move |event: Event<FormData>| {
                            let mut next_state = current_state.clone();
                            next_state.custom_expression_text = event.value();
                            on_state_change.call(next_state);
                        }
                    },
                }
            }

            div {
                class: "info-box",

                h4 { class: "info-box__heading", "ℹ️ Expression Syntax Guide" }

                div {
                    class: "info-box__content",

                    p {
                        strong { "Operators:" }
                        " AND, OR, NOT, =, !=, <, >, <=, >=, IN, MATCHES, IS NULL, IS NOT NULL"
                    }

                    p {
                        strong { "Functions:" }
                        " LENGTH(), UPPER(), LOWER(), TRIM(), ABS(), ROUND()"
                    }

                    p {
                        strong { "Available Columns:" }
                        span { class: "ml-sm", "{columns_list}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_text_joins_available_columns() {
        let columns = vec!["first".to_string(), "second".to_string()];

        assert_eq!(super::columns_text(&columns), "first, second");
    }

    #[test]
    fn columns_text_handles_empty_columns() {
        let columns = Vec::new();

        assert_eq!(super::columns_text(&columns), "");
    }
}
