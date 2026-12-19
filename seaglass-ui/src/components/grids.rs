//! Compatibility grid API backed by Meteorite layout primitives.

use dioxus::prelude::*;

const DEFAULT_GRID_GAP: &str = "";
const AUTO_GRID_COLUMNS: u32 = 12;
const ONE_GRID_COLUMN: u32 = 1;
const TWO_GRID_COLUMNS: u32 = 2;
const THREE_GRID_COLUMNS: u32 = 3;
const FOUR_GRID_COLUMNS: u32 = 4;

/// Closed grid column choices mapped to layout and CSS classes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridColumns {
    One,
    Two,
    Three,
    Four,
    Auto,
}

/// Closed grid gap choices mapped to layout and CSS classes.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSpacing {
    None,
    Small,
    Medium,
    Large,
}

#[derive(Props, Clone, PartialEq)]
pub struct GridProps {
    /// Grid content
    pub children: Element,

    /// Number of columns
    #[props(default = GridColumns::Auto)]
    pub columns: GridColumns,

    /// Spacing between items
    #[props(default = GridSpacing::Medium)]
    pub spacing: GridSpacing,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn Grid(props: GridProps) -> Element {
    let columns = grid_columns_to_count(props.columns);
    let class = grid_legacy_classes(props.columns, props.spacing, &props.class);

    rsx! {
        met_layout::Grid {
            columns,
            gap: DEFAULT_GRID_GAP.to_string(),
            class,
            testid: props.testid,
            {props.children}
        }
    }
}

const fn grid_columns_to_count(columns: GridColumns) -> u32 {
    match columns {
        GridColumns::One => ONE_GRID_COLUMN,
        GridColumns::Two => TWO_GRID_COLUMNS,
        GridColumns::Three => THREE_GRID_COLUMNS,
        GridColumns::Four => FOUR_GRID_COLUMNS,
        GridColumns::Auto => AUTO_GRID_COLUMNS,
    }
}

fn grid_legacy_classes(columns: GridColumns, spacing: GridSpacing, extra_class: &str) -> String {
    join_classes(&[
        "grid",
        grid_columns_class(columns),
        grid_spacing_class(spacing),
        extra_class,
    ])
}

const fn grid_columns_class(columns: GridColumns) -> &'static str {
    match columns {
        GridColumns::One => "grid-cols-1",
        GridColumns::Two => "grid-cols-2",
        GridColumns::Three => "grid-cols-3",
        GridColumns::Four => "grid-cols-4",
        GridColumns::Auto => "grid-responsive",
    }
}

const fn grid_spacing_class(spacing: GridSpacing) -> &'static str {
    match spacing {
        GridSpacing::None => "",
        GridSpacing::Small => "gap-sm",
        GridSpacing::Medium => "gap-md",
        GridSpacing::Large => "gap-lg",
    }
}

fn join_classes(classes: &[&str]) -> String {
    classes
        .iter()
        .copied()
        .filter(|class| !class.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRA_CLASS: &str = "custom-grid";

    #[test]
    fn grid_columns_mapping_preserves_four_columns() {
        assert_eq!(grid_columns_to_count(GridColumns::Four), FOUR_GRID_COLUMNS);
    }

    #[test]
    fn grid_columns_mapping_uses_twelve_for_auto_responsive_grid() {
        assert_eq!(grid_columns_to_count(GridColumns::Auto), AUTO_GRID_COLUMNS);
    }

    #[test]
    fn grid_classes_include_columns_spacing_and_extra_class() {
        let classes = grid_legacy_classes(GridColumns::Two, GridSpacing::Large, EXTRA_CLASS);

        assert_eq!(classes, "grid grid-cols-2 gap-lg custom-grid");
    }

    #[test]
    fn grid_classes_omit_empty_optional_classes() {
        let classes = grid_legacy_classes(GridColumns::Auto, GridSpacing::None, "");

        assert_eq!(classes, "grid grid-responsive");
    }
}
