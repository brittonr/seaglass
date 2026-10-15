//! Framework-agnostic command palette types and filtering.
//!
//! Functional core: defines command metadata and search/filtering
//! logic for the command palette UI. No rendering — just data.

use crate::numeric_casts::{bounded_u64_to_usize, usize_to_u64};
use std::collections::HashMap;

/// A command entry in the palette.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteCommand {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: CommandCategory,
    pub shortcut: Option<String>,
    pub keywords: Vec<String>,
}

/// Categories for organizing palette commands.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CommandCategory {
    File,
    Edit,
    View,
    Node,
    Transformation,
    Validation,
    Navigation,
    Help,
}

impl CommandCategory {
    /// Human-readable label for the category.
    pub fn as_str(&self) -> &'static str {
        match self {
            CommandCategory::File => "File",
            CommandCategory::Edit => "Edit",
            CommandCategory::View => "View",
            CommandCategory::Node => "Node",
            CommandCategory::Transformation => "Transformation",
            CommandCategory::Validation => "Validation",
            CommandCategory::Navigation => "Navigation",
            CommandCategory::Help => "Help",
        }
    }
}

fn command_match_score(cmd: &PaletteCommand, query_lower: &str) -> Option<usize> {
    debug_assert_eq!(query_lower, query_lower.to_lowercase());
    debug_assert!(!cmd.name.is_empty() || !cmd.description.is_empty());

    let name_lower = cmd.name.to_lowercase();
    if name_lower.starts_with(query_lower) {
        return Some(0);
    }
    if name_lower.contains(query_lower) {
        return Some(1);
    }
    if cmd
        .keywords
        .iter()
        .any(|keyword| keyword.to_lowercase().contains(query_lower))
    {
        return Some(2);
    }

    cmd.description
        .to_lowercase()
        .contains(query_lower)
        .then_some(3)
}

/// Filter commands by a search query string.
///
/// Matches against name, description, and keywords (case-insensitive).
/// Returns references to matching commands in relevance order.
pub fn filter_commands<'a>(query: &str, commands: &'a [PaletteCommand]) -> Vec<&'a PaletteCommand> {
    debug_assert!(query.len() <= 100, "Query length should be reasonable");
    debug_assert!(
        !commands.is_empty() || query.is_empty(),
        "Empty commands should only occur with empty query"
    );

    if query.is_empty() {
        return commands.iter().collect();
    }

    let query_lower = query.to_lowercase();
    let mut matches: Vec<(usize, &PaletteCommand)> = commands
        .iter()
        .filter_map(|cmd| command_match_score(cmd, &query_lower).map(|score| (score, cmd)))
        .collect();

    matches.sort_by_key(|(score, _)| *score);
    matches.into_iter().map(|(_, cmd)| cmd).collect()
}

/// Group commands by category.
pub fn group_by_category(
    commands: &[PaletteCommand],
) -> HashMap<&CommandCategory, Vec<&PaletteCommand>> {
    debug_assert!(
        !commands.is_empty(),
        "Commands collection should not be empty"
    );
    debug_assert!(
        commands.iter().all(|cmd| !cmd.id.is_empty()),
        "All commands must have non-empty IDs"
    );

    let mut groups: HashMap<&CommandCategory, Vec<&PaletteCommand>> = HashMap::new();
    for cmd in commands {
        groups.entry(&cmd.category).or_default().push(cmd);
    }
    // Sort each group by name
    for group in groups.values_mut() {
        group.sort_by(|a, b| a.name.cmp(&b.name));
    }
    groups
}

/// The resolved action from a palette command ID.
/// Pure enum: no side effects, no Dioxus types.
#[derive(Debug, Clone, PartialEq)]
pub enum PaletteAction {
    // Edit
    Undo,
    Redo,
    CopyCell,

    // View
    ToggleTheme,
    ToggleSidebar,
    SearchTable,
    ShowLayoutInfo {
        system_name: String,
        info_text: String,
    },
    CustomizeLayout {
        flexible_enabled: bool,
    },

    // File
    NewPipeline,
    OpenFile,
    SavePipeline,

