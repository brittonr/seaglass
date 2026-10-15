//! Style builders for computing CSS style strings.
//!
//! This module contains pure functions that compute CSS style strings for components.
//! All inline `style: format!(...)` computations with complex logic should be extracted here.

use seaglass_constants::{
    dimensions,
    spacing::{font_size, spacing as space},
};

/// Builds the CSS style for a floating panel at the given position and dimensions.
pub fn floating_panel_style(x: f64, y: f64, width: f64, height: f64, z_index: i32) -> String {
    format!(
        "position: fixed; left: {x}px; top: {y}px; width: {width}px; height: {height}px; z-index: {z_index};"
    )
}

/// Builds the CSS style for a resizable panel with the given width and height.
pub fn resizable_panel_style(width: f64, height: f64) -> String {
    format!(
        "position: relative; width: {width}px; height: {height}px; display: flex; flex-direction: column;"
    )
}

/// Builds the CSS custom properties for resizable layout dimensions.
pub fn resizable_layout_style(left_width: f32, right_width: f32, bottom_height: f32) -> String {
    format!(
        "--left-sidebar-width: {left_width}%; --right-sidebar-width: {right_width}%; --bottom-panel-height: {bottom_height}%;"
    )
}

/// Builds the CSS style for positioning a menu or dropdown.
pub fn menu_position_style(left: f32, top: f32) -> String {
    format!("left: {left}px; top: {top}px;")
}

/// Builds the CSS style for a zone overlay with specific positioning.
pub fn zone_overlay_style(base_style: &str, overlay_style: &str) -> String {
    format!("{base_style} {overlay_style}")
}

/// Builds the CSS style for zone content positioning with header offset.
pub fn zone_content_style(content_top: &str) -> String {
    format!(
        "position: absolute; top: {content_top}; left: 0; right: 0; bottom: 0; overflow: hidden; display: flex; flex-direction: column;"
    )
}

/// Builds the CSS style for a menu dropdown with position and z-index.
pub fn menu_dropdown_style(x: i32, y: i32) -> String {
    format!(
        "position: fixed; top: {y}px; left: {x}px; min-width: 200px; z-index: 2147483647; pointer-events: auto;"
    )
}

/// Builds the CSS style for a SQL input field.
pub fn sql_input_style(padding: &str, _border_radius: &str) -> String {
    format!(
        "width: 100%; padding: {padding}; border: 1px solid var(--color-border-primary); font-family: var(--font-mono);"
    )
}

/// Builds the CSS style for a SQL suggestion item.
pub fn sql_suggestion_item_style(padding_vertical: &str, padding_horizontal: &str) -> String {
    format!(
        "padding: {padding_vertical} {padding_horizontal}; cursor: pointer; display: flex; justify-content: space-between; align-items: center;"
    )
}

/// Builds the CSS style for a SQL suggestion type display.
pub fn sql_suggestion_type_style(font_size: &str, margin_left: &str) -> String {
    format!("font-size: {font_size}; margin-left: {margin_left};")
}

/// Builds the CSS style for a validation color swatch.
pub fn validation_color_swatch_style(
    width: &str,
    height: &str,
    background_color: &str,
    _border_radius: &str,
    margin_top: &str,
) -> String {
    format!(
        "margin-top: {margin_top}; width: {width}; height: {height}; background-color: {background_color}; border: 1px solid var(--color-border-primary);"
    )
}

/// Builds the CSS style for a validation tag with custom background color.
pub fn validation_tag_style(
    background_color: &str,
    margin_right: &str,
    padding_vertical: &str,
    padding_horizontal: &str,
    _border_radius: &str,
) -> String {
    format!(
        "display: inline-block; margin-right: {margin_right}; padding: {padding_vertical} {padding_horizontal}; background-color: {background_color}; color: var(--color-text-inverse); cursor: pointer;"
    )
}

/// Builds the CSS style for an SQL autocomplete dropdown.
pub fn sql_autocomplete_dropdown_style(
    max_height: &str,
    _border_radius: &str,
    z_index: &str,
    margin_top: &str,
) -> String {
    format!(
        "position: absolute; top: 100%; left: 0; right: 0; max-height: {max_height}; overflow-y: auto; background: var(--color-bg-primary); border: 1px solid var(--color-border-primary); z-index: {z_index}; margin-top: {margin_top};"
    )
}

