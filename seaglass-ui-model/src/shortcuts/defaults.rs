impl KeyBindings {
    pub fn from_constants() -> Self {
        /// Convert a `&[&str]` constant into `Vec<String>`.
        fn v(slice: &[&str]) -> Vec<String> {
            slice.iter().map(|s| (*s).to_string()).collect()
        }

        Self {
            table_navigation: TableNavigation {
                move_up: v(seaglass_constants::keybindings::TABLE_MOVE_UP),
                move_down: v(seaglass_constants::keybindings::TABLE_MOVE_DOWN),
                move_left: v(seaglass_constants::keybindings::TABLE_MOVE_LEFT),
                move_right: v(seaglass_constants::keybindings::TABLE_MOVE_RIGHT),
                move_to_start: v(seaglass_constants::keybindings::TABLE_MOVE_TO_START),
                move_to_end: v(seaglass_constants::keybindings::TABLE_MOVE_TO_END),
                page_up: v(seaglass_constants::keybindings::TABLE_PAGE_UP),
                page_down: v(seaglass_constants::keybindings::TABLE_PAGE_DOWN),
                select_cell: v(seaglass_constants::keybindings::TABLE_SELECT_CELL),
                select_column: v(seaglass_constants::keybindings::TABLE_SELECT_COLUMN),
                select_row: v(seaglass_constants::keybindings::TABLE_SELECT_ROW),
                escape_selection: v(seaglass_constants::keybindings::TABLE_ESCAPE_SELECTION),
                select_all: v(seaglass_constants::keybindings::TABLE_SELECT_ALL),
                add_to_selection: v(seaglass_constants::keybindings::TABLE_ADD_TO_SELECTION),
                range_selection: v(seaglass_constants::keybindings::TABLE_RANGE_SELECTION),
                enter_visual_mode: v(seaglass_constants::keybindings::TABLE_ENTER_VISUAL_MODE),
                exit_visual_mode: v(seaglass_constants::keybindings::TABLE_EXIT_VISUAL_MODE),
                select_line: v(seaglass_constants::keybindings::TABLE_SELECT_LINE),
                extend_line_below: v(seaglass_constants::keybindings::TABLE_EXTEND_LINE_BELOW),
                select_column_helix: v(seaglass_constants::keybindings::TABLE_SELECT_COLUMN_HELIX),
                select_word: v(seaglass_constants::keybindings::TABLE_SELECT_WORD),
                extend_word: v(seaglass_constants::keybindings::TABLE_EXTEND_WORD),
                goto_line_start: v(seaglass_constants::keybindings::TABLE_GOTO_LINE_START),
                goto_line_end: v(seaglass_constants::keybindings::TABLE_GOTO_LINE_END),
            },
            header_navigation: HeaderNavigation {
                move_left: v(seaglass_constants::keybindings::HEADER_MOVE_LEFT),
                move_right: v(seaglass_constants::keybindings::HEADER_MOVE_RIGHT),
                toggle_sort: v(seaglass_constants::keybindings::HEADER_TOGGLE_SORT),
                show_type_menu: v(seaglass_constants::keybindings::HEADER_SHOW_TYPE_MENU),
                select_column: v(seaglass_constants::keybindings::HEADER_SELECT_COLUMN),
            },
            search_navigation: SearchNavigation {
                open_search: v(seaglass_constants::keybindings::SEARCH_OPEN),
                close_search: v(seaglass_constants::keybindings::SEARCH_CLOSE),
                next_result: v(seaglass_constants::keybindings::SEARCH_NEXT_RESULT),
                previous_result: v(seaglass_constants::keybindings::SEARCH_PREVIOUS_RESULT),
                clear_search: v(seaglass_constants::keybindings::SEARCH_CLEAR),
            },
            shortcuts: Self::default_shortcuts(),
        }
    }

    fn default_shortcuts() -> std::collections::HashMap<String, String> {
        seaglass_constants::keybindings::DEFAULT_SHORTCUTS
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }
}
