# Color constants derived from the shared palette.
# Generates Rust constants in seaglass-constants via codegen.

let palette = import "palette.ncl" in

{
  validation = {
    error = { hex = "#FF5733", rgb = "255, 87, 51", dark = "#CC462A" },
    warning = { hex = palette.brand.primary, rgb = palette.brand.primary_rgb, dark = palette.brand.primary_dark },
    success = { hex = palette.brand.accent, rgb = palette.brand.accent_rgb, dark = "#3EA49C" },
    info = { hex = "#4169E1", rgb = "65, 105, 225", dark = "#3457B5" },
  },
  severity = {
    critical = "#8B0000",
    high = "#FF0000",
    medium = "#FF8C00",
    low = "#FFD700",
  },
  ui = {
    primary = { hex = palette.brand.primary, rgb = palette.brand.primary_rgb, dark = palette.brand.primary_dark, light = palette.brand.primary_light },
    secondary = { hex = "#FFE66D", rgb = "255, 230, 109", dark = "#CCB354", light = "#FFF0A3" },
    background = { base = "#FFFFFF", darker = "#F5F5F5", lighter = "#FAFAFA", elevated = "#FFFFFF", secondary = "#F0F0F0" },
    text = { base = "#333333", muted = "#666666", secondary = "#666666", dim = "#999999", light = "#FFFFFF" },
    border = { base = "#CCCCCC", light = "#E0E0E0", dark = "#999999", focus = palette.brand.primary },
    shadow = { base = "rgba(0, 0, 0, 0.1)", strong = "rgba(0, 0, 0, 0.2)", light = "rgba(0, 0, 0, 0.05)" },
    hover = { background = "#F0F0F0", cell = "#D0D0D0" },
    active = { background = "#E0E0E0" },
    selected = { row = "rgba(255, 102, 0, 0.1)", column = "rgba(255, 102, 0, 0.2)", cell = palette.brand.highlight },
    button = { primary = palette.brand.primary, primary_hover = palette.brand.primary_light, primary_active = palette.brand.primary_dark, text = "#FFFFFF" },
    status_bg = { error = "rgba(255, 23, 68, 0.1)", warning = "rgba(255, 102, 0, 0.1)", success = "rgba(78, 205, 196, 0.1)", info = "rgba(65, 105, 225, 0.1)" },
    surface = { panel = "#FFFFFF", base = "#F0F0F0", input = "#FFFFFF" },
  },
  css_vars = {
    primary = "var(--color-primary)",
    secondary = "var(--color-secondary)",
    background = "var(--color-background)",
    text = "var(--color-text)",
    border = "var(--color-border)",
    shadow = "var(--color-shadow)",
    highlight = "var(--color-highlight)",
    error = "var(--color-error)",
    warning = "var(--color-warning)",
    success = "var(--color-success)",
    info = "var(--color-info)",
    text_secondary = "var(--color-text-secondary)",
    text_muted = "var(--color-text-muted)",
    hover_background = "var(--color-hover-background)",
    active = "var(--color-active)",
    surface = "var(--color-surface)",
  },
}
