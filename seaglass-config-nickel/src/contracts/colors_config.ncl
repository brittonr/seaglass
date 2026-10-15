# Contract for colors.ncl config structure.

let Common = import "common.ncl" in

{
  _ColorHex = Common.ColorHex,
  _RgbTriple = Common.RgbTriple,

  ColorHex = _ColorHex,

  ColorWithVariants = {
    hex | _ColorHex,
    rgb | _RgbTriple,
    dark | _ColorHex,
    light | _ColorHex | optional,
  },

  ValidationColors = {
    error | ColorWithVariants,
    warning | ColorWithVariants,
    success | ColorWithVariants,
    info | ColorWithVariants,
  },

  SeverityColors = {
    critical | _ColorHex,
    high | _ColorHex,
    medium | _ColorHex,
    low | _ColorHex,
  },

  BackgroundColors = {
    base | _ColorHex,
    darker | _ColorHex,
    lighter | _ColorHex,
    elevated | _ColorHex,
    secondary | _ColorHex,
  },

  TextColors = {
    base | _ColorHex,
    muted | _ColorHex,
    secondary | _ColorHex,
    dim | _ColorHex,
    light | _ColorHex,
  },

  BorderColors = {
    base | _ColorHex,
    light | _ColorHex,
    dark | _ColorHex,
    focus | _ColorHex,
  },

  ShadowColors = {
    base | String,
    strong | String,
    light | String,
  },

  HoverColors = {
    background | _ColorHex,
    cell | _ColorHex,
  },

  ActiveColors = {
    background | _ColorHex,
  },

  SelectedColors = {
    row | String,
    column | String,
    cell | _ColorHex,
  },

  ButtonColors = {
    primary | _ColorHex,
    primary_hover | _ColorHex,
    primary_active | _ColorHex,
    text | _ColorHex,
  },

  StatusBgColors = {
    error | String,
    warning | String,
    success | String,
    info | String,
  },

  SurfaceColors = {
    panel | _ColorHex,
    base | _ColorHex,
    input | _ColorHex,
  },

  UiColors = {
    primary | ColorWithVariants,
    secondary | ColorWithVariants,
    background | BackgroundColors,
    text | TextColors,
    border | BorderColors,
    shadow | ShadowColors,
    hover | HoverColors,
    active | ActiveColors,
    selected | SelectedColors,
    button | ButtonColors,
    status_bg | StatusBgColors,
    surface | SurfaceColors,
  },

  CssVars = {
    primary | String,
    secondary | String,
    background | String,
    text | String,
    border | String,
    shadow | String,
    highlight | String,
    error | String,
    warning | String,
    success | String,
    info | String,
    text_secondary | String,
    text_muted | String,
    hover_background | String,
    active | String,
    surface | String,
  },

  ColorsConfig = {
    validation | ValidationColors,
    severity | SeverityColors,
    ui | UiColors,
    css_vars | CssVars,
  },
}
