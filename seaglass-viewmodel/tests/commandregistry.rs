#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const RECENT_CAP: u64 = 2;
const EXPECTED_GROUP_COUNT: usize = 2;
const EXPECTED_RECENT_COUNT: usize = 2;
const EXPECTED_SINGLE_MATCH_COUNT: usize = 1;
const HELP_CATEGORY_ORDER: u8 = 7;
const NAME_CONTAINS_SCORE: u8 = 1;
const QUERY_EMPTY: &str = "";
const QUERY_ADD: &str = "add";
const QUERY_CREATE: &str = "create";
const QUERY_VALIDATION: &str = "validation";
const QUERY_MISSING: &str = "not present";
const FLEXIBLE_SYSTEM_NAME: &str = "Flexible Tree-based Layout";
const LEGACY_SYSTEM_NAME: &str = "Legacy Fixed Zone Layout";
const FIRST_TIMESTAMP: &str = "2026-06-11T10:00:00Z";
const SECOND_TIMESTAMP: &str = "2026-06-11T10:05:00Z";
const THIRD_TIMESTAMP: &str = "2026-06-11T10:10:00Z";

fn command(
    id: &str,
    name: &str,
    description: &str,
    category: seaglass_viewmodel::command_registry::CommandCategory,
    keywords: &[&str],
) -> seaglass_viewmodel::command_registry::PaletteCommand {
    seaglass_viewmodel::command_registry::PaletteCommand {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        category,
        shortcut: None,
        keywords: keywords
            .iter()
            .map(|keyword| (*keyword).to_string())
            .collect(),
    }
}

fn history_entry(
    timestamp: &str,
    description: &str,
) -> seaglass_viewmodel::commands::history::CommandEntry {
    seaglass_viewmodel::commands::history::CommandEntry {
        timestamp: timestamp.parse().expect("fixed timestamp"),
        description: description.to_string(),
        action_type: seaglass_ui_model::history::HistoryActionType::TransformationModified,
        affected_node_id: None,
    }
}

#[test]
fn filters_commands_by_relevance_and_query_source() {
    let commands = vec![
        command(
            "add_node",
            "Add Node",
            "Create a node",
            seaglass_viewmodel::command_registry::CommandCategory::Node,
            &["insert"],
        ),
        command(
            "copy_cell",
            "Copy Cell",
            "Copy selected value",
            seaglass_viewmodel::command_registry::CommandCategory::Edit,
            &["clipboard"],
        ),
        command(
            "validate",
            "Run Checks",
            "Execute validations",
            seaglass_viewmodel::command_registry::CommandCategory::Validation,
            &["validation"],
        ),
    ];

    let empty = seaglass_viewmodel::command_registry::filter_commands(QUERY_EMPTY, &commands);
    let add_matches = seaglass_viewmodel::command_registry::filter_commands(QUERY_ADD, &commands);
    let create_matches =
        seaglass_viewmodel::command_registry::filter_commands(QUERY_CREATE, &commands);
    let validation_matches =
        seaglass_viewmodel::command_registry::filter_commands(QUERY_VALIDATION, &commands);
    let missing = seaglass_viewmodel::command_registry::filter_commands(QUERY_MISSING, &commands);

    assert_eq!(empty.len(), commands.len());
    assert_eq!(add_matches[0].id, "add_node");
    assert_eq!(create_matches[0].id, "add_node");
    assert_eq!(validation_matches[0].id, "validate");
    assert!(missing.is_empty());
}

