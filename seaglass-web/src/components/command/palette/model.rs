pub(super) fn recent_limit() -> Result<u64, String> {
    recent_limit_from_usize(seaglass_constants::ui_constants::MAX_RECENT_COMMANDS)
}

fn recent_limit_from_usize(limit: usize) -> Result<u64, String> {
    let widened = u128::try_from(limit)
        .map_err(|_| format!("Recent command limit {limit} does not fit in u128"))?;
    recent_limit_from_u128(widened)
}

fn recent_limit_from_u128(limit: u128) -> Result<u64, String> {
    u64::try_from(limit).map_err(|_| format!("Recent command limit {limit} does not fit in u64"))
}

pub(super) fn is_selected(selected_index: usize, item_index: u64) -> Result<bool, String> {
    let selected = u64::try_from(selected_index)
        .map_err(|_| format!("Selected palette index {selected_index} does not fit in u64"))?;
    Ok(selected == item_index)
}

pub(super) fn item_class(is_selected: bool, is_enabled: bool) -> &'static str {
    match (is_selected, is_enabled) {
        (true, true) => "command-palette-item selected",
        (true, false) => "command-palette-item selected disabled",
        (false, true) => "command-palette-item",
        (false, false) => "command-palette-item disabled",
    }
}

#[cfg(test)]
mod tests {
    const VALID_LIMIT: usize = 5;
    const VALID_INDEX: usize = 2;
    const OVERSIZED_LIMIT: u128 = u64::MAX as u128 + 1;

    #[test]
    fn recent_limit_from_usize_accepts_valid_limit() {
        assert_eq!(
            super::recent_limit_from_usize(VALID_LIMIT),
            Ok(VALID_LIMIT as u64),
        );
    }

    #[test]
    fn recent_limit_from_u128_rejects_oversized_limit() {
        let error =
            super::recent_limit_from_u128(OVERSIZED_LIMIT).expect_err("oversized limit must fail");

        assert!(error.contains("does not fit in u64"));
    }

    #[test]
    fn is_selected_accepts_matching_indices() {
        assert_eq!(
            super::is_selected(VALID_INDEX, VALID_INDEX as u64),
            Ok(true)
        );
    }

    #[test]
    fn is_selected_rejects_non_matching_indices() {
        assert_eq!(super::is_selected(VALID_INDEX, 1), Ok(false));
    }

    #[test]
    fn command_palette_item_class_marks_selected_enabled_items() {
        assert_eq!(
            super::item_class(true, true),
            "command-palette-item selected",
        );
    }

    #[test]
    fn command_palette_item_class_marks_disabled_items() {
        assert_eq!(
            super::item_class(false, false),
            "command-palette-item disabled",
        );
    }
}
