//! Main SQL query editor component.
//!
//! # FCIS: Imperative Shell
//!
//! Orchestrates signals, events, and sub-components. Delegates all
//! logic to `seaglass_viewmodel::display::sql_query_editor_logic`.

use dioxus::prelude::*;
use seaglass_viewmodel::display::sql_query_editor_logic::{
    generate_sql_completions, parse_additional_tables, validate_sql_query, SqlCompletion,
    SqlCompletionKind, SqlQueryValidation,
};

use super::templates::TemplatePanel;

/// Props for the SQL query editor.
#[derive(Props, Clone, PartialEq)]
pub struct SqlQueryEditorProps {
    /// Current SQL query text.
    pub value: String,
    /// Available columns from the input DataFrame.
    pub available_columns: Vec<String>,
    /// Callback when the query changes.
    pub on_change: EventHandler<String>,
    /// Table name for the input data (default: "input").
    #[props(default = "input".to_string())]
    pub table_name: String,
    /// JSON string of additional tables (from params).
    #[props(default = String::new())]
    pub additional_tables_json: String,
}

/// Setup: sync query text from external props changes
fn setup_query_sync(
    mut query_text: Signal<String>,
    mut cursor_pos: Signal<usize>,
    props_value: String,
) {
    use_effect(move || {
        let current = query_text();
        if *current != props_value {
            drop(current);
            query_text.set(props_value.clone());
            cursor_pos.set(props_value.len());
        }
    });
}

struct SqlCompletionSetupArgs {
    query_text: Signal<String>,
    cursor_pos: Signal<usize>,
    completions: Signal<Vec<SqlCompletion>>,
    selected: Signal<usize>,
    cols: Vec<String>,
    table: String,
    additional: Vec<String>,
}

struct SqlKeydownArgs<'a> {
    completions: &'a Signal<Vec<SqlCompletion>>,
    selected: &'a mut Signal<usize>,
    show: &'a mut Signal<bool>,
    query_text: &'a mut Signal<String>,
    cursor_pos: &'a mut Signal<usize>,
    on_change: EventHandler<String>,
}

fn completion_cursor_position(cursor_pos: Signal<usize>) -> Option<u64> {
    match u64::try_from(cursor_pos()) {
        Ok(cursor_pos) => Some(cursor_pos),
        Err(_) => {
            tracing::error!("SQL cursor position does not fit in u64");
            None
        }
    }
}

/// Setup: regenerate completions when query text changes
fn setup_completions(args: SqlCompletionSetupArgs) {
    let SqlCompletionSetupArgs {
        query_text,
        cursor_pos,
        mut completions,
        mut selected,
        cols,
        table,
        additional,
    } = args;

    use_effect(move || {
        debug_assert!(cols.len() <= cols.capacity());
        debug_assert!(additional.len() <= additional.capacity());
        let Some(cursor_pos) = completion_cursor_position(cursor_pos) else {
            completions.set(Vec::new());
            selected.set(0);
            return;
        };
        let new = generate_sql_completions(&query_text(), cursor_pos, &cols, &table, &additional);
        completions.set(new);
        selected.set(0);
    });
}

/// SQL query editor with autocomplete, validation, and templates.
#[component]
pub fn SqlQueryEditor(props: SqlQueryEditorProps) -> Element {
    let mut query_text = use_signal(|| props.value.clone());
    let mut show_templates = use_signal(|| false);
    let show_completions = use_signal(|| false);
    let completions = use_signal(Vec::<SqlCompletion>::new);
    let selected_completion = use_signal(|| 0_usize);
    let mut cursor_pos = use_signal(|| props.value.len());
    let additional_tables = parse_additional_tables(&props.additional_tables_json);

    setup_query_sync(query_text, cursor_pos, props.value.clone());
    let validation = validate_sql_query(&query_text());
    setup_completions(SqlCompletionSetupArgs {
        query_text,
        cursor_pos,
        completions,
        selected: selected_completion,
        cols: props.available_columns.clone(),
        table: props.table_name.clone(),
        additional: additional_tables.clone(),
    });

    let on_change = props.on_change;
    let cols_for_click = props.available_columns.clone();

    rsx! {
        div { class: "sql-query-editor", "data-testid": "sql-query-editor",
            SqlEditorHeader { validation: validation.clone(), show_templates }
            if show_templates() {
                TemplatePanel {
                    table_name: props.table_name.clone(), columns: props.available_columns.clone(),
                    additional_tables: additional_tables.clone(),
                    on_select: move |expanded: String| {
                        query_text.set(expanded.clone()); cursor_pos.set(expanded.len()); on_change.call(expanded);
                    },
                    on_close: move |_| show_templates.set(false),
                }
            }
            SqlTextareaArea {
                query_text, cursor_pos, completions, selected_completion,
                show_completions, on_change, table_name: props.table_name.clone(),
            }
            {render_validation_feedback(&validation)}
            if !cols_for_click.is_empty() {
                ColumnBadgeRow { columns: cols_for_click, query_text, cursor_pos, on_change }
            }
        }
    }
}

