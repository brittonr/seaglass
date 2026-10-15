//! Pure display helpers for the visual mapping canvas.

const COVERAGE_UNAVAILABLE: &str = "Coverage unavailable";

pub(super) fn coverage_text(
    src_cols: &[String],
    tgt_cols: &[String],
    current_mappings: &[(String, String)],
) -> String {
    debug_assert!(src_cols
        .iter()
        .all(|column| column.len() <= column.capacity()));
    debug_assert!(tgt_cols
        .iter()
        .all(|column| column.len() <= column.capacity()));
    debug_assert!(current_mappings
        .iter()
        .all(|(source, target)| source.len() <= source.capacity()
            && target.len() <= target.capacity()));

    let Ok(source_count) = u64::try_from(src_cols.len()) else {
        tracing::error!("Source column count does not fit in u64");
        return COVERAGE_UNAVAILABLE.to_string();
    };
    let Ok(target_count) = u64::try_from(tgt_cols.len()) else {
        tracing::error!("Target column count does not fit in u64");
        return COVERAGE_UNAVAILABLE.to_string();
    };
    let Ok(mapping_count) = u64::try_from(current_mappings.len()) else {
        tracing::error!("Mapping count does not fit in u64");
        return COVERAGE_UNAVAILABLE.to_string();
    };

    seaglass_viewmodel::display::mapping_display::mapping_coverage(
        seaglass_viewmodel::display::mapping_display::MappingCoverageCounts {
            source_count,
            target_count,
            mapping_count,
        },
    )
}
