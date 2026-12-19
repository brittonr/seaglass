//! Bidirectional chart brush <-> table selection cross-filtering and brush-to-Filter promotion.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_map<K, V>() -> std::collections::BTreeMap<K, V> {
    std::collections::BTreeMap::new()
}

/// Hard cap on active cross-filter brushes tracked simultaneously.
const MAX_ACTIVE_BRUSHES: usize = 32;
/// Hard cap on selected table row indices tracked for bidirectional highlight.
const MAX_SELECTED_TABLE_ROWS: usize = 10_000;

/// Bidirectional chart brush <-> table selection state with Filter node promotion history.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct StudioChartCrossFilterState {
    #[serde(default = "default_empty_map")]
    pub active_brushes:
        std::collections::BTreeMap<String, seaglass_kernel::chart::ChartBrushSelection>,
    #[serde(default = "default_empty_vec")]
    pub selected_table_rows: Vec<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub selected_table_column: Option<String>,
    #[serde(default = "default_empty_vec")]
    pub promoted_filters: Vec<seaglass_kernel::chart::BrushFilterPromotion>,
}

impl StudioChartCrossFilterState {
    /// Create an empty cross-filter state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply or replace a brush selection for `chart_id`, validating its predicate contract.
    pub fn set_chart_brush(
        &mut self,
        chart_id: String,
        brush: seaglass_kernel::chart::ChartBrushSelection,
    ) -> Result<(), String> {
        let trimmed_id = chart_id.trim();
        if trimmed_id.is_empty() || trimmed_id.chars().any(char::is_control) {
            return Err("chart_id must be non-empty printable text".to_string());
        }
        let _ = seaglass_kernel::chart::promote_brush_to_filter(&brush)?;
        let is_existing = self.active_brushes.contains_key(trimmed_id);
        if !is_existing && self.active_brushes.len() >= MAX_ACTIVE_BRUSHES {
            return Err(format!(
                "cannot track more than {MAX_ACTIVE_BRUSHES} concurrent chart brushes"
            ));
        }
        self.active_brushes.insert(trimmed_id.to_string(), brush);
        debug_assert!(self.active_brushes.len() <= MAX_ACTIVE_BRUSHES);
        debug_assert!(self.active_brushes.contains_key(trimmed_id));
        Ok(())
    }

    /// Clear a single chart's brush selection.
    pub fn clear_chart_brush(&mut self, chart_id: &str) -> bool {
        self.active_brushes.remove(chart_id).is_some()
    }

    /// Clear all active chart brushes.
    pub fn clear_all_brushes(&mut self) {
        self.active_brushes.clear();
        debug_assert_eq!(self.active_brushes.len(), 0);
    }

    /// Update table row selection for reverse table -> chart highlighting.
    pub fn set_table_selection(&mut self, rows: Vec<u64>, column: Option<String>) {
        let mut bounded: Vec<u64> = rows.into_iter().take(MAX_SELECTED_TABLE_ROWS).collect();
        bounded.sort_unstable();
        bounded.dedup();
        self.selected_table_rows = bounded;
        self.selected_table_column = column
            .map(|col| col.trim().to_string())
            .filter(|col| !col.is_empty());
        debug_assert!(self.selected_table_rows.len() <= MAX_SELECTED_TABLE_ROWS);
    }

    /// Return true iff a stringified table row matches ALL currently active chart brushes.
    pub fn row_matches_active_brushes(
        &self,
        row: &std::collections::BTreeMap<String, String>,
    ) -> bool {
        for brush in self.active_brushes.values() {
            if !row_matches_single_brush(row, brush) {
                return false;
            }
        }
        true
    }

    /// Return the 0-based indices of rows that match all active chart brushes.
    pub fn filter_row_indices(
        &self,
        rows: &[std::collections::BTreeMap<String, String>],
    ) -> Vec<u64> {
        let mut matched = Vec::with_capacity(rows.len());
        for (idx, row) in rows.iter().enumerate() {
            if self.row_matches_active_brushes(row) {
                matched.push(count_u64(idx));
            }
        }
        debug_assert!(matched.len() <= rows.len());
        matched
    }

    /// Promote an active chart brush into a typed SQL/Nickel `Filter` node and record it
    /// in `promoted_filters` (supporting Undo via [`Self::undo_last_promotion`]).
    pub fn promote_chart_brush(
        &mut self,
        chart_id: &str,
    ) -> Result<seaglass_kernel::chart::BrushFilterPromotion, String> {
        let brush = self
            .active_brushes
            .get(chart_id)
            .ok_or_else(|| format!("no active brush for chart '{chart_id}'"))?;
        let promotion = seaglass_kernel::chart::promote_brush_to_filter(brush)?;
        self.promoted_filters.push(promotion.clone());
        debug_assert_ne!(self.promoted_filters.len(), 0);
        Ok(promotion)
    }

    /// Undo the most recent brush-to-Filter promotion.
    pub fn undo_last_promotion(&mut self) -> Option<seaglass_kernel::chart::BrushFilterPromotion> {
        self.promoted_filters.pop()
    }
}

pub(crate) fn count_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

fn row_matches_single_brush(
    row: &std::collections::BTreeMap<String, String>,
    brush: &seaglass_kernel::chart::ChartBrushSelection,
) -> bool {
    debug_assert_ne!(brush.column, "");
    let Some(raw_val) = row.get(&brush.column) else {
        return false;
    };
    let has_numeric_bound = brush.min_value.is_some() || brush.max_value.is_some();
    if has_numeric_bound {
        let Ok(parsed) = raw_val.trim().parse::<f64>() else {
            return false;
        };
        if !seaglass_kernel::chart::matches_brush_numeric(brush, parsed) {
            return false;
        }
    }
    if !brush.categories.is_empty()
        && !seaglass_kernel::chart::matches_brush_category(brush, raw_val)
    {
        return false;
    }
    debug_assert!(row.contains_key(&brush.column));
    true
}