    // Node
    AddNode,
    DeleteSelectedNode,
    DuplicateSelectedNode,

    // Transformation
    AddTransformation {
        type_name: String,
    },

    // Validation
    AddValidation,
    RunValidations,

    // Navigation
    GoToNode,

    // Help
    ShowShortcuts,

    // Fallback for truly unknown command IDs
    Unknown(String),
}

const PALETTE_DISABLED_NO_UNDO: &str = "Nothing to undo yet.";
const PALETTE_DISABLED_NO_REDO: &str = "Nothing to redo yet.";
const PALETTE_DISABLED_COPY_CELL: &str =
    "Copy Cell requires focus on a data-table cell; use Ctrl+C in the data table.";
const PALETTE_DISABLED_TOGGLE_SIDEBAR: &str =
    "Sidebar toggling is not wired to a visible palette route yet; use the View menu or Ctrl+B.";
const PALETTE_DISABLED_SEARCH_TABLE: &str = "Table search is not wired to a visible palette route yet; focus the data table and use Ctrl+F.";
const PALETTE_DISABLED_LAYOUT_INFO: &str = "Layout information is not wired to a visible palette dialog yet; use layout customization when available.";
const PALETTE_DISABLED_FLEXIBLE_LAYOUT: &str =
    "Layout customization requires the flexible layout system to be enabled.";
const PALETTE_DISABLED_LAYOUT_PANEL: &str =
    "Layout customization is unavailable until the layout panel is initialized.";
const PALETTE_DISABLED_SELECT_NODE: &str = "Select a node before using this command.";
const PALETTE_DISABLED_ADD_VALIDATION: &str =
    "Validation rule creation is available from the Validation panel in this dogfood build.";
const PALETTE_DISABLED_RUN_VALIDATIONS: &str =
    "Running validations from the palette is deferred; use the Validation panel or run controls.";
const PALETTE_DISABLED_GO_TO_NODE: &str =
    "Node navigation search is deferred; select a node from the canvas or node list.";
const PALETTE_DISABLED_SHOW_SHORTCUTS: &str =
    "Keyboard shortcut help is not wired to a visible palette dialog yet.";
const PALETTE_DISABLED_RECENT_REPLAY: &str =
    "Recent command replay is not supported from the palette yet.";
const PALETTE_DISABLED_UNKNOWN_COMMAND: &str = "Unknown command.";

/// Shell-provided facts used to decide whether a command is selectable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteCommandContext {
    pub can_undo: bool,
    pub can_redo: bool,
    pub has_selected_node: bool,
    pub flexible_layout_enabled: bool,
    pub layout_customization_available: bool,
}

/// Whether a palette command can be selected, or why it is visibly disabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCommandAvailability {
    Enabled,
    Disabled { reason: &'static str },
}

impl PaletteCommandAvailability {
    pub const fn is_enabled(&self) -> bool {
        match self {
            Self::Enabled => true,
            Self::Disabled { .. } => false,
        }
    }

    pub const fn disabled_reason(&self) -> Option<&'static str> {
        match self {
            Self::Enabled => None,
            Self::Disabled { reason } => Some(reason),
        }
    }
}

fn disabled_palette_command(reason: &'static str) -> PaletteCommandAvailability {
    debug_assert!(!reason.is_empty());
    PaletteCommandAvailability::Disabled { reason }
}

fn selection_scoped_availability(context: PaletteCommandContext) -> PaletteCommandAvailability {
    if context.has_selected_node {
        return PaletteCommandAvailability::Enabled;
    }
    disabled_palette_command(PALETTE_DISABLED_SELECT_NODE)
}

fn layout_customization_availability(context: PaletteCommandContext) -> PaletteCommandAvailability {
    if !context.flexible_layout_enabled {
        return disabled_palette_command(PALETTE_DISABLED_FLEXIBLE_LAYOUT);
    }
    if !context.layout_customization_available {
        return disabled_palette_command(PALETTE_DISABLED_LAYOUT_PANEL);
    }
    PaletteCommandAvailability::Enabled
}

