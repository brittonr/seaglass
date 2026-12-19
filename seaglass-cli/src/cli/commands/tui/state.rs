//! Pure state machine for the instant terminal table explorer (`seaglass-cli tui`).

/// Cell-pinned diagnostic surfaced in the TUI inspector panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiCellDiagnostic {
    pub row_index: usize,
    pub column_index: usize,
    pub column_name: String,
    pub severity: &'static str,
    pub code: &'static str,
    pub message: String,
}

/// Pure interactive command parsed from keyboard/stdin input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiCommand {
    MoveDown,
    MoveUp,
    MoveRight,
    MoveLeft,
    PageDown,
    PageUp,
    SetFilter(String),
    ClearFilter,
    ToggleStats,
    ToggleDiagnostics,
    ToggleHelp,
    Quit,
}

/// Pure explorer state for viewport navigation, filtering, stats, and diagnostics.
#[derive(Debug, Clone)]
pub struct TuiExplorerState {
    pub source_label: String,
    pub format_label: String,
    pub table: seaglass_dataframe_display_adapter::TableData,
    pub profiles: Vec<seaglass_display_model::column_profile_logic::ColumnProfile>,
    pub diagnostics: Vec<TuiCellDiagnostic>,
    pub filtered_row_indices: Vec<usize>,
    pub filter_expr: Option<String>,
    pub selected_row: usize,
    pub selected_col: usize,
    pub row_offset: usize,
    pub col_offset: usize,
    pub viewport_rows: usize,
    pub viewport_cols: usize,
    pub show_stats: bool,
    pub show_diagnostics: bool,
    pub show_help: bool,
}

impl TuiExplorerState {
    /// Construct initial explorer state with optional pre-applied filter expression.
    pub fn new(
        source_label: String,
        format_label: String,
        table: seaglass_dataframe_display_adapter::TableData,
        profiles: Vec<seaglass_display_model::column_profile_logic::ColumnProfile>,
        initial_filter: Option<String>,
    ) -> Self {
        let diagnostics = scan_cell_diagnostics(&table);
        let mut state = Self {
            source_label,
            format_label,
            table,
            profiles,
            diagnostics,
            filtered_row_indices: Vec::new(),
            filter_expr: None,
            selected_row: 0,
            selected_col: 0,
            row_offset: 0,
            col_offset: 0,
            viewport_rows: 16,
            viewport_cols: 6,
            show_stats: false,
            show_diagnostics: false,
            show_help: false,
        };
        state.set_filter(initial_filter);
        state
    }

    /// Apply a live filter expression (`col=needle`, `col:needle`, or plain substring).
    pub fn set_filter(&mut self, expr: Option<String>) {
        let cleaned = expr
            .map(|raw| raw.trim().to_string())
            .filter(|trimmed| !trimmed.is_empty());
        self.filter_expr = cleaned.clone();
        self.filtered_row_indices = match cleaned {
            None => (0..self.table.rows.len()).collect(),
            Some(ref pattern) => compute_filtered_indices(&self.table, pattern),
        };
        self.selected_row = 0;
        self.row_offset = 0;
    }

    /// Apply one interactive command; returns `false` when the user quits.
    pub fn apply_command(&mut self, command: TuiCommand) -> bool {
        match command {
            TuiCommand::MoveDown => self.move_row(1),
            TuiCommand::MoveUp => self.move_row(-1),
            TuiCommand::PageDown => {
                self.move_row(isize::try_from(self.viewport_rows).unwrap_or(16));
            }
            TuiCommand::PageUp => self.move_row(-isize::try_from(self.viewport_rows).unwrap_or(16)),
            TuiCommand::MoveRight => self.move_col(1),
            TuiCommand::MoveLeft => self.move_col(-1),
            TuiCommand::SetFilter(expr) => self.set_filter(Some(expr)),
            TuiCommand::ClearFilter => self.set_filter(None),
            TuiCommand::ToggleStats => self.show_stats = !self.show_stats,
            TuiCommand::ToggleDiagnostics => self.show_diagnostics = !self.show_diagnostics,
            TuiCommand::ToggleHelp => self.show_help = !self.show_help,
            TuiCommand::Quit => return false,
        }
        true
    }

    /// Return the underlying table row index for the currently selected filtered row.
    pub fn selected_source_row(&self) -> Option<usize> {
        self.filtered_row_indices.get(self.selected_row).copied()
    }

    /// Return the profile for the currently selected column, if present.
    pub fn selected_column_profile(
        &self,
    ) -> Option<&seaglass_display_model::column_profile_logic::ColumnProfile> {
        self.profiles.get(self.selected_col)
    }

    /// Return diagnostics pinned to the currently selected cell.
    pub fn diagnostics_for_selected_cell(&self) -> Vec<&TuiCellDiagnostic> {
        let Some(src_row) = self.selected_source_row() else {
            return Vec::new();
        };
        self.diagnostics
            .iter()
            .filter(|diag| diag.row_index == src_row && diag.column_index == self.selected_col)
            .collect()
    }

