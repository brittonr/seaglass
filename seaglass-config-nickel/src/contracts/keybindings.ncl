# Contract for KeyBindings configuration.

let Common = import "common.ncl" in

{
  _KeyChord = Common.KeyChord,

  _Chords = fun label value =>
    let non_empty = value | Common.NonEmptyArray in
    non_empty | Array _KeyChord,

  TableNavigation = {
    move_up | _Chords,
    move_down | _Chords,
    move_left | _Chords,
    move_right | _Chords,
    move_to_start | _Chords,
    move_to_end | _Chords,
    page_up | _Chords,
    page_down | _Chords,
    select_cell | _Chords,
    select_column | _Chords,
    select_row | _Chords,
    escape_selection | _Chords,
    select_all | _Chords,
    add_to_selection | _Chords,
    range_selection | _Chords,
    enter_visual_mode | _Chords,
    exit_visual_mode | _Chords,
    select_line | _Chords,
    extend_line_below | _Chords,
    select_column_helix | _Chords,
    select_word | _Chords,
    extend_word | _Chords,
    goto_line_start | _Chords,
    goto_line_end | _Chords,
  },

  HeaderNavigation = {
    move_left | _Chords,
    move_right | _Chords,
    toggle_sort | _Chords,
    show_type_menu | _Chords,
    select_column | _Chords,
  },

  SearchNavigation = {
    open_search | _Chords,
    close_search | _Chords,
    next_result | _Chords,
    previous_result | _Chords,
    clear_search | _Chords,
  },

  KeyBindings = {
    table_navigation | TableNavigation,
    header_navigation | HeaderNavigation,
    search_navigation | SearchNavigation,
    shortcuts | { .. },
  },
}