/// Resolve whether a command should be selectable or visibly disabled.
///
/// Pure function: no I/O, no Dioxus state, no browser access.
pub fn palette_command_availability(
    command_id: &str,
    context: PaletteCommandContext,
) -> PaletteCommandAvailability {
    match command_id {
        "new_pipeline" | "open_file" | "save_pipeline" | "toggle_theme" | "add_node" => {
            PaletteCommandAvailability::Enabled
        }
        "undo" if context.can_undo => PaletteCommandAvailability::Enabled,
        "undo" => disabled_palette_command(PALETTE_DISABLED_NO_UNDO),
        "redo" if context.can_redo => PaletteCommandAvailability::Enabled,
        "redo" => disabled_palette_command(PALETTE_DISABLED_NO_REDO),
        "delete_node" | "duplicate_node" | "add_filter" | "add_sort" | "add_aggregate" => {
            selection_scoped_availability(context)
        }
        "customize_layout" => layout_customization_availability(context),
        "copy_cell" => disabled_palette_command(PALETTE_DISABLED_COPY_CELL),
        "toggle_sidebar" => disabled_palette_command(PALETTE_DISABLED_TOGGLE_SIDEBAR),
        "search_table" => disabled_palette_command(PALETTE_DISABLED_SEARCH_TABLE),
        "show_layout_info" => disabled_palette_command(PALETTE_DISABLED_LAYOUT_INFO),
        "add_validation" => disabled_palette_command(PALETTE_DISABLED_ADD_VALIDATION),
        "run_validations" => disabled_palette_command(PALETTE_DISABLED_RUN_VALIDATIONS),
        "go_to_node" => disabled_palette_command(PALETTE_DISABLED_GO_TO_NODE),
        "show_shortcuts" => disabled_palette_command(PALETTE_DISABLED_SHOW_SHORTCUTS),
        recent if recent.starts_with("recent_") => {
            disabled_palette_command(PALETTE_DISABLED_RECENT_REPLAY)
        }
        _ => disabled_palette_command(PALETTE_DISABLED_UNKNOWN_COMMAND),
    }
}

/// Resolve a command ID into an action.
/// Pure function: no I/O, no state mutation, no DOM access.
pub fn resolve_palette_command(command_id: &str, flexible_layout_enabled: bool) -> PaletteAction {
    match command_id {
        // Edit
        "undo" => PaletteAction::Undo,
        "redo" => PaletteAction::Redo,
        "copy_cell" => PaletteAction::CopyCell,

        // View
        "toggle_theme" => PaletteAction::ToggleTheme,
        "toggle_sidebar" => PaletteAction::ToggleSidebar,
        "search_table" => PaletteAction::SearchTable,
        "show_layout_info" => {
            let system_name = if flexible_layout_enabled {
                "Flexible Tree-based Layout"
            } else {
                "Legacy Fixed Zone Layout"
            };
            let info_text = format!(
                "Current Layout System: {system_name}\n\n\
                The flexible layout system provides:\n\
                \u{2022} Customizable zone arrangements\n\
                \u{2022} Undo/redo support for layout changes\n\
                \u{2022} Save/load custom layouts\n\
                \u{2022} Dynamic zone splitting and merging\n\n\
                To enable: Set SEAGLASS_USE_FLEXIBLE_LAYOUT=true and restart"
            );
            PaletteAction::ShowLayoutInfo {
                system_name: system_name.to_string(),
                info_text,
            }
        }
        "customize_layout" => PaletteAction::CustomizeLayout {
            flexible_enabled: flexible_layout_enabled,
        },

        // File
        "new_pipeline" => PaletteAction::NewPipeline,
        "open_file" => PaletteAction::OpenFile,
        "save_pipeline" => PaletteAction::SavePipeline,

        // Node
        "add_node" => PaletteAction::AddNode,
        "delete_node" => PaletteAction::DeleteSelectedNode,
        "duplicate_node" => PaletteAction::DuplicateSelectedNode,

        // Transformation
        "add_filter" => PaletteAction::AddTransformation {
            type_name: "Filter".to_string(),
        },
        "add_sort" => PaletteAction::AddTransformation {
            type_name: "Sort".to_string(),
        },
        "add_aggregate" => PaletteAction::AddTransformation {
            type_name: "Aggregate".to_string(),
        },

        // Validation
        "add_validation" => PaletteAction::AddValidation,
        "run_validations" => PaletteAction::RunValidations,

        // Navigation
        "go_to_node" => PaletteAction::GoToNode,

        // Help
        "show_shortcuts" => PaletteAction::ShowShortcuts,

        other => PaletteAction::Unknown(other.to_string()),
    }
}

