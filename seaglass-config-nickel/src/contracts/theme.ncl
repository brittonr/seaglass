# Contract for Theme configuration.

let Common = import "common.ncl" in

{
  _NonEmptyString = Common.NonEmpty,
  _ColorHex = Common.ColorHex,
  _RgbTriple = Common.RgbTriple,
  _CssLengthList = Common.CssLengthList,

  ThemeColors = {
    primary | _ColorHex,
    secondary | _ColorHex,
    background | _ColorHex,
    text | _ColorHex,
    text_secondary | _ColorHex | optional,
    border | _ColorHex,
    border_heavy | _ColorHex | optional,
    shadow | _ColorHex,
    shadow_offset | _CssLengthList | optional,
    highlight | _ColorHex,
    apply_button | _ColorHex,
    apply_button_text | _ColorHex,
    selected_row | _ColorHex,
    selected_column | _ColorHex,
    selected_cell | _ColorHex | optional,
    background_darker | _ColorHex | optional,
    background_lighter | _ColorHex | optional,
    background_elevated | _ColorHex | optional,
    text_muted | _ColorHex | optional,
    primary_dark | _ColorHex | optional,
    accent | _ColorHex | optional,
    accent_dark | _ColorHex | optional,
    error | _ColorHex | optional,
    error_dark | _ColorHex | optional,
    success | _ColorHex | optional,
    warning | _ColorHex | optional,
    primary_rgb | _RgbTriple | optional,
    accent_rgb | _RgbTriple | optional,
    hover_background | _ColorHex | optional,
    hover_cell | _ColorHex | optional,
    surface | _ColorHex | optional,
    retro_pink | _ColorHex | optional,
    retro_green | _ColorHex | optional,
    retro_blue | _ColorHex | optional,
    retro_purple | _ColorHex | optional,
    # Extra fields allowed for extensibility
    ..
  },

  Theme = {
    name | _NonEmptyString,
    colors | ThemeColors,
  },

  ThemeConfig = {
    themes | Common.NonEmptyArray | Array Theme,
  },
}
