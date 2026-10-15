# Shared color palette — single source of truth for brand and semantic colors.
# Both colors.ncl (Rust constants) and theme.ncl (runtime themes) derive from this.

{
  brand = {
    primary = "#FF6600",
    primary_dark = "#CC5200",
    primary_light = "#FF8533",
    primary_rgb = "255, 102, 0",
    highlight = "#FF8500",
    accent = "#4ECDC4",
    accent_rgb = "78, 205, 196",
  },

  semantic = {
    success = "#4ECDC4",
    warning = "#FF6600",
    error = "#FF1744",
    error_dark = "#CC1236",
  },

  retro = {
    pink = "#FF69B4",
    green = "#39FF14",
    blue = "#1E90FF",
    purple = "#8A2BE2",
  },
}