/// Filter and sort commands by query relevance.
/// Pure function: no I/O, no side effects.
pub fn filter_and_sort_commands(commands: Vec<PaletteCommand>, query: &str) -> Vec<PaletteCommand> {
    let query_lower = query.to_lowercase();

    let mut results: Vec<_> = commands
        .into_iter()
        .filter(|cmd| command_matches_query(cmd, &query_lower))
        .collect();

    // Sort by relevance (name matches first, then description, then keywords)
    results.sort_by_key(|cmd| command_relevance_score(cmd, &query_lower));

    results
}

/// Check if a command matches the search query.
/// Pure function: no I/O, no side effects.
pub fn command_matches_query(cmd: &PaletteCommand, query: &str) -> bool {
    cmd.name.to_lowercase().contains(query)
        || cmd.description.to_lowercase().contains(query)
        || cmd
            .keywords
            .iter()
            .any(|k| k.to_lowercase().contains(query))
        || cmd.category.as_str().to_lowercase().contains(query)
}

/// Calculate relevance score for sorting (lower is better).
/// Pure function: no I/O, no side effects.
pub fn command_relevance_score(cmd: &PaletteCommand, query: &str) -> u8 {
    if cmd.name.to_lowercase().starts_with(query) {
        0
    } else if cmd.name.to_lowercase().contains(query) {
        1
    } else if cmd.description.to_lowercase().contains(query) {
        2
    } else {
        3
    }
}

/// Group commands by category and sort categories by display order.
/// Pure function: no I/O, no side effects.
pub fn group_commands_by_category(
    commands: Vec<PaletteCommand>,
) -> Vec<(CommandCategory, Vec<(u64, PaletteCommand)>)> {
    let mut by_category: HashMap<CommandCategory, Vec<(u64, PaletteCommand)>> = HashMap::new();

    for (command_index, cmd) in commands.into_iter().enumerate() {
        by_category
            .entry(cmd.category.clone())
            .or_default()
            .push((usize_to_u64(command_index, "command index"), cmd));
    }

    let mut categories: Vec<_> = by_category.into_iter().collect();
    categories.sort_by_key(|(cat, _)| category_sort_order(cat));
    categories
}

/// Get the sort order for a command category.
/// Pure function: no I/O, no side effects.
pub fn category_sort_order(cat: &CommandCategory) -> u8 {
    match cat {
        CommandCategory::File => 0,
        CommandCategory::Edit => 1,
        CommandCategory::View => 2,
        CommandCategory::Node => 3,
        CommandCategory::Transformation => 4,
        CommandCategory::Validation => 5,
        CommandCategory::Navigation => 6,
        CommandCategory::Help => 7,
    }
}

/// Returns file-related commands for the command palette.
fn default_commands_file() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "new_pipeline".to_string(),
            name: "New Pipeline".to_string(),
            description: "Create a new data pipeline".to_string(),
            category: CommandCategory::File,
            shortcut: Some("Ctrl+N".to_string()),
            keywords: vec![
                "create".to_string(),
                "fresh".to_string(),
                "start".to_string(),
            ],
        },
        PaletteCommand {
            id: "open_file".to_string(),
            name: "Open File".to_string(),
            description: "Open a CSV, JSON, or Parquet file".to_string(),
            category: CommandCategory::File,
            shortcut: Some("Ctrl+O".to_string()),
            keywords: vec![
                "load".to_string(),
                "import".to_string(),
                "csv".to_string(),
                "json".to_string(),
            ],
        },
        PaletteCommand {
            id: "save_pipeline".to_string(),
            name: "Save Pipeline".to_string(),
            description: "Save the current pipeline configuration".to_string(),
            category: CommandCategory::File,
            shortcut: Some("Ctrl+S".to_string()),
            keywords: vec!["export".to_string(), "toml".to_string()],
        },
    ]
}

