# Contract for palette.ncl config structure.

let Common = import "common.ncl" in

{
  _ColorHex = Common.ColorHex,
  _RgbTriple = Common.RgbTriple,

  ColorHex = _ColorHex,

  BrandColors = {
    primary | _ColorHex,
    primary_dark | _ColorHex,
    primary_light | _ColorHex,
    primary_rgb | _RgbTriple,
    highlight | _ColorHex,
    accent | _ColorHex,
    accent_rgb | _RgbTriple,
  },

  SemanticColors = {
    success | _ColorHex,
    warning | _ColorHex,
    error | _ColorHex,
    error_dark | _ColorHex,
  },

  RetroColors = {
    pink | _ColorHex,
    green | _ColorHex,
    blue | _ColorHex,
    purple | _ColorHex,
  },

  PaletteConfig = {
    brand | BrandColors,
    semantic | SemanticColors,
    retro | RetroColors,
  },
}
