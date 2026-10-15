impl KeyBindings {
    /// Get action for key event in table context
    pub fn get_table_action(&self, key_event: &KeyEvent) -> KeyboardAction {
        let key_str = key_event.to_string();

        // Check search actions first
        if self.search_navigation.open_search.contains(&key_str) {
            KeyboardAction::OpenSearch
        } else if self.search_navigation.close_search.contains(&key_str) {
            KeyboardAction::CloseSearch
        } else if self.search_navigation.next_result.contains(&key_str) {
            KeyboardAction::NextResult
        } else if self.search_navigation.previous_result.contains(&key_str) {
            KeyboardAction::PreviousResult
        } else if self.search_navigation.clear_search.contains(&key_str) {
            KeyboardAction::ClearSearch
        } else if self.table_navigation.move_up.contains(&key_str) {
            KeyboardAction::MoveUp
        } else if self.table_navigation.move_down.contains(&key_str) {
            KeyboardAction::MoveDown
        } else if self.table_navigation.move_left.contains(&key_str) {
            KeyboardAction::MoveLeft
        } else if self.table_navigation.move_right.contains(&key_str) {
            KeyboardAction::MoveRight
        } else if self.table_navigation.move_to_start.contains(&key_str) {
            KeyboardAction::MoveToStart
        } else if self.table_navigation.move_to_end.contains(&key_str) {
            KeyboardAction::MoveToEnd
        } else if self.table_navigation.page_up.contains(&key_str) {
            KeyboardAction::PageUp
        } else if self.table_navigation.page_down.contains(&key_str) {
            KeyboardAction::PageDown
        } else if self.table_navigation.select_cell.contains(&key_str) {
            KeyboardAction::SelectCell
        } else if self.table_navigation.select_row.contains(&key_str) {
            KeyboardAction::SelectRow
        } else if self.table_navigation.select_column.contains(&key_str) {
            KeyboardAction::SelectColumn
        } else if self.table_navigation.escape_selection.contains(&key_str) {
            KeyboardAction::EscapeSelection
        } else if self.table_navigation.select_all.contains(&key_str) {
            KeyboardAction::SelectAll
        } else if self.table_navigation.add_to_selection.contains(&key_str) {
            KeyboardAction::AddToSelection
        } else if self.table_navigation.range_selection.contains(&key_str) {
            KeyboardAction::RangeSelection
        } else if self.table_navigation.enter_visual_mode.contains(&key_str) {
            KeyboardAction::EnterVisualMode
        } else if self.table_navigation.exit_visual_mode.contains(&key_str) {
            KeyboardAction::ExitVisualMode
        } else if self.table_navigation.select_line.contains(&key_str) {
            KeyboardAction::SelectLine
        } else if self.table_navigation.extend_line_below.contains(&key_str) {
            KeyboardAction::ExtendLineBelow
        } else if self.table_navigation.select_column_helix.contains(&key_str) {
            KeyboardAction::SelectColumnHelix
        } else if self.table_navigation.select_word.contains(&key_str) {
            KeyboardAction::SelectWord
        } else if self.table_navigation.extend_word.contains(&key_str) {
            KeyboardAction::ExtendWord
        } else if self.table_navigation.goto_line_start.contains(&key_str) {
            KeyboardAction::GotoLineStart
        } else if self.table_navigation.goto_line_end.contains(&key_str) {
            KeyboardAction::GotoLineEnd
        } else {
            self.get_shortcut_action(&key_str)
        }
    }

    /// Get action for key event in header context
    pub fn get_header_action(&self, key_event: &KeyEvent) -> KeyboardAction {
        let key_str = key_event.to_string();

        if self.header_navigation.move_left.contains(&key_str) {
            KeyboardAction::MoveLeft
        } else if self.header_navigation.move_right.contains(&key_str) {
            KeyboardAction::MoveRight
        } else if self.header_navigation.toggle_sort.contains(&key_str) {
            KeyboardAction::ToggleSort
        } else if self.header_navigation.show_type_menu.contains(&key_str) {
            KeyboardAction::ShowTypeMenu
        } else if self.header_navigation.select_column.contains(&key_str) {
            KeyboardAction::SelectColumn
        } else {
            KeyboardAction::None
        }
    }

    /// Get action for shortcut keys
    fn get_shortcut_action(&self, key_str: &str) -> KeyboardAction {
        for (action, shortcut) in &self.shortcuts {
            if shortcut == key_str {
                return match action.as_str() {
                    "copy_cell" => KeyboardAction::CopyCell,
                    "copy_row" => KeyboardAction::CopyRow,
                    "copy_column" => KeyboardAction::CopyColumn,
                    "focus_table" => KeyboardAction::FocusTable,
                    "focus_first_cell" => KeyboardAction::FocusFirstCell,
                    "focus_last_cell" => KeyboardAction::FocusLastCell,
                    "focus_first_column" => KeyboardAction::FocusFirstColumn,
                    "focus_last_column" => KeyboardAction::FocusLastColumn,
                    "next_column" => KeyboardAction::NextColumn,
                    "previous_column" => KeyboardAction::PreviousColumn,
                    "export_shortcuts" => KeyboardAction::ExportShortcuts,
                    "select_all" => KeyboardAction::SelectAll,
                    "open_command_palette" => KeyboardAction::OpenCommandPalette,
                    "customize_layout" => KeyboardAction::CustomizeLayout,
                    _ => KeyboardAction::None,
                };
            }
        }
        KeyboardAction::None
    }

    /// Get search action for key event
    pub fn get_search_action(&self, key_event: &KeyEvent) -> KeyboardAction {
        let key_str = key_event.to_string();

        if self.search_navigation.open_search.contains(&key_str) {
            KeyboardAction::OpenSearch
        } else if self.search_navigation.close_search.contains(&key_str) {
            KeyboardAction::CloseSearch
        } else if self.search_navigation.next_result.contains(&key_str) {
            KeyboardAction::NextResult
        } else if self.search_navigation.previous_result.contains(&key_str) {
            KeyboardAction::PreviousResult
        } else if self.search_navigation.clear_search.contains(&key_str) {
            KeyboardAction::ClearSearch
        } else {
            KeyboardAction::None
        }
    }
}