/// Returns edit-related commands for the command palette.
fn default_commands_edit() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "undo".to_string(),
            name: "Undo".to_string(),
            description: "Undo the last action".to_string(),
            category: CommandCategory::Edit,
            shortcut: Some("Ctrl+Z".to_string()),
            keywords: vec!["revert".to_string(), "back".to_string()],
        },
        PaletteCommand {
            id: "redo".to_string(),
            name: "Redo".to_string(),
            description: "Redo the last undone action".to_string(),
            category: CommandCategory::Edit,
            shortcut: Some("Ctrl+Shift+Z".to_string()),
            keywords: vec!["forward".to_string(), "repeat".to_string()],
        },
        PaletteCommand {
            id: "copy_cell".to_string(),
            name: "Copy Cell".to_string(),
            description: "Copy the selected cell value".to_string(),
            category: CommandCategory::Edit,
            shortcut: Some("Ctrl+C".to_string()),
            keywords: vec!["clipboard".to_string()],
        },
    ]
}

/// Returns view-related commands for the command palette.
fn default_commands_view() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "toggle_theme".to_string(),
            name: "Toggle Theme".to_string(),
            description: "Switch between light and dark theme".to_string(),
            category: CommandCategory::View,
            shortcut: Some("Ctrl+Shift+D".to_string()),
            keywords: vec!["dark".to_string(), "light".to_string(), "mode".to_string()],
        },
        PaletteCommand {
            id: "toggle_sidebar".to_string(),
            name: "Toggle Sidebar".to_string(),
            description: "Show or hide the transformation sidebar".to_string(),
            category: CommandCategory::View,
            shortcut: Some("Ctrl+B".to_string()),
            keywords: vec!["panel".to_string(), "hide".to_string(), "show".to_string()],
        },
        PaletteCommand {
            id: "search_table".to_string(),
            name: "Search in Table".to_string(),
            description: "Search for text in the data table".to_string(),
            category: CommandCategory::View,
            shortcut: Some("Ctrl+F".to_string()),
            keywords: vec![
                "find".to_string(),
                "filter".to_string(),
                "lookup".to_string(),
            ],
        },
    ]
}

/// Returns the default set of commands available in the command palette.
/// Pure function: no I/O, no side effects.
pub fn default_commands() -> Vec<PaletteCommand> {
    debug_assert!(true, "Function should always execute successfully");
    debug_assert!(
        std::mem::size_of::<PaletteCommand>() > 0,
        "PaletteCommand must be a valid type"
    );

    let mut commands = Vec::with_capacity(64);
    commands.extend(default_commands_file());
    commands.extend(default_commands_edit());
    commands.extend(default_commands_view());

    commands.extend(default_commands_node());
    // commands.extend(default_commands_transformation());
    // commands.extend(default_commands_validation());
    // commands.extend(default_commands_navigation());
    // commands.extend(default_commands_help());

    commands
}

fn default_node_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "add_node".to_string(),
            name: "Add Node".to_string(),
            description: "Add a new transformation node".to_string(),
            category: CommandCategory::Node,
            shortcut: Some("Ctrl+Shift+N".to_string()),
            keywords: vec!["create".to_string(), "new".to_string()],
        },
        PaletteCommand {
            id: "delete_node".to_string(),
            name: "Delete Selected Node".to_string(),
            description: "Delete the currently selected node".to_string(),
            category: CommandCategory::Node,
            shortcut: Some("Delete".to_string()),
            keywords: vec!["remove".to_string(), "trash".to_string()],
        },
        PaletteCommand {
            id: "duplicate_node".to_string(),
            name: "Duplicate Node".to_string(),
            description: "Create a copy of the selected node".to_string(),
            category: CommandCategory::Node,
            shortcut: Some("Ctrl+D".to_string()),
            keywords: vec!["copy".to_string(), "clone".to_string()],
        },
    ]
}

