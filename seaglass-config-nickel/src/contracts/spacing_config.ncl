# Contract for spacing.ncl config structure.

let
  PositiveNumber = fun label value =>
    if std.is_number value && value > 0 then
      value
    else
      std.contract.blame_with_message "expected a positive number" label,

  CssLengthList = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9]+(\\.[0-9]+)?(px|rem|em|%|vh|vw)( [0-9]+(\\.[0-9]+)?(px|rem|em|%|vh|vw))*$" value then
      value
    else
      std.contract.blame_with_message "expected one or more CSS lengths" label,
in

{
  SpacingValues = {
    xs | PositiveNumber,
    sm | PositiveNumber,
    sm_md | PositiveNumber,
    md | PositiveNumber,
    lg | PositiveNumber,
    xl | PositiveNumber,
    xl2 | PositiveNumber,
    xl3 | PositiveNumber,
    xl4 | PositiveNumber,
  },

  PaddingValues = {
    button | CssLengthList,
    input | CssLengthList,
  },

  RadiusValues = {
    xs | PositiveNumber,
    sm | PositiveNumber,
    md | PositiveNumber,
    lg | PositiveNumber,
    xl | PositiveNumber,
  },

  ZIndexValues = {
    dropdown | PositiveNumber,
    overlay | PositiveNumber,
    modal | PositiveNumber,
    tooltip | PositiveNumber,
  },

  FontSizeValues = {
    xs | PositiveNumber,
    sm | PositiveNumber,
    sm_lg | PositiveNumber,
    sm_md | PositiveNumber,
    md_sm | PositiveNumber,
    md | PositiveNumber,
    lg | PositiveNumber,
    xl | PositiveNumber,
    xl2 | PositiveNumber,
    xl3 | PositiveNumber,
  },

  SpacingConfig = {
    spacing | SpacingValues,
    padding | PaddingValues,
    radius | RadiusValues,
    z_index | ZIndexValues,
    font_size | FontSizeValues,
  },
}