#[test]
fn groups_and_sorts_commands_by_category_and_name() {
    let commands = vec![
        command(
            "redo",
            "Redo",
            "Redo work",
            seaglass_viewmodel::command_registry::CommandCategory::Edit,
            &[],
        ),
        command(
            "save",
            "Save",
            "Save work",
            seaglass_viewmodel::command_registry::CommandCategory::File,
            &[],
        ),
        command(
            "copy",
            "Copy",
            "Copy work",
            seaglass_viewmodel::command_registry::CommandCategory::Edit,
            &[],
        ),
    ];

    let borrowed_groups = seaglass_viewmodel::command_registry::group_by_category(&commands);
    let owned_groups =
        seaglass_viewmodel::command_registry::group_commands_by_category(commands.clone());

    assert_eq!(borrowed_groups.len(), EXPECTED_GROUP_COUNT);
    assert_eq!(
        borrowed_groups[&seaglass_viewmodel::command_registry::CommandCategory::Edit][0].name,
        "Copy"
    );
    assert_eq!(
        owned_groups[0].0,
        seaglass_viewmodel::command_registry::CommandCategory::File
    );
    assert_eq!(owned_groups[1].1[0].1.name, "Redo");
    assert_eq!(
        seaglass_viewmodel::command_registry::category_sort_order(
            &seaglass_viewmodel::command_registry::CommandCategory::Help,
        ),
        HELP_CATEGORY_ORDER
    );
}

#[test]
fn resolves_palette_actions_and_default_commands() {
    let defaults = seaglass_viewmodel::command_registry::default_commands();
    let flexible =
        seaglass_viewmodel::command_registry::resolve_palette_command("show_layout_info", true);
    let legacy =
        seaglass_viewmodel::command_registry::resolve_palette_command("show_layout_info", false);

    assert!(defaults.iter().any(|command| command.id == "new_pipeline"));
    assert!(defaults
        .iter()
        .any(|command| command.id == "customize_layout"));
    assert_eq!(
        seaglass_viewmodel::command_registry::resolve_palette_command("add_filter", true),
        seaglass_viewmodel::command_registry::PaletteAction::AddTransformation {
            type_name: "Filter".to_string(),
        }
    );
    assert_eq!(
        seaglass_viewmodel::command_registry::resolve_palette_command("unknown", true),
        seaglass_viewmodel::command_registry::PaletteAction::Unknown("unknown".to_string())
    );
    assert!(matches!(
        flexible,
        seaglass_viewmodel::command_registry::PaletteAction::ShowLayoutInfo { system_name, .. }
            if system_name == FLEXIBLE_SYSTEM_NAME
    ));
    assert!(matches!(
        legacy,
        seaglass_viewmodel::command_registry::PaletteAction::ShowLayoutInfo { system_name, .. }
            if system_name == LEGACY_SYSTEM_NAME
    ));
}

#[test]
fn filters_owned_commands_and_maps_timeline_to_recent_palette_entries() {
    let commands = vec![
        command(
            "toggle_theme",
            "Toggle Theme",
            "Switch visual mode",
            seaglass_viewmodel::command_registry::CommandCategory::View,
            &["dark"],
        ),
        command(
            "add_validation",
            "Add Validation",
            "Create rule",
            seaglass_viewmodel::command_registry::CommandCategory::Validation,
            &["quality"],
        ),
    ];
    let timeline = vec![
        history_entry(FIRST_TIMESTAMP, "First"),
        history_entry(SECOND_TIMESTAMP, "Second"),
        history_entry(THIRD_TIMESTAMP, "Third"),
    ];

    let filtered =
        seaglass_viewmodel::command_registry::filter_and_sort_commands(commands, QUERY_VALIDATION);
    let recent =
        seaglass_viewmodel::command_registry::timeline_to_palette_commands(&timeline, RECENT_CAP);

    assert_eq!(filtered.len(), EXPECTED_SINGLE_MATCH_COUNT);
    assert_eq!(filtered[0].id, "add_validation");
    assert!(seaglass_viewmodel::command_registry::command_matches_query(
        &filtered[0],
        QUERY_VALIDATION,
    ));
    assert_eq!(
        seaglass_viewmodel::command_registry::command_relevance_score(
            &filtered[0],
            QUERY_VALIDATION,
        ),
        NAME_CONTAINS_SCORE
    );
    assert_eq!(recent.len(), EXPECTED_RECENT_COUNT);
    assert_eq!(recent[0].id, "recent_0");
    assert_eq!(recent[0].name, "Third");
    assert_eq!(recent[1].name, "Second");
}
