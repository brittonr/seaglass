//! Compatibility data table API backed by Meteorite widgets.

use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub struct TableColumn {
    pub key: String,
    pub label: String,
    pub sortable: bool,
    pub width: Option<String>,
}

#[derive(Clone, PartialEq)]
pub struct TableRow {
    pub id: String,
    pub cells: Vec<String>,
    pub selected: bool,
}

/// Closed table variants with explicit widget and CSS mappings.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableVariant {
    Default,
    Striped,
    Bordered,
    Compact,
}

#[derive(Props, Clone, PartialEq)]
pub struct DataTableProps {
    /// Column definitions
    pub columns: Vec<TableColumn>,

    /// Row data
    pub rows: Vec<TableRow>,

    /// Currently sorted column key
    #[props(default = String::new())]
    pub sort_by: String,

    /// Sort direction (true = ascending)
    #[props(default = true)]
    pub is_sort_ascending: bool,

    /// Callback when sort changes
    pub on_sort: Option<EventHandler<String>>,

    /// Callback when row is clicked
    pub on_row_click: Option<EventHandler<String>>,

    /// Table visual variant
    #[props(default = TableVariant::Default)]
    pub variant: TableVariant,

    /// Whether to show row numbers
    #[props(default = false)]
    pub has_row_numbers: bool,

    /// Additional CSS classes
    #[props(default = String::new())]
    pub class: String,

    /// Optional test ID for E2E testing
    #[props(default)]
    pub testid: Option<&'static str>,
}

#[component]
pub fn DataTable(props: DataTableProps) -> Element {
    let columns = props
        .columns
        .into_iter()
        .map(table_column_to_meteorite)
        .collect();
    let rows = props.rows.into_iter().map(table_row_to_meteorite).collect();
    let variant = table_variant_to_meteorite(props.variant);

    rsx! {
        met_widgets::data_table::DataTable {
            columns,
            rows,
            sort_by: props.sort_by,
            sort_ascending: props.is_sort_ascending,
            on_sort: props.on_sort,
            on_row_click: props.on_row_click,
            variant,
            row_numbers: props.has_row_numbers,
            class: props.class,
            testid: props.testid,
            classes: data_table_legacy_classes(),
        }
    }
}

fn table_column_to_meteorite(column: TableColumn) -> met_widgets::data_table::TableColumn {
    met_widgets::data_table::TableColumn {
        key: column.key,
        label: column.label,
        sortable: column.sortable,
        width: column.width,
        header: None,
        class: String::new(),
    }
}

fn table_row_to_meteorite(row: TableRow) -> met_widgets::data_table::TableRow {
    met_widgets::data_table::TableRow {
        id: row.id,
        cells: row
            .cells
            .into_iter()
            .map(met_widgets::data_table::TableCell::text)
            .collect(),
        selected: row.selected,
        class: String::new(),
    }
}

const fn table_variant_to_meteorite(
    variant: TableVariant,
) -> met_widgets::data_table::TableVariant {
    match variant {
        TableVariant::Default => met_widgets::data_table::TableVariant::Default,
        TableVariant::Striped => met_widgets::data_table::TableVariant::Striped,
        TableVariant::Bordered => met_widgets::data_table::TableVariant::Bordered,
        TableVariant::Compact => met_widgets::data_table::TableVariant::Compact,
    }
}

fn data_table_legacy_classes() -> met_widgets::data_table::DataTableClasses {
    met_widgets::data_table::DataTableClasses {
        container: "table-container".to_string(),
        table: "data-table".to_string(),
        striped: "table-striped".to_string(),
        bordered: "table-bordered".to_string(),
        compact: "table-compact".to_string(),
        sortable: "sortable".to_string(),
        selected: "selected".to_string(),
        row_number_header: "row-number-header".to_string(),
        row_number: "row-number".to_string(),
        column_label: "column-label".to_string(),
        sort_indicator: "sort-indicator".to_string(),
        empty: "table-empty".to_string(),
        group: "table-group".to_string(),
        diagnostics: "table-diagnostics".to_string(),
        cell: "table-cell".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "name";
    const LABEL: &str = "Name";
    const WIDTH: &str = "12rem";

    #[test]
    fn table_column_mapping_preserves_fields() {
        let column = TableColumn {
            key: KEY.to_string(),
            label: LABEL.to_string(),
            sortable: true,
            width: Some(WIDTH.to_string()),
        };
        let mapped = table_column_to_meteorite(column);

        assert_eq!(mapped.key, KEY);
        assert_eq!(mapped.label, LABEL);
        assert!(mapped.sortable);
        assert_eq!(mapped.width, Some(WIDTH.to_string()));
    }

    #[test]
    fn table_variant_mapping_preserves_compact() {
        assert_eq!(
            table_variant_to_meteorite(TableVariant::Compact),
            met_widgets::data_table::TableVariant::Compact
        );
    }

    #[test]
    fn table_row_mapping_wraps_text_cells_and_legacy_classes() {
        let row = TableRow {
            id: "row-1".to_string(),
            cells: vec!["Alice".to_string(), "42".to_string()],
            selected: true,
        };
        let mapped = table_row_to_meteorite(row);
        assert_eq!(mapped.id, "row-1");
        assert!(mapped.selected);
        assert!(
            mapped.cells
                == vec![
                    met_widgets::data_table::TableCell::text("Alice"),
                    met_widgets::data_table::TableCell::text("42"),
                ]
        );
        let classes = data_table_legacy_classes();
        assert_eq!(classes.group, "table-group");
        assert_eq!(classes.diagnostics, "table-diagnostics");
        assert_eq!(classes.cell, "table-cell");
    }
}