/// Input for flexible docking layout menu styling.
pub struct FlexibleDockingMenuStyle<'a> {
    pub width: f32,
    pub height: f32,
    pub background: &'a str,
    pub border: &'a str,
    pub z_index: i32,
    pub gap: &'a str,
    pub padding: &'a str,
    pub font_size: &'a str,
}

/// Builds the CSS style for a flexible docking layout menu with positioning.
pub fn flexible_docking_menu_style(opts: FlexibleDockingMenuStyle<'_>) -> String {
    format!(
        "position: absolute; width: {}px; height: {}px; background: {}; border: {}; z-index: {}; display: flex; flex-direction: column; gap: {}; padding: {}; font-size: {};",
        opts.width,
        opts.height,
        opts.background,
        opts.border,
        opts.z_index,
        opts.gap,
        opts.padding,
        opts.font_size,
    )
}

/// Builds the CSS style for export configuration with display and spacing.
pub fn export_config_row_style(gap: &str, margin_top: &str) -> String {
    format!("display: flex; align-items: center; gap: {gap}; margin-top: {margin_top};")
}

/// Builds the CSS style for an export configuration label.
pub fn export_config_label_style(font_size: &str, min_width: &str) -> String {
    format!(
        "font-weight: 500; color: var(--color-text-secondary); font-size: {font_size}; min-width: {min_width};"
    )
}

/// Input for export-configuration format styling.
pub struct ExportConfigFormatStyle<'a> {
    pub display: &'a str,
    pub align_items: &'a str,
    pub gap: &'a str,
    pub padding: &'a str,
    pub background: &'a str,
    pub border: &'a str,
    pub cursor: &'a str,
}

/// Builds the CSS style for export configuration format display.
pub fn export_config_format_style(opts: ExportConfigFormatStyle<'_>) -> String {
    format!(
        "display: {}; align-items: {}; gap: {}; padding: {}; background: {}; border: {}; cursor: {};",
        opts.display,
        opts.align_items,
        opts.gap,
        opts.padding,
        opts.background,
        opts.border,
        opts.cursor,
    )
}

/// Input for export delimiter input styling.
pub struct ExportDelimiterInputStyle<'a> {
    pub padding_vertical: &'a str,
    pub padding_horizontal: &'a str,
    pub font_size: &'a str,
    pub width: &'a str,
    pub margin_left: &'a str,
}

/// Builds the CSS style for export delimiter input field.
pub fn export_delimiter_input_style(opts: ExportDelimiterInputStyle<'_>) -> String {
    format!(
        "padding: {} {}; border: var(--border-width) solid var(--color-border-secondary); font-size: {}; width: {}; text-align: center; margin-left: {};",
        opts.padding_vertical,
        opts.padding_horizontal,
        opts.font_size,
        opts.width,
        opts.margin_left,
    )
}

/// Builds the CSS style for a column select dropdown.
pub fn column_select_dropdown_style(max_height: &str) -> String {
    format!(
        "position: absolute; top: 100%; left: 0; right: 0; z-index: 1000; background: var(--color-bg-primary); border: 1px solid var(--color-border-primary); max-height: {max_height}; overflow-y: auto; margin-top: 2px;"
    )
}

// =============================================================================
// Form Style Builders
// =============================================================================

/// Standard form field label style.
pub fn form_label_style() -> String {
    format!(
        "display: block; font-size: {}; margin-bottom: {};",
        font_size::SM_MD,
        space::SM
    )
}

/// Standard form input style.
pub fn form_input_style() -> String {
    format!(
        "width: 100%; padding: {}; font-size: {};",
        space::SM_MD,
        font_size::SM_MD
    )
}

/// Form section with bottom margin.
pub fn form_section_style() -> String {
    format!("margin-bottom: {};", space::LG)
}

/// Section heading style.
pub fn section_heading_style() -> String {
    format!("margin: 0 0 {} 0; font-size: {};", space::LG, font_size::MD)
}

/// Helper text style.
pub fn helper_text_style() -> String {
    format!(
        "margin-top: {}; font-size: {};",
        space::SM,
        font_size::SM_LG
    )
}

