# Contract for ui_constants.ncl config structure.

let NonEmptyString = fun label value =>
  if std.is_string value && std.string.length (std.string.trim value) > 0 then
    value
  else
    std.contract.blame_with_message "expected a non-empty string" label
in
let PositiveNumber = fun label value =>
  if std.is_number value && value > 0 then
    value
  else
    std.contract.blame_with_message "expected a positive number" label
in
let FilenameLimitsContract = {
  max_part_length | PositiveNumber,
  max_length | PositiveNumber,
  min_validation_parts | PositiveNumber,
}
in
let FilenameLimitsInvariant = fun label value =>
  let typed = value | FilenameLimitsContract in
  if typed.min_validation_parts <= typed.max_part_length && typed.max_part_length <= typed.max_length then
    typed
  else
    std.contract.blame_with_message "filename limits must satisfy min_validation_parts <= max_part_length <= max_length" label
in

{
  BtnClasses = {
    primary | NonEmptyString,
    secondary | NonEmptyString,
    danger | NonEmptyString,
    success | NonEmptyString,
    icon | NonEmptyString,
  },

  ModalClasses = {
    overlay | NonEmptyString,
    content | NonEmptyString,
  },

  CardClasses = {
    base | NonEmptyString,
  },

  PanelClasses = {
    header | NonEmptyString,
    body | NonEmptyString,
  },

  TableClasses = {
    header | NonEmptyString,
    cell | NonEmptyString,
    row_hover | NonEmptyString,
  },

  StatusClasses = {
    success | NonEmptyString,
    error | NonEmptyString,
    warning | NonEmptyString,
    idle | NonEmptyString,
  },

  TextColorClasses = {
    error | NonEmptyString,
    success | NonEmptyString,
    warning | NonEmptyString,
    muted | NonEmptyString,
    primary | NonEmptyString,
  },

  MessageClasses = {
    error | NonEmptyString,
    success | NonEmptyString,
    warning | NonEmptyString,
  },

  BadgeClasses = {
    base | NonEmptyString,
    primary | NonEmptyString,
    success | NonEmptyString,
    warning | NonEmptyString,
    error | NonEmptyString,
  },

  FormClasses = {
    input | NonEmptyString,
    label | NonEmptyString,
    required_asterisk | NonEmptyString,
  },

  LayoutClasses = {
    container_padding | NonEmptyString,
    section_spacing | NonEmptyString,
    grid_cols_2 | NonEmptyString,
    grid_cols_3 | NonEmptyString,
  },

  TransitionClasses = {
    colors | NonEmptyString,
    all | NonEmptyString,
    opacity | NonEmptyString,
  },

  ZClasses = {
    dropdown | NonEmptyString,
    modal | NonEmptyString,
    tooltip | NonEmptyString,
    notification | NonEmptyString,
  },

  CssClasses = {
    btn | BtnClasses,
    modal | ModalClasses,
    card | CardClasses,
    panel | PanelClasses,
    table | TableClasses,
    status | StatusClasses,
    text_color | TextColorClasses,
    message | MessageClasses,
    badge | BadgeClasses,
    form | FormClasses,
    layout | LayoutClasses,
    transition | TransitionClasses,
    z | ZClasses,
  },

  UiText = {
    loading | NonEmptyString,
    saving | NonEmptyString,
    processing | NonEmptyString,
    no_data | NonEmptyString,
    required_field | NonEmptyString,
    cancel | NonEmptyString,
    save | NonEmptyString,
    delete | NonEmptyString,
    confirm | NonEmptyString,
    close | NonEmptyString,
  },

  DisplayLimits = {
    max_table_errors | PositiveNumber,
    max_recent_commands | PositiveNumber,
    max_row_errors_displayed | PositiveNumber,
    max_validation_preview | PositiveNumber,
    max_aggregate_errors_preview | PositiveNumber,
    max_warnings_preview | PositiveNumber,
    truncate_error_length | PositiveNumber,
    truncate_warning_length | PositiveNumber,
    truncate_row_key_length | PositiveNumber,
    max_group_values_compact | PositiveNumber,
    max_dependencies_tooltip | PositiveNumber,
    max_pattern_examples | PositiveNumber,
    max_patterns_display | PositiveNumber,
    max_cell_error_display | PositiveNumber,
    preview_error_rows_displayed | PositiveNumber,
  },

  FilenameLimits = FilenameLimitsInvariant,

  UiConstantsConfig = {
    css_classes | CssClasses,
    ui_text | UiText,
    display_limits | DisplayLimits,
    filename_limits | FilenameLimits,
  },
}
