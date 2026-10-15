//! Pure sort direction logic for data table column headers.
//!
//! Functional core: no platform dependencies, no framework imports.

/// Direction a column is sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    None,
    Ascending,
    Descending,
}

/// Cycle sort direction: None → Ascending → Descending → None.
pub fn next_sort_direction(current: SortDirection) -> SortDirection {
    match current {
        SortDirection::None => SortDirection::Ascending,
        SortDirection::Ascending => SortDirection::Descending,
        SortDirection::Descending => SortDirection::None,
    }
}

/// Sort indicator character for a column header.
///
/// Returns `""` for unsorted, `"▲"` for ascending, `"▼"` for descending.
pub fn sort_indicator(direction: &SortDirection) -> &'static str {
    match direction {
        SortDirection::None => "",
        SortDirection::Ascending => " ▲",
        SortDirection::Descending => " ▼",
    }
}

/// Compute the new sort state after clicking a column.
///
/// If the clicked column is already the sorted column, cycle its direction.
/// If a different column is clicked, set it to Ascending.
///
/// Returns `None` when cycling back to unsorted.
pub fn compute_sort_click(
    current: Option<(u64, SortDirection)>,
    clicked_col: u64,
) -> Option<(u64, SortDirection)> {
    match current {
        Some((col, dir)) if col == clicked_col => {
            let next = next_sort_direction(dir);
            if next == SortDirection::None {
                None
            } else {
                Some((col, next))
            }
        }
        _ => Some((clicked_col, SortDirection::Ascending)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_none_to_asc() {
        assert_eq!(
            next_sort_direction(SortDirection::None),
            SortDirection::Ascending
        );
    }

    #[test]
    fn cycle_asc_to_desc() {
        assert_eq!(
            next_sort_direction(SortDirection::Ascending),
            SortDirection::Descending
        );
    }

    #[test]
    fn cycle_desc_to_none() {
        assert_eq!(
            next_sort_direction(SortDirection::Descending),
            SortDirection::None
        );
    }

    #[test]
    fn indicator_none() {
        assert_eq!(sort_indicator(&SortDirection::None), "");
    }

    #[test]
    fn indicator_asc() {
        assert_eq!(sort_indicator(&SortDirection::Ascending), " ▲");
    }

    #[test]
    fn indicator_desc() {
        assert_eq!(sort_indicator(&SortDirection::Descending), " ▼");
    }

    #[test]
    fn click_unsorted_column_sets_asc() {
        let result = compute_sort_click(None, 3);
        assert_eq!(result, Some((3, SortDirection::Ascending)));
    }

    #[test]
    fn click_same_column_cycles() {
        let state = Some((2, SortDirection::Ascending));
        let result = compute_sort_click(state, 2);
        assert_eq!(result, Some((2, SortDirection::Descending)));
    }

    #[test]
    fn click_same_column_desc_clears() {
        let state = Some((2, SortDirection::Descending));
        let result = compute_sort_click(state, 2);
        assert_eq!(result, None);
    }

    #[test]
    fn click_different_column_resets_to_asc() {
        let state = Some((1, SortDirection::Descending));
        let result = compute_sort_click(state, 5);
        assert_eq!(result, Some((5, SortDirection::Ascending)));
    }
}