/// Monospace textarea input style.
pub fn form_textarea_style() -> String {
    format!(
        "width: 100%; padding: {}; font-size: {}; font-family: var(--font-mono); min-height: {};",
        space::SM_MD,
        font_size::SM_MD,
        dimensions::TEXTAREA_MIN_HEIGHT
    )
}

/// Inline code/monospace snippet style.
pub fn code_snippet_style() -> String {
    format!(
        "background: var(--color-bg-secondary); padding: {} {}; font-family: var(--font-mono);",
        space::XS,
        space::SM
    )
}

/// Validation tag pill style with dynamic color.
pub fn validation_tag_pill_style(color: &str) -> String {
    format!(
        "display: inline-block; margin-right: {}; padding: {} {}; background-color: {}; color: var(--color-text-inverse); cursor: pointer;",
        space::MD,
        space::XS,
        space::SM_MD,
        color
    )
}

/// Validation form container style.
pub fn validation_form_container_style() -> String {
    format!(
        "padding: {}; background: var(--color-bg-secondary); border: 1px solid var(--color-border-primary); margin-bottom: {};",
        space::XL,
        space::XL
    )
}

/// Examples container style.
pub fn examples_container_style() -> String {
    format!(
        "margin-top: {}; padding: {}; background: var(--color-bg-secondary); border: 1px solid var(--color-border-secondary); font-size: {};",
        space::MD,
        space::MD,
        font_size::SM_LG
    )
}

/// Form row flex layout style.
pub fn form_row_style() -> String {
    format!(
        "display: flex; gap: {}; margin-bottom: {};",
        space::LG,
        space::LG
    )
}

/// Medium-height monospace textarea style for editing.
pub fn form_textarea_medium_style() -> String {
    format!("min-height: {};", dimensions::TEXTAREA_MEDIUM_HEIGHT)
}

/// Color preview swatch style with dynamic background color.
pub fn color_preview_style(color: &str) -> String {
    format!("background-color: {};", color)
}

/// Aggregation list container style with max height and scrolling.
pub fn aggregation_list_style() -> String {
    format!(
        "display: flex; flex-direction: column; gap: 8px; max-height: {}; overflow-y: auto;",
        dimensions::DROPDOWN_MAX_HEIGHT
    )
}

/// Preview container style with max height and scrolling.
pub fn preview_container_style() -> String {
    format!(
        "margin-top: 4px; max-height: {}; overflow-y: auto;",
        dimensions::PREVIEW_MAX_HEIGHT
    )
}

/// Panel content container with max height constraint.
pub fn panel_content_style() -> String {
    format!("max-height: {};", dimensions::PANEL_CONTENT_MAX_HEIGHT)
}

/// Menu bar header positioning and styling.
pub fn menu_bar_header_style() -> String {
    format!(
        "position: absolute; top: 0; left: 0; right: 0; height: {}; z-index: 1000; background: var(--color-background); border-bottom: 1px solid var(--color-border);",
        dimensions::PANEL_HEADER_HEIGHT
    )
}

/// Builds the CSS style for an aggregate validation error item with selection and color states.
pub fn aggregate_error_item_style(is_selected: bool, border_color: Option<&str>) -> String {
    let base_style = "margin-bottom: var(--space-md); padding: var(--space-md); border: 1px solid var(--color-border-primary);";
    if is_selected {
        let bg_color = "var(--color-error-bg)";
        let border_color = border_color.unwrap_or("var(--color-error)");
        format!("{base_style} background-color: {bg_color}; border-color: {border_color};")
    } else {
        base_style.to_string()
    }
}

/// Builds the CSS style for a virtual table scrollbar thumb with dynamic positioning.
pub fn scrollbar_thumb_style(thumb_height: f64, thumb_top: f64) -> String {
    format!("position: absolute; width: 100%; height: {thumb_height}px; top: {thumb_top}px; background: var(--color-border-secondary);")
}

// =============================================================================
// Validated input CSS classes
// =============================================================================

/// CSS class for standard validated input fields (text, number, date).
pub fn validated_input_class(has_error: bool) -> &'static str {
    if has_error {
        "form-input input--invalid w-full"
    } else {
        "form-input w-full"
    }
}

