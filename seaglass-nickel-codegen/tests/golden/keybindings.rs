//! @generated from configs/keybindings.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

// Table navigation bindings
pub const TABLE_MOVE_UP: &[&str] = &["ArrowUp"];
pub const TABLE_MOVE_DOWN: &[&str] = &["ArrowDown"];
pub const TABLE_MOVE_LEFT: &[&str] = &["ArrowLeft"];
pub const TABLE_MOVE_RIGHT: &[&str] = &["ArrowRight"];
pub const TABLE_MOVE_TO_START: &[&str] = &["Home"];
pub const TABLE_MOVE_TO_END: &[&str] = &["End"];
pub const TABLE_PAGE_UP: &[&str] = &["PageUp"];
pub const TABLE_PAGE_DOWN: &[&str] = &["PageDown"];
pub const TABLE_SELECT_CELL: &[&str] = &["Enter", "Space"];
pub const TABLE_SELECT_COLUMN: &[&str] = &["Shift+Space"];
pub const TABLE_SELECT_ROW: &[&str] = &["Ctrl+Shift+Space"];
pub const TABLE_ESCAPE_SELECTION: &[&str] = &["Ctrl+Escape"];
pub const TABLE_SELECT_ALL: &[&str] = &["Ctrl+a"];
pub const TABLE_ADD_TO_SELECTION: &[&str] = &["Ctrl+Enter"];
pub const TABLE_RANGE_SELECTION: &[&str] = &["Shift+Enter"];
pub const TABLE_ENTER_VISUAL_MODE: &[&str] = &["v"];
pub const TABLE_EXIT_VISUAL_MODE: &[&str] = &["Escape"];
pub const TABLE_SELECT_LINE: &[&str] = &["x"];
pub const TABLE_EXTEND_LINE_BELOW: &[&str] = &["X"];
pub const TABLE_SELECT_COLUMN_HELIX: &[&str] = &["Alt+x"];
pub const TABLE_SELECT_WORD: &[&str] = &["w"];
pub const TABLE_EXTEND_WORD: &[&str] = &["W"];
pub const TABLE_GOTO_LINE_START: &[&str] = &["0"];
pub const TABLE_GOTO_LINE_END: &[&str] = &["$"];

// Header navigation bindings
pub const HEADER_MOVE_LEFT: &[&str] = &["ArrowLeft"];
pub const HEADER_MOVE_RIGHT: &[&str] = &["ArrowRight"];
pub const HEADER_TOGGLE_SORT: &[&str] = &["Space"];
pub const HEADER_SHOW_TYPE_MENU: &[&str] = &["t", "T"];
pub const HEADER_SELECT_COLUMN: &[&str] = &["Enter"];

// Search navigation bindings
pub const SEARCH_OPEN: &[&str] = &["Ctrl+f", "Ctrl+F"];
pub const SEARCH_CLOSE: &[&str] = &["Escape"];
pub const SEARCH_NEXT_RESULT: &[&str] = &["F3", "Enter"];
pub const SEARCH_PREVIOUS_RESULT: &[&str] = &["Shift+F3", "Shift+Enter"];
pub const SEARCH_CLEAR: &[&str] = &["Ctrl+Shift+f"];

// Shortcut bindings (action name → key combo)
pub const SHORTCUT_COPY_CELL: &str = "Ctrl+c";
pub const SHORTCUT_COPY_COLUMN: &str = "Ctrl+Shift+c";
pub const SHORTCUT_COPY_ROW: &str = "Ctrl+Alt+c";
pub const SHORTCUT_OPEN_COMMAND_PALETTE: &str = "Ctrl+/";
pub const SHORTCUT_CUSTOMIZE_LAYOUT: &str = "Ctrl+Shift+l";
pub const SHORTCUT_FOCUS_TABLE: &str = "Ctrl+t";
pub const SHORTCUT_FOCUS_FIRST_CELL: &str = "Ctrl+Home";
pub const SHORTCUT_FOCUS_LAST_CELL: &str = "Ctrl+End";
pub const SHORTCUT_FOCUS_FIRST_COLUMN: &str = "Ctrl+Left";
pub const SHORTCUT_FOCUS_LAST_COLUMN: &str = "Ctrl+Right";
pub const SHORTCUT_NEXT_COLUMN: &str = "Tab";
pub const SHORTCUT_PREVIOUS_COLUMN: &str = "Shift+Tab";
pub const SHORTCUT_EXPORT_SHORTCUTS: &str = "Ctrl+h";
pub const SHORTCUT_SELECT_ALL: &str = "Ctrl+a";

/// All default shortcuts as (action_name, key_combo) pairs.
pub const DEFAULT_SHORTCUTS: &[(&str, &str)] = &[
    ("copy_cell", "Ctrl+c"),
    ("copy_column", "Ctrl+Shift+c"),
    ("copy_row", "Ctrl+Alt+c"),
    ("open_command_palette", "Ctrl+/"),
    ("customize_layout", "Ctrl+Shift+l"),
    ("focus_table", "Ctrl+t"),
    ("focus_first_cell", "Ctrl+Home"),
    ("focus_last_cell", "Ctrl+End"),
    ("focus_first_column", "Ctrl+Left"),
    ("focus_last_column", "Ctrl+Right"),
    ("next_column", "Tab"),
    ("previous_column", "Shift+Tab"),
    ("export_shortcuts", "Ctrl+h"),
    ("select_all", "Ctrl+a"),
];
