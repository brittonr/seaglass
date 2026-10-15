# Contract for dimensions.ncl config structure.

let Common = import "common.ncl" in

{
  _PositiveNumber = Common.PositiveNumber,
  _CssLength = Common.CssLength,

  _Percentage = fun label value =>
    if std.is_number value && value >= 0 && value <= 100 then
      value
    else
      std.contract.blame_with_message "expected percentage between 0 and 100" label,

  _PanelDimensionsContract = {
    min_width_pct | _Percentage,
    max_width_pct | _Percentage,
    default_left_width | _Percentage,
    default_right_width | _Percentage,
    default_bottom_height | _Percentage,
  },

  PanelDimensions = fun label value =>
    let typed = value | _PanelDimensionsContract in
    if typed.min_width_pct <= typed.default_left_width
      && typed.default_left_width <= typed.max_width_pct
      && typed.min_width_pct <= typed.default_right_width
      && typed.default_right_width <= typed.max_width_pct then
      typed
    else
      std.contract.blame_with_message "panel defaults must be between min_width_pct and max_width_pct" label,

  _ZLayerDimensionsContract = {
    dropdown | _PositiveNumber,
    modal_backdrop | _PositiveNumber,
    modal | _PositiveNumber,
    tooltip | _PositiveNumber,
    toast | _PositiveNumber,
  },

  ZLayerDimensions = fun label value =>
    let typed = value | _ZLayerDimensionsContract in
    if typed.dropdown < typed.modal_backdrop
      && typed.modal_backdrop < typed.modal
      && typed.modal < typed.tooltip
      && typed.tooltip < typed.toast then
      typed
    else
      std.contract.blame_with_message "z layers must increase dropdown < modal_backdrop < modal < tooltip < toast" label,

  VirtualTableDimensions = {
    row_height | _PositiveNumber,
    buffer_rows | _PositiveNumber,
  },

  ResizeDimensions = {
    gutter_size | _PositiveNumber,
    min_drag_drop_y | _PositiveNumber,
  },

  ModalDimensions = {
    small_width | _CssLength,
    medium_width | _CssLength,
    large_width | _CssLength,
    min_height | _CssLength,
    max_height | _CssLength,
  },

  SidebarDimensions = {
    width | _CssLength,
    collapsed_width | _CssLength,
    min_width | _CssLength,
    max_width | _CssLength,
  },

  HeaderDimensions = {
    height | _CssLength,
    footer_height | _CssLength,
    toolbar_height | _CssLength,
  },

  ComponentDimensions = {
    button_height | _CssLength,
    input_height | _CssLength,
    dropdown_max_height | _CssLength,
    toast_width | _CssLength,
    tooltip_max_width | _CssLength,
  },

  GridDimensions = {
    header_height | _CssLength,
    cell_padding | _CssLength,
    min_column_width | _CssLength,
    max_column_width | _CssLength,
  },

  ScrollbarDimensions = {
    width | _CssLength,
    thumb_min_height | _CssLength,
  },

  DropdownDefaultDimensions = {
    max_height | _CssLength,
    max_height_value | _PositiveNumber,
  },

  IconDimensions = {
    large | _PositiveNumber,
    xlarge | _PositiveNumber,
  },

  ColorSwatchDimensions = {
    width | _PositiveNumber,
    height | _PositiveNumber,
  },

  IndicatorDimensions = {
    size | _PositiveNumber,
  },

  ContextMenuDimensions = {
    min_width | _PositiveNumber,
  },

  PanelContentDimensions = {
    max_height | _PositiveNumber,
  },

  ErrorListDimensions = {
    max_height | _PositiveNumber,
  },

  TextareaDimensions = {
    min_height | _PositiveNumber,
    medium_height | _PositiveNumber,
  },

  DebugPanelDimensions = {
    max_width | _PositiveNumber,
  },

  PanelHeaderDimensions = {
    height | _PositiveNumber,
  },

  ResizeGutterVisualDimensions = {
    size | _PositiveNumber,
    half_size | _PositiveNumber,
  },

  DragGhostDimensions = {
    width | _PositiveNumber,
    height | _PositiveNumber,
  },

  PreviewDimensions = {
    max_height | _PositiveNumber,
  },

  DimensionsConfig = {
    virtual_table | VirtualTableDimensions,
    resize | ResizeDimensions,
    panel | PanelDimensions,
    modal | ModalDimensions,
    sidebar | SidebarDimensions,
    header | HeaderDimensions,
    component | ComponentDimensions,
    grid | GridDimensions,
    scrollbar | ScrollbarDimensions,
    z_layers | ZLayerDimensions,
    dropdown_default | DropdownDefaultDimensions,
    icon | IconDimensions,
    color_swatch | ColorSwatchDimensions,
    indicator | IndicatorDimensions,
    context_menu | ContextMenuDimensions,
    panel_content | PanelContentDimensions,
    error_list | ErrorListDimensions,
    textarea | TextareaDimensions,
    debug_panel | DebugPanelDimensions,
    panel_header | PanelHeaderDimensions,
    resize_gutter_visual | ResizeGutterVisualDimensions,
    drag_ghost | DragGhostDimensions,
    preview | PreviewDimensions,
  },
}
