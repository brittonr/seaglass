// Functional core: keybinding types, configuration, and action resolution

/// Errors that can occur with keybindings operations
#[derive(thiserror::Error, Debug)]
pub enum KeybindingsError {
    #[error("Failed to read keybindings file '{path}': {source}")]
    FileReadError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to write keybindings file '{path}': {source}")]
    FileWriteError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to parse keybindings: {0}")]
    ParseError(String),

    #[error("Failed to serialize keybindings: {0}")]
    SerializeError(String),
}

/// Configuration for keyboard navigation
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KeyBindings {
    pub table_navigation: TableNavigation,
    pub header_navigation: HeaderNavigation,
    pub search_navigation: SearchNavigation,
    pub shortcuts: std::collections::HashMap<String, String>,
}

/// Table cell navigation key bindings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TableNavigation {
    pub move_up: Vec<String>,
    pub move_down: Vec<String>,
    pub move_left: Vec<String>,
    pub move_right: Vec<String>,
    pub move_to_start: Vec<String>,
    pub move_to_end: Vec<String>,
    pub page_up: Vec<String>,
    pub page_down: Vec<String>,
    pub select_cell: Vec<String>,
    pub select_row: Vec<String>,
    pub select_column: Vec<String>,
    pub escape_selection: Vec<String>,
    pub select_all: Vec<String>,
    pub add_to_selection: Vec<String>,
    pub range_selection: Vec<String>,
    pub enter_visual_mode: Vec<String>,
    pub exit_visual_mode: Vec<String>,
    // Helix-style selection shortcuts
    pub select_line: Vec<String>,
    pub extend_line_below: Vec<String>,
    pub select_column_helix: Vec<String>,
    pub select_word: Vec<String>,
    pub extend_word: Vec<String>,
    pub goto_line_start: Vec<String>,
    pub goto_line_end: Vec<String>,
}

/// Header navigation key bindings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HeaderNavigation {
    pub move_left: Vec<String>,
    pub move_right: Vec<String>,
    pub toggle_sort: Vec<String>,
    pub show_type_menu: Vec<String>,
    pub select_column: Vec<String>,
}

/// Search navigation key bindings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SearchNavigation {
    pub open_search: Vec<String>,
    pub close_search: Vec<String>,
    pub next_result: Vec<String>,
    pub previous_result: Vec<String>,
    pub clear_search: Vec<String>,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self::from_constants()
    }
}

/// Actions that can be triggered by keyboard events
#[derive(Debug, Clone, PartialEq)]
pub enum KeyboardAction {
    // Navigation
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    MoveToStart,
    MoveToEnd,
    PageUp,
    PageDown,

    // Selection
    SelectCell,
    SelectRow,
    SelectColumn,
    EscapeSelection,
    SelectAll,

    // Multiple selection
    AddToSelection, // Ctrl+click
    RangeSelection, // Shift+click

    // Visual mode (Helix-style)
    EnterVisualMode, // Enter selection mode
    ExitVisualMode,  // Exit selection mode

    // Helix-style selection actions
    SelectLine,        // Select current row (x)
    ExtendLineBelow,   // Extend selection to line below (X)
    SelectColumnHelix, // Select entire column (Alt+x)
    SelectWord,        // Select word/cell (w)
    ExtendWord,        // Extend selection by word (W)
    GotoLineStart,     // Go to start of row (0)
    GotoLineEnd,       // Go to end of row ($)

    // Header actions
    ToggleSort,
    ShowTypeMenu,

    // Search actions
    OpenSearch,
    CloseSearch,
    NextResult,
    PreviousResult,
    ClearSearch,

    // Shortcuts
    CopyCell,
    CopyRow,
    CopyColumn,
    FocusTable,
    FocusFirstCell,
    FocusLastCell,
    FocusFirstColumn,
    FocusLastColumn,
    NextColumn,
    PreviousColumn,
    ExportShortcuts,

    // Command palette
    OpenCommandPalette,

    // Layout customization
    CustomizeLayout,

    // No action
    None,
}

/// Helper struct to parse keyboard events
#[derive(Debug, Clone)]
pub struct KeyEvent {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyEvent {
    pub fn new(key: &str, ctrl: bool, shift: bool, alt: bool, meta: bool) -> Self {
        Self {
            key: key.to_string(),
            ctrl,
            shift,
            alt,
            meta,
        }
    }
}

impl std::fmt::Display for KeyEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut parts = Vec::new();

        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.meta {
            parts.push("Meta");
        }
        parts.push(&self.key);

        write!(f, "{}", parts.join("+"))
    }
}
