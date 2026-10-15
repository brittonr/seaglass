pub(super) fn enter_selection(filtered: &[String], search: &str) -> Option<String> {
    if filtered.is_empty() {
        return None;
    }

    if filtered.iter().any(|name| name == search) {
        return Some(search.to_string());
    }

    if filtered.len() == 1 {
        return filtered.first().cloned();
    }

    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn enter_selection_accepts_exact_match() {
        let filtered = vec!["alpha".to_string(), "beta".to_string()];

        assert_eq!(
            super::enter_selection(&filtered, "beta"),
            Some("beta".to_string()),
        );
    }

    #[test]
    fn enter_selection_accepts_single_match() {
        let filtered = vec!["alpha".to_string()];

        assert_eq!(
            super::enter_selection(&filtered, "al"),
            Some("alpha".to_string()),
        );
    }

    #[test]
    fn enter_selection_rejects_empty_results() {
        let filtered = Vec::new();

        assert_eq!(super::enter_selection(&filtered, "alpha"), None);
    }

    #[test]
    fn enter_selection_rejects_ambiguous_partial_match() {
        let filtered = vec!["alpha".to_string(), "alpine".to_string()];

        assert_eq!(super::enter_selection(&filtered, "al"), None);
    }
}