/// CSS class for validated textarea fields.
pub fn validated_textarea_class(has_error: bool) -> &'static str {
    if has_error {
        "form-textarea input--invalid w-full"
    } else {
        "form-textarea w-full"
    }
}

/// CSS class for validated SQL/mono input fields.
pub fn validated_sql_input_class(has_error: bool) -> &'static str {
    if has_error {
        "form-input font-mono text-sm input--invalid w-full"
    } else {
        "form-input font-mono text-sm w-full"
    }
}

/// CSS class for regex builder input (flex-1 variant).
pub fn validated_regex_input_class(has_error: bool) -> &'static str {
    if has_error {
        "form-input input--invalid flex-1"
    } else {
        "form-input flex-1"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floating_panel_contains_position() {
        let s = floating_panel_style(10.0, 20.0, 300.0, 400.0, 100);
        assert!(s.contains("left: 10px"));
        assert!(s.contains("top: 20px"));
        assert!(s.contains("width: 300px"));
        assert!(s.contains("height: 400px"));
        assert!(s.contains("z-index: 100"));
    }

    #[test]
    fn resizable_panel_dimensions() {
        let s = resizable_panel_style(200.0, 150.0);
        assert!(s.contains("200px"));
        assert!(s.contains("150px"));
    }

    #[test]
    fn resizable_layout_custom_properties() {
        let s = resizable_layout_style(25.0, 30.0, 20.0);
        assert!(s.contains("--left-sidebar-width: 25%"));
        assert!(s.contains("--right-sidebar-width: 30%"));
        assert!(s.contains("--bottom-panel-height: 20%"));
    }

    #[test]
    fn menu_position_values() {
        let s = menu_position_style(100.0, 200.0);
        assert!(s.contains("left: 100px"));
        assert!(s.contains("top: 200px"));
    }

    #[test]
    fn zone_overlay_concatenates() {
        let s = zone_overlay_style("base", "overlay");
        assert_eq!(s, "base overlay");
    }

    #[test]
    fn menu_dropdown_has_max_z_index() {
        let s = menu_dropdown_style(50, 60);
        assert!(s.contains("z-index: 2147483647"));
        assert!(s.contains("top: 60px"));
        assert!(s.contains("left: 50px"));
    }

    #[test]
    fn validated_input_class_error() {
        let cls = validated_input_class(true);
        assert!(cls.contains("invalid"));
    }

    #[test]
    fn validated_input_class_normal() {
        let cls = validated_input_class(false);
        assert!(cls.contains("form-input"));
        assert!(!cls.contains("invalid"));
    }

    #[test]
    fn validated_textarea_class_error() {
        let cls = validated_textarea_class(true);
        assert!(cls.contains("invalid"));
    }

    #[test]
    fn validated_sql_input_class_has_mono() {
        let cls = validated_sql_input_class(false);
        assert!(cls.contains("font-mono"));
    }

    #[test]
    fn aggregate_error_item_selected() {
        let s = aggregate_error_item_style(true, Some("#ff0000"));
        assert!(s.contains("background-color:"));
        assert!(s.contains("#ff0000"));
    }

    #[test]
    fn aggregate_error_item_not_selected() {
        let s = aggregate_error_item_style(false, None);
        assert!(!s.contains("background-color:"));
    }

    #[test]
    fn scrollbar_thumb_positioning() {
        let s = scrollbar_thumb_style(50.0, 100.0);
        assert!(s.contains("height: 50px"));
        assert!(s.contains("top: 100px"));
        assert!(!s.contains("border-radius"));
    }

    #[test]
    fn form_label_style_has_display() {
        let s = form_label_style();
        assert!(s.contains("display: block"));
    }

    #[test]
    fn form_input_style_full_width() {
        let s = form_input_style();
        assert!(s.contains("width: 100%"));
    }

    #[test]
    fn color_preview_has_background() {
        let s = color_preview_style("#ff0000");
        assert!(s.contains("background-color: #ff0000"));
    }

    #[test]
    fn validation_tag_pill_style_has_color() {
        let s = validation_tag_pill_style("#3498db");
        assert!(s.contains("#3498db"));
        assert!(s.contains("cursor: pointer"));
    }
}