// =============================================================================
// Extracted sub-components
// =============================================================================

/// Textarea with autocomplete dropdown for SQL editing.
#[component]
fn SqlTextareaArea(
    mut query_text: Signal<String>,
    mut cursor_pos: Signal<usize>,
    completions: Signal<Vec<SqlCompletion>>,
    mut selected_completion: Signal<usize>,
    mut show_completions: Signal<bool>,
    on_change: EventHandler<String>,
    table_name: String,
) -> Element {
    rsx! {
        div {
            class: "sql-query-input-wrapper",
            textarea {
                class: "sql-query-textarea",
                value: "{query_text}",
                placeholder: "SELECT * FROM {table_name}",
                rows: "4",
                spellcheck: "false",
                oninput: move |evt: Event<FormData>| {
                    let new_value = evt.value();
                    cursor_pos.set(new_value.len());
                    query_text.set(new_value.clone());
                    on_change.call(new_value);
                    show_completions.set(true);
                },
                onkeydown: move |evt: KeyboardEvent| {
                    handle_keydown(
                        evt,
                        SqlKeydownArgs {
                            completions: &completions,
                            selected: &mut selected_completion,
                            show: &mut show_completions,
                            query_text: &mut query_text,
                            cursor_pos: &mut cursor_pos,
                            on_change,
                        },
                    );
                },
                onfocus: move |_| show_completions.set(true),
                onblur: move |_| {
                    spawn(async move {
                        crate::services::debounce_service::debounce_delay(
                            crate::services::debounce_service::delays::AUTOCOMPLETE_HIDE_DELAY,
                        ).await;
                        show_completions.set(false);
                    });
                },
            }

            if show_completions() && !completions().is_empty() {
                CompletionDropdown {
                    completions, selected_completion, query_text,
                    cursor_pos, show_completions, on_change,
                }
            }
        }
    }
}

/// Editor header with label, clause badges, and template toggle.
#[component]
fn SqlEditorHeader(validation: SqlQueryValidation, mut show_templates: Signal<bool>) -> Element {
    rsx! {
        div {
            class: "sql-query-header",
            span { class: "sql-query-label", "SQL Query" }
            {render_clause_badges(&validation)}
            button {
                class: if show_templates() { "sql-template-toggle active" } else { "sql-template-toggle" },
                onclick: move |_| show_templates.set(!show_templates()),
                "Templates"
            }
        }
    }
}

/// Autocomplete dropdown for SQL completions.
#[component]
fn CompletionDropdown(
    completions: Signal<Vec<SqlCompletion>>,
    mut selected_completion: Signal<usize>,
    mut query_text: Signal<String>,
    mut cursor_pos: Signal<usize>,
    mut show_completions: Signal<bool>,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "sql-completion-dropdown",
            for (idx, completion) in completions().iter().enumerate().take(10) {
                {
                    let text = completion.text.clone();
                    let is_selected = idx == selected_completion();
                    rsx! {
                        div {
                            key: "{completion.text}_{completion.kind:?}",
                            class: if is_selected { "sql-completion-item selected" } else { "sql-completion-item" },
                            onmousedown: move |_| {
                                apply_completion(&text, &mut query_text, &mut cursor_pos, on_change);
                                show_completions.set(false);
                            },
                            onmouseenter: move |_| selected_completion.set(idx),
                            span {
                                class: match completion.kind {
                                    SqlCompletionKind::Column => "sql-completion-icon kind-column",
                                    SqlCompletionKind::Table => "sql-completion-icon kind-table",
                                    SqlCompletionKind::Keyword => "sql-completion-icon kind-keyword",
                                    SqlCompletionKind::Function => "sql-completion-icon kind-function",
                                    SqlCompletionKind::Snippet => "sql-completion-icon kind-snippet",
                                },
                                "{completion_kind_icon(&completion.kind)}"
                            }
                            span { class: "sql-completion-text", "{completion.display}" }
                            span { class: "sql-completion-desc", "{completion.description}" }
                        }
                    }
                }
            }
        }
    }
}

/// Row of clickable column badges for inserting column names.
#[component]
fn ColumnBadgeRow(
    columns: Vec<String>,
    mut query_text: Signal<String>,
    mut cursor_pos: Signal<usize>,
    on_change: EventHandler<String>,
) -> Element {
    rsx! {
        div {
            class: "sql-column-ref",
            span { class: "sql-column-ref-label", "Columns:" }
            for col in &columns {
                {
                    let col_name = col.clone();
                    rsx! {
                        button {
                            key: "{col}",
                            class: "sql-column-badge",
                            onclick: move |_| {
                                insert_at_cursor(&col_name, &mut query_text, &mut cursor_pos, on_change);
                            },
                            "{col}"
                        }
                    }
                }
            }
        }
    }
}

// =============================================================================
// Rendering helpers
// =============================================================================

