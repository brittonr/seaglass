# Source-of-truth dimension constants for UI sizing across the application
# This file defines all UI dimension values including modal sizes, panel dimensions,
# component sizes, and layout constraints. Generates Rust constants via codegen.

{
  virtual_table = { row_height = 32.0, buffer_rows = 5 },
  resize = { gutter_size = 4.0, min_drag_drop_y = 40.0 },
  panel = {
    min_width_pct = 10.0, max_width_pct = 40.0,
    default_left_width = 20.0, default_right_width = 25.0, default_bottom_height = 30.0,
  },
  modal = { small_width = "400px", medium_width = "600px", large_width = "800px", min_height = "200px", max_height = "90vh" },
  sidebar = { width = "300px", collapsed_width = "50px", min_width = "200px", max_width = "500px" },
  header = { height = "60px", footer_height = "40px", toolbar_height = "48px" },
  component = { button_height = "36px", input_height = "40px", dropdown_max_height = "300px", toast_width = "350px", tooltip_max_width = "250px" },
  grid = { header_height = "40px", cell_padding = "8px", min_column_width = "50px", max_column_width = "500px" },
  scrollbar = { width = "12px", thumb_min_height = "30px" },
  z_layers = { dropdown = 100, modal_backdrop = 200, modal = 201, tooltip = 300, toast = 400 },
  dropdown_default = { max_height = "200px", max_height_value = 200 },
  icon = { large = 32, xlarge = 48 },
  color_swatch = { width = 30, height = 20 },
  indicator = { size = 8 },
  context_menu = { min_width = 180 },
  panel_content = { max_height = 400 },
  error_list = { max_height = 150 },
  textarea = { min_height = 60, medium_height = 80 },
  debug_panel = { max_width = 320 },
  panel_header = { height = 20 },
  resize_gutter_visual = { size = 4, half_size = 2 },
  drag_ghost = { width = 200, height = 30 },
  preview = { max_height = 100 },
}