fn default_transformation_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "add_filter".to_string(),
            name: "Add Filter Transformation".to_string(),
            description: "Filter rows based on conditions".to_string(),
            category: CommandCategory::Transformation,
            shortcut: None,
            keywords: vec![
                "where".to_string(),
                "condition".to_string(),
                "select".to_string(),
            ],
        },
        PaletteCommand {
            id: "add_sort".to_string(),
            name: "Add Sort Transformation".to_string(),
            description: "Sort data by one or more columns".to_string(),
            category: CommandCategory::Transformation,
            shortcut: None,
            keywords: vec!["order".to_string(), "arrange".to_string()],
        },
        PaletteCommand {
            id: "add_aggregate".to_string(),
            name: "Add Aggregation".to_string(),
            description: "Group and aggregate data".to_string(),
            category: CommandCategory::Transformation,
            shortcut: None,
            keywords: vec![
                "group".to_string(),
                "sum".to_string(),
                "count".to_string(),
                "average".to_string(),
            ],
        },
    ]
}

fn default_validation_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "add_validation".to_string(),
            name: "Add Validation Rule".to_string(),
            description: "Add a new data validation rule".to_string(),
            category: CommandCategory::Validation,
            shortcut: None,
            keywords: vec![
                "check".to_string(),
                "verify".to_string(),
                "rule".to_string(),
            ],
        },
        PaletteCommand {
            id: "run_validations".to_string(),
            name: "Run All Validations".to_string(),
            description: "Execute all validation rules on current data".to_string(),
            category: CommandCategory::Validation,
            shortcut: Some("Ctrl+Shift+V".to_string()),
            keywords: vec![
                "execute".to_string(),
                "test".to_string(),
                "check".to_string(),
            ],
        },
    ]
}

fn default_navigation_commands() -> Vec<PaletteCommand> {
    vec![PaletteCommand {
        id: "go_to_node".to_string(),
        name: "Go to Node".to_string(),
        description: "Jump to a specific node".to_string(),
        category: CommandCategory::Navigation,
        shortcut: Some("Ctrl+G".to_string()),
        keywords: vec!["jump".to_string(), "navigate".to_string()],
    }]
}

fn default_help_commands() -> Vec<PaletteCommand> {
    vec![PaletteCommand {
        id: "show_shortcuts".to_string(),
        name: "Show Keyboard Shortcuts".to_string(),
        description: "Display all keyboard shortcuts".to_string(),
        category: CommandCategory::Help,
        shortcut: Some("?".to_string()),
        keywords: vec![
            "keys".to_string(),
            "hotkeys".to_string(),
            "bindings".to_string(),
        ],
    }]
}

fn default_layout_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            id: "show_layout_info".to_string(),
            name: "Show Layout System Info".to_string(),
            description: "Display information about the current layout system".to_string(),
            category: CommandCategory::View,
            shortcut: None,
            keywords: vec![
                "layout".to_string(),
                "flexible".to_string(),
                "docking".to_string(),
                "zones".to_string(),
            ],
        },
        PaletteCommand {
            id: "customize_layout".to_string(),
            name: "Customize Layout".to_string(),
            description: "Open the layout customization panel".to_string(),
            category: CommandCategory::View,
            shortcut: Some("Ctrl+Shift+L".to_string()),
            keywords: vec![
                "layout".to_string(),
                "customize".to_string(),
                "arrange".to_string(),
                "zones".to_string(),
                "panels".to_string(),
            ],
        },
    ]
}

/// Returns node-related commands for the command palette.
fn default_commands_node() -> Vec<PaletteCommand> {
    let mut commands = Vec::with_capacity(10);
    commands.extend(default_node_commands());
    commands.extend(default_transformation_commands());
    commands.extend(default_validation_commands());
    commands.extend(default_navigation_commands());
    commands.extend(default_help_commands());
    commands.extend(default_layout_commands());
    commands
}

