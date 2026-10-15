# Seaglass Table Navigation Key Bindings Configuration
# This file defines all keyboard shortcuts for table navigation and interaction.
# Defaults are defined in seaglass-nickel/src/configs/keybindings.ncl.

{
  table_navigation = {
    # Basic movement keys
    move_up = ["ArrowUp"],
    move_down = ["ArrowDown"],
    move_left = ["ArrowLeft"],
    move_right = ["ArrowRight"],

    # Jump to start/end of row
    move_to_start = ["Home"],
    move_to_end = ["End"],

    # Page navigation
    page_up = ["PageUp"],
    page_down = ["PageDown"],

    # Selection actions (column-focused)
    select_cell = ["Enter", "Space"],
    select_column = ["Shift+Space"],
    select_row = ["Ctrl+Shift+Space"],
    escape_selection = ["Ctrl+Escape"],
    select_all = ["Ctrl+a"],

    # Multiple selection
    add_to_selection = ["Ctrl+Enter"],
    range_selection = ["Shift+Enter"],

    # Visual mode (Helix-style selection)
    enter_visual_mode = ["v"],
    exit_visual_mode = ["Escape"],

    # Helix-style selection shortcuts
    select_line = ["x"],
    extend_line_below = ["X"],
    select_column_helix = ["Alt+x"],
    select_word = ["w"],
    extend_word = ["W"],
    goto_line_start = ["0"],
    goto_line_end = ["$"],
  },

  header_navigation = {
    move_left = ["ArrowLeft"],
    move_right = ["ArrowRight"],
    toggle_sort = ["Space"],
    show_type_menu = ["t", "T"],
    select_column = ["Enter"],
  },

  search_navigation = {
    open_search = ["Ctrl+f", "Ctrl+F"],
    close_search = ["Escape"],
    next_result = ["F3", "Enter"],
    previous_result = ["Shift+F3", "Shift+Enter"],
    clear_search = ["Ctrl+Shift+f"],
  },

  shortcuts = {
    # Copy operations (column-focused priority)
    copy_cell = "Ctrl+c",
    copy_column = "Ctrl+Shift+c",
    copy_row = "Ctrl+Alt+c",

    # Command palette
    open_command_palette = "Ctrl+/",

    # Layout customization
    customize_layout = "Ctrl+Shift+l",

    # Focus shortcuts
    focus_table = "Ctrl+t",
    focus_first_cell = "Ctrl+Home",
    focus_last_cell = "Ctrl+End",
    focus_first_column = "Ctrl+Left",
    focus_last_column = "Ctrl+Right",
    next_column = "Tab",
    previous_column = "Shift+Tab",

    # Export shortcuts
    export_shortcuts = "Ctrl+h",

    # Selection
    select_all = "Ctrl+a",
  },
}
