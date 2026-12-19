pub(super) const PREVIEW_LIMIT: usize = 5;

pub(super) fn filter_available(available: &[String], search: &str) -> Vec<String> {
    let needle = search.to_lowercase();
    if needle.is_empty() {
        return available.to_vec();
    }

    available
        .iter()
        .filter(|name| name.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

pub(super) fn all_selected(columns: &[String]) -> std::collections::HashSet<String> {
    columns.iter().cloned().collect()
}

pub(super) fn none_selected() -> std::collections::HashSet<String> {
    std::collections::HashSet::new()
}

pub(super) fn inverted(
    current: &std::collections::HashSet<String>,
    columns: &[String],
) -> std::collections::HashSet<String> {
    columns
        .iter()
        .filter(|name| !current.contains(*name))
        .cloned()
        .collect()
}

pub(super) fn preview_text(selected: &[String]) -> String {
    if selected.len() > PREVIEW_LIMIT {
        let hidden = selected.len().saturating_sub(PREVIEW_LIMIT);
        format!(
            "{} and {} more...",
            selected[..PREVIEW_LIMIT].join(", "),
            hidden
        )
    } else {
        selected.join(", ")
    }
}

#[cfg(test)]
mod tests {
    const OVER_LIMIT_COUNT: usize = 6;

    fn sample_columns() -> Vec<String> {
        vec![
            "alpha".to_string(),
            "beta".to_string(),
            "amount".to_string(),
        ]
    }

    #[test]
    fn filter_available_matches_case_insensitively() {
        assert_eq!(
            super::filter_available(&sample_columns(), "AM"),
            vec!["amount".to_string()],
        );
    }

    #[test]
    fn filter_available_keeps_all_for_empty_search() {
        assert_eq!(
            super::filter_available(&sample_columns(), ""),
            sample_columns()
        );
    }

    #[test]
    fn inverted_selects_only_missing_columns() {
        let mut current = std::collections::HashSet::new();
        current.insert("beta".to_string());

        let inverted = super::inverted(&current, &sample_columns());

        assert!(inverted.contains("alpha"));
        assert!(inverted.contains("amount"));
        assert!(!inverted.contains("beta"));
    }

    #[test]
    fn inverted_rejects_columns_already_selected() {
        let current = super::all_selected(&sample_columns());

        assert_eq!(super::inverted(&current, &sample_columns()).len(), 0);
    }

    #[test]
    fn preview_text_shows_all_when_under_limit() {
        let selected = vec!["alpha".to_string(), "beta".to_string()];

        assert_eq!(super::preview_text(&selected), "alpha, beta");
    }

    #[test]
    fn preview_text_summarizes_when_over_limit() {
        let selected: Vec<String> = (0..OVER_LIMIT_COUNT)
            .map(|index| format!("column-{index}"))
            .collect();

        assert_eq!(
            super::preview_text(&selected),
            "column-0, column-1, column-2, column-3, column-4 and 1 more...",
        );
    }
}
