# Source-of-truth UI constants including CSS classes, UI text, and display limits
# This file defines consistent styling, messaging, and UI behavior limits
# throughout the application. Generates Rust constants via codegen.

{
  css_classes = {
    btn = {
      primary = "px-4 py-2 bg-blue-500 text-white rounded hover:bg-blue-600",
      secondary = "px-3 py-2 bg-gray-100 hover:bg-gray-200 rounded transition-colors",
      danger = "px-4 py-2 bg-red-500 text-white rounded hover:bg-red-600",
      success = "px-4 py-2 bg-green-500 text-white rounded hover:bg-green-600",
      icon = "p-1 rounded hover:bg-gray-100 disabled:opacity-50 disabled:cursor-not-allowed",
    },
    modal = {
      overlay = "fixed inset-0 bg-black bg-opacity-50 flex items-center justify-center z-50",
      content = "bg-white rounded-lg shadow-xl p-6 max-w-2xl max-h-[90vh] overflow-auto",
    },
    card = { base = "p-4 bg-white rounded-lg shadow" },
    panel = {
      header = "p-md px-lg bg-secondary border-b flex justify-between items-center",
      body = "p-lg bg-surface",
    },
    table = {
      header = "text-left p-2 bg-gray-50 font-medium",
      cell = "p-2 border-b border-gray-200",
      row_hover = "hover:bg-gray-50 transition-colors",
    },
    status = {
      success = "inline-block w-2 h-2 rounded-full bg-green-500",
      error = "inline-block w-2 h-2 rounded-full bg-red-500",
      warning = "inline-block w-2 h-2 rounded-full bg-yellow-500",
      idle = "inline-block w-2 h-2 rounded-full bg-gray-400",
    },
    text_color = { error = "text-red-500", success = "text-green-600", warning = "text-yellow-600", muted = "text-gray-500", primary = "text-blue-600" },
    message = { error = "text-red-500 text-sm mt-1", success = "text-green-600 text-sm mt-1", warning = "text-yellow-600 text-sm mt-1" },
    badge = {
      base = "px-2 py-1 rounded text-xs font-medium",
      primary = "bg-blue-100 text-blue-800",
      success = "bg-green-100 text-green-800",
      warning = "bg-yellow-100 text-yellow-800",
      error = "bg-red-100 text-red-800",
    },
    form = {
      input = "w-full px-3 py-2 border border-gray-300 rounded focus:outline-none focus:ring-2 focus:ring-blue-500",
      label = "block text-sm font-medium text-gray-700 mb-1",
      required_asterisk = "text-red-500 ml-1",
    },
    layout = { container_padding = "p-4", section_spacing = "mb-6", grid_cols_2 = "grid grid-cols-2 gap-4", grid_cols_3 = "grid grid-cols-3 gap-4" },
    transition = { colors = "transition-colors duration-200", all = "transition-all duration-200", opacity = "transition-opacity duration-300" },
    z = { dropdown = "z-10", modal = "z-50", tooltip = "z-40", notification = "z-60" },
  },
  ui_text = {
    loading = "Loading...",
    saving = "Saving...",
    processing = "Processing...",
    no_data = "No data available",
    required_field = "This field is required",
    cancel = "Cancel",
    save = "Save",
    delete = "Delete",
    confirm = "Confirm",
    close = "Close",
  },
  display_limits = {
    max_table_errors = 5,
    max_recent_commands = 5,
    max_row_errors_displayed = 50,
    max_validation_preview = 3,
    max_aggregate_errors_preview = 2,
    max_warnings_preview = 3,
    truncate_error_length = 20,
    truncate_warning_length = 30,
    truncate_row_key_length = 30,
    max_group_values_compact = 2,
    max_dependencies_tooltip = 3,
    max_pattern_examples = 3,
    max_patterns_display = 10,
    max_cell_error_display = 10,
    preview_error_rows_displayed = 3,
  },
  filename_limits = {
    max_part_length = 50,
    max_length = 255,
    min_validation_parts = 4,
  },
}