/// Convert command history timeline entries into palette commands for display.
/// Pure function: no I/O, no framework types.
pub fn timeline_to_palette_commands(
    timeline: &[crate::commands::history::CommandEntry],
    cap: u64,
) -> Vec<PaletteCommand> {
    let n = bounded_u64_to_usize(cap, timeline.len());
    debug_assert!(n <= timeline.len());
    debug_assert_eq!(timeline.iter().rev().take(n).count(), n);

    timeline
        .iter()
        .rev()
        .take(n)
        .enumerate()
        .map(|(command_index, entry)| PaletteCommand {
            id: format!(
                "recent_{}",
                usize_to_u64(command_index, "recent command index")
            ),
            name: entry.description.clone(),
            description: format!("Recently used: {}", entry.timestamp.format("%H:%M:%S")),
            category: CommandCategory::Edit,
            shortcut: None,
            keywords: vec![],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENABLED_CONTEXT: PaletteCommandContext = PaletteCommandContext {
        can_undo: true,
        can_redo: true,
        has_selected_node: true,
        flexible_layout_enabled: true,
        layout_customization_available: true,
    };
    const EMPTY_CONTEXT: PaletteCommandContext = PaletteCommandContext {
        can_undo: false,
        can_redo: false,
        has_selected_node: false,
        flexible_layout_enabled: false,
        layout_customization_available: false,
    };

    fn reason_for(command_id: &str, context: PaletteCommandContext) -> Option<&'static str> {
        palette_command_availability(command_id, context).disabled_reason()
    }

    #[test]
    fn availability_enables_visible_commands_when_required_facts_exist() {
        assert!(palette_command_availability("add_node", EMPTY_CONTEXT).is_enabled());
        assert!(palette_command_availability("add_filter", ENABLED_CONTEXT).is_enabled());
        assert!(palette_command_availability("customize_layout", ENABLED_CONTEXT).is_enabled());
    }

    #[test]
    fn availability_disables_console_only_commands_with_visible_reasons() {
        assert_eq!(
            reason_for("search_table", ENABLED_CONTEXT),
            Some(PALETTE_DISABLED_SEARCH_TABLE),
        );
        assert_eq!(
            reason_for("show_shortcuts", ENABLED_CONTEXT),
            Some(PALETTE_DISABLED_SHOW_SHORTCUTS),
        );
    }

    #[test]
    fn availability_disables_selection_scoped_commands_without_selection() {
        assert_eq!(
            reason_for("duplicate_node", EMPTY_CONTEXT),
            Some(PALETTE_DISABLED_SELECT_NODE),
        );
        assert_eq!(
            reason_for("add_aggregate", EMPTY_CONTEXT),
            Some(PALETTE_DISABLED_SELECT_NODE),
        );
    }

    #[test]
    fn availability_disables_layout_customization_without_shell_prerequisites() {
        let flexible_without_panel = PaletteCommandContext {
            flexible_layout_enabled: true,
            ..EMPTY_CONTEXT
        };

        assert_eq!(
            reason_for("customize_layout", EMPTY_CONTEXT),
            Some(PALETTE_DISABLED_FLEXIBLE_LAYOUT),
        );
        assert_eq!(
            reason_for("customize_layout", flexible_without_panel),
            Some(PALETTE_DISABLED_LAYOUT_PANEL),
        );
    }

    #[test]
    fn availability_classifies_every_default_command_without_unknown_fallback() {
        for command in default_commands() {
            let availability = palette_command_availability(&command.id, ENABLED_CONTEXT);
            assert_ne!(
                availability.disabled_reason(),
                Some(PALETTE_DISABLED_UNKNOWN_COMMAND),
                "default command {} should have an explicit classification",
                command.id,
            );
        }
    }

    #[test]
    fn availability_disables_recent_replay_without_unknown_fallback() {
        assert_eq!(
            reason_for("recent_0", ENABLED_CONTEXT),
            Some(PALETTE_DISABLED_RECENT_REPLAY),
        );
    }
}
