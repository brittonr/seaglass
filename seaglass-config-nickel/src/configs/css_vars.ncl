# CSS custom property definitions — single source of truth.
#
# Imports palette, spacing, and dimensions to produce a flat record
# of CSS custom property values. Codegen writes these as :root declarations.

let palette = import "palette.ncl" in
let sp = import "spacing.ncl" in
let dimensions = import "dimensions.ncl" in

let px = fun n => "%{std.string.from_number n}px" in

{
  colors = {
    primary = palette.brand.primary,
    primary_dark = palette.brand.primary_dark,
    primary_light = palette.brand.primary_light,
    highlight = palette.brand.highlight,
    accent = palette.brand.accent,
    success = palette.semantic.success,
    warning = palette.semantic.warning,
    error = palette.semantic.error,
    error_dark = palette.semantic.error_dark,
    retro_pink = palette.retro.pink,
    retro_green = palette.retro.green,
    retro_blue = palette.retro.blue,
    retro_purple = palette.retro.purple,
  },

  spacing = {
    xs = px sp.spacing.xs,
    sm = px sp.spacing.sm,
    sm_md = px sp.spacing.sm_md,
    md = px sp.spacing.md,
    lg = px sp.spacing.lg,
    xl = px sp.spacing.xl,
    xl2 = px sp.spacing.xl2,
    xl3 = px sp.spacing.xl3,
    xl4 = px sp.spacing.xl4,
  },

  radius = {
    xs = px sp.radius.xs,
    sm = px sp.radius.sm,
    md = px sp.radius.md,
    lg = px sp.radius.lg,
    xl = px sp.radius.xl,
  },

  font_size = {
    xs = px sp.font_size.xs,
    sm = px sp.font_size.sm,
    sm_lg = px sp.font_size.sm_lg,
    sm_md = px sp.font_size.sm_md,
    md_sm = px sp.font_size.md_sm,
    md = px sp.font_size.md,
    lg = px sp.font_size.lg,
    xl = px sp.font_size.xl,
    xl2 = px sp.font_size.xl2,
    xl3 = px sp.font_size.xl3,
  },

  z_index = {
    dropdown = std.string.from_number sp.z_index.dropdown,
    overlay = std.string.from_number sp.z_index.overlay,
    modal = std.string.from_number sp.z_index.modal,
    tooltip = std.string.from_number sp.z_index.tooltip,
  },
}
