# Source-of-truth spacing constants for consistent spacing throughout the app
# This file defines all spacing, padding, margin, radius, z-index, and font size values
# and generates Rust constants via codegen.

{
  spacing = { xs = 2, sm = 4, sm_md = 6, md = 8, lg = 12, xl = 16, xl2 = 24, xl3 = 32, xl4 = 48 },
  padding = { button = "6px 12px", input = "4px 8px" },
  radius = { xs = 2, sm = 3, md = 4, lg = 6, xl = 8 },
  z_index = { dropdown = 50, overlay = 999, modal = 1000, tooltip = 10000 },
  font_size = { xs = 8, sm = 10, sm_lg = 11, sm_md = 12, md_sm = 13, md = 14, lg = 16, xl = 18, xl2 = 20, xl3 = 24 },
}