    fn move_row(&mut self, delta: isize) {
        let len = self.filtered_row_indices.len();
        if len == 0 {
            self.selected_row = 0;
            self.row_offset = 0;
            return;
        }
        let max_idx = len.saturating_sub(1);
        let next = if delta >= 0 {
            self.selected_row
                .saturating_add(delta.unsigned_abs())
                .min(max_idx)
        } else {
            self.selected_row.saturating_sub(delta.unsigned_abs())
        };
        self.selected_row = next;
        if self.selected_row < self.row_offset {
            self.row_offset = self.selected_row;
        } else if self.selected_row >= self.row_offset.saturating_add(self.viewport_rows) {
            self.row_offset = self
                .selected_row
                .saturating_add(1)
                .saturating_sub(self.viewport_rows);
        }
    }

    fn move_col(&mut self, delta: isize) {
        let len = self.table.column_names.len();
        if len == 0 {
            self.selected_col = 0;
            self.col_offset = 0;
            return;
        }
        let max_idx = len.saturating_sub(1);
        let next = if delta >= 0 {
            self.selected_col
                .saturating_add(delta.unsigned_abs())
                .min(max_idx)
        } else {
            self.selected_col.saturating_sub(delta.unsigned_abs())
        };
        self.selected_col = next;
        if self.selected_col < self.col_offset {
            self.col_offset = self.selected_col;
        } else if self.selected_col >= self.col_offset.saturating_add(self.viewport_cols) {
            self.col_offset = self
                .selected_col
                .saturating_add(1)
                .saturating_sub(self.viewport_cols);
        }
    }
}

/// Pure command parser for line-oriented or single-key terminal input.
pub fn parse_command_line(raw: &str) -> Option<TuiCommand> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    debug_assert_ne!(trimmed, "");
    if let Some(expr) = trimmed.strip_prefix('/') {
        return Some(TuiCommand::SetFilter(expr.trim().to_string()));
    }
    debug_assert!(!trimmed.starts_with('/'));
    match trimmed {
        "q" | "quit" | "exit" => Some(TuiCommand::Quit),
        "j" | "down" => Some(TuiCommand::MoveDown),
        "k" | "up" => Some(TuiCommand::MoveUp),
        "l" | "right" => Some(TuiCommand::MoveRight),
        "h" | "left" => Some(TuiCommand::MoveLeft),
        "n" | "pgdn" => Some(TuiCommand::PageDown),
        "p" | "pgup" => Some(TuiCommand::PageUp),
        "c" | "clear" => Some(TuiCommand::ClearFilter),
        "s" | "stats" => Some(TuiCommand::ToggleStats),
        "d" | "diag" | "inspect" => Some(TuiCommand::ToggleDiagnostics),
        "?" | "help" => Some(TuiCommand::ToggleHelp),
        _ => None,
    }
}

fn compute_filtered_indices(
    table: &seaglass_dataframe_display_adapter::TableData,
    expr: &str,
) -> Vec<usize> {
    debug_assert_ne!(expr, "");
    let column_filter = expr
        .split_once('=')
        .or_else(|| expr.split_once(':'))
        .and_then(|(col, val)| {
            let col_trimmed = col.trim();
            let col_idx = table
                .column_names
                .iter()
                .position(|name| name.eq_ignore_ascii_case(col_trimmed))?;
            Some((col_idx, val.trim().to_ascii_lowercase()))
        });
    let needle = expr.to_ascii_lowercase();
    let mut matched = Vec::new();
    for (row_idx, row) in table.rows.iter().enumerate() {
        let keep = match &column_filter {
            Some((col_idx, col_needle)) => row
                .get(*col_idx)
                .is_some_and(|cell| cell.to_ascii_lowercase().contains(col_needle)),
            None => row
                .iter()
                .any(|cell| cell.to_ascii_lowercase().contains(&needle)),
        };
        if keep {
            matched.push(row_idx);
        }
    }
    debug_assert!(matched.len() <= table.rows.len());
    matched
}

fn scan_cell_diagnostics(
    table: &seaglass_dataframe_display_adapter::TableData,
) -> Vec<TuiCellDiagnostic> {
    const MAX_DIAGNOSTICS: usize = 256;
    debug_assert!(MAX_DIAGNOSTICS > 0);
    let mut diags = Vec::new();
    for (row_index, row) in table.rows.iter().enumerate() {
        for (column_index, value) in row.iter().enumerate() {
            if diags.len() >= MAX_DIAGNOSTICS {
                return diags;
            }
            let column_name = table
                .column_names
                .get(column_index)
                .cloned()
                .unwrap_or_else(|| format!("col_{column_index}"));
            if value == "null" || value == "NULL" || value.is_empty() {
                diags.push(TuiCellDiagnostic {
                    row_index,
                    column_index,
                    column_name,
                    severity: "WARN",
                    code: "CELL_NULL_OR_EMPTY",
                    message: "cell is empty or null".to_string(),
                });
            } else if value.starts_with(char::is_whitespace) || value.ends_with(char::is_whitespace)
            {
                diags.push(TuiCellDiagnostic {
                    row_index,
                    column_index,
                    column_name,
                    severity: "INFO",
                    code: "CELL_UNTRIMMED_WHITESPACE",
                    message: "cell contains leading or trailing whitespace".to_string(),
                });
            }
        }
    }
    debug_assert!(diags.len() <= MAX_DIAGNOSTICS);
    diags
}