/// Render clause badges showing which SQL clauses are present.
fn render_clause_badges(validation: &SqlQueryValidation) -> Element {
    if validation.clauses_present.is_empty() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "sql-clause-badges",
            for clause in &validation.clauses_present {
                span {
                    key: "{clause.label()}",
                    class: "sql-clause-badge",
                    "{clause.label()}"
                }
            }
        }
    }
}

/// Render validation feedback (error or success indicator).
fn render_validation_feedback(validation: &SqlQueryValidation) -> Element {
    match &validation.error {
        Some(err) => rsx! {
            div {
                class: "sql-validation-error",
                span { class: "sql-validation-icon", "✗" }
                "{err}"
            }
        },
        None if validation.is_valid => rsx! {
            div {
                class: "sql-validation-ok",
                span { class: "sql-validation-icon", "✓" }
                "Valid SQL"
                if !validation.tables_referenced.is_empty() {
                    span { class: "sql-validation-detail",
                        " · tables: {validation.tables_referenced.join(\", \")}"
                    }
                }
                if !validation.select_columns.is_empty() && validation.select_columns.len() <= 5 {
                    span { class: "sql-validation-detail",
                        " · {validation.select_columns.len()} column(s)"
                    }
                }
            }
        },
        _ => rsx! {},
    }
}

fn completion_kind_icon(kind: &SqlCompletionKind) -> &'static str {
    match kind {
        SqlCompletionKind::Column => "◇",
        SqlCompletionKind::Table => "▦",
        SqlCompletionKind::Keyword => "▸",
        SqlCompletionKind::Function => "ƒ",
        SqlCompletionKind::Snippet => "#",
    }
}

// =============================================================================
// Event handlers
// =============================================================================

/// Handle keyboard events for completion navigation and acceptance.
fn handle_keydown(evt: KeyboardEvent, args: SqlKeydownArgs<'_>) {
    let SqlKeydownArgs {
        completions,
        selected,
        show,
        query_text,
        cursor_pos,
        on_change,
    } = args;

    debug_assert!(completions().len() <= completions().capacity());
    debug_assert!(query_text().len() <= query_text().capacity());

    if !show() || completions().is_empty() {
        return;
    }

    match evt.key() {
        Key::ArrowDown => {
            let visible_count = completions().len().min(10);
            if visible_count == 0 {
                return;
            }
            let next_index = {
                let divisor = visible_count;
                assert!(divisor != 0);
                selected().saturating_add(1) % divisor
            };
            selected.set(next_index);
            evt.prevent_default();
        }
        Key::ArrowUp => {
            let visible_count = completions().len().min(10);
            if visible_count == 0 {
                return;
            }
            selected.set(if selected() == 0 {
                visible_count.saturating_sub(1)
            } else {
                selected().saturating_sub(1)
            });
            evt.prevent_default();
        }
        Key::Tab => {
            if let Some(completion) = completions().get(selected()) {
                apply_completion(&completion.text, query_text, cursor_pos, on_change);
                show.set(false);
                evt.prevent_default();
            }
        }
        Key::Escape => {
            show.set(false);
        }
        _ => {}
    }
}

/// Apply a completion by replacing the partial token at cursor.
fn apply_completion(
    text: &str,
    query_text: &mut Signal<String>,
    cursor_pos: &mut Signal<usize>,
    on_change: EventHandler<String>,
) {
    let current = query_text();
    let pos = cursor_pos();

    // Find the start of the current partial token
    let up_to_cursor = &current[..pos.min(current.len())];
    let token_start = up_to_cursor
        .rfind(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')')
        .map(|p| p.saturating_add(1))
        .unwrap_or(0);

    let after_cursor = &current[pos.min(current.len())..];
    let new_value = format!("{}{}{}", &current[..token_start], text, after_cursor);
    let new_pos = token_start.saturating_add(text.len());

    query_text.set(new_value.clone());
    cursor_pos.set(new_pos);
    on_change.call(new_value);
}

/// Insert text at cursor position (for column badge clicks).
fn insert_at_cursor(
    text: &str,
    query_text: &mut Signal<String>,
    cursor_pos: &mut Signal<usize>,
    on_change: EventHandler<String>,
) {
    let current = query_text();
    let pos = cursor_pos().min(current.len());

    // Add a space before if needed
    let has_text_before_cursor = pos > 0;
    let has_trailing_space = current[..pos].ends_with(' ');
    let has_trailing_comma = current[..pos].ends_with(',');
    let needs_prefix = has_text_before_cursor && !has_trailing_space && !has_trailing_comma;
    let prefix = if needs_prefix { " " } else { "" };

    let before = &current[..pos];
    let after = &current[pos..];
    let new_value = format!("{before}{prefix}{text}{after}");
    let new_pos = before
        .len()
        .saturating_add(prefix.len())
        .saturating_add(text.len());

    query_text.set(new_value.clone());
    cursor_pos.set(new_pos);
    on_change.call(new_value);
}
