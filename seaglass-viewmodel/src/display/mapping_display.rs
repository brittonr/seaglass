//! Pure display logic for mapping import/export and visual canvas layout.
//!
//! Functional core: filtering, selection, layout computation, and SVG path
//! generation for the visual mapping editor. No I/O or platform dependencies.

use crate::numeric_casts::usize_to_u64;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::Transformation;
use std::collections::HashSet;

/// Filter transformations to only include value-mapping types.
/// Returns (index, transformation) pairs for mapping transformations.
/// Pure function: no I/O.
pub fn filter_mapping_transformations(
    transformations: &[Transformation],
) -> Vec<(u64, Transformation)> {
    transformations
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.type_name == TransformationType::ValueMap
                || t.type_name == TransformationType::ValueMapExpr
        })
        .map(|(idx, t)| (usize_to_u64(idx, "mapping transformation index"), t.clone()))
        .collect()
}

/// Filter mapping transformations by selection set.
/// Returns only the transformations whose indices are in the selected set.
/// Pure function: no I/O.
pub fn select_mapping_transformations(
    mapping_transforms: &[(u64, Transformation)],
    selected: &HashSet<u64>,
) -> Vec<(u64, Transformation)> {
    if selected.is_empty() {
        return mapping_transforms.to_vec();
    }
    mapping_transforms
        .iter()
        .filter(|(idx, _)| selected.contains(idx))
        .cloned()
        .collect()
}

// =============================================================================
// Visual mapping canvas layout
// =============================================================================

/// Maximum number of source or target columns the canvas will display.
/// Tiger Style: fixed upper bound to prevent unbounded computation.
const MAX_CANVAS_COLUMNS: usize = 200;

/// Default row height in pixels for field items in the canvas.
const DEFAULT_ROW_HEIGHT: f64 = 32.0;

/// Vertical padding above the first field in each column.
const COLUMN_TOP_PADDING: f64 = 8.0;

/// Position of a single field in the mapping canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldPosition {
    pub name: String,
    pub y: f64,
    pub is_mapped: bool,
}

/// Layout of the two-column mapping canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct MappingCanvasLayout {
    pub source_positions: Vec<FieldPosition>,
    pub target_positions: Vec<FieldPosition>,
    pub canvas_width: f64,
    pub canvas_height: f64,
}

/// A single connection line between source and target fields.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectionLine {
    pub source: String,
    pub target: String,
    /// SVG `<path>` `d` attribute — cubic bezier.
    pub path_data: String,
}

/// Compute vertical positions for source and target fields.
///
/// Source fields sit at x=0 (left column), target at x=canvas_width (right).
/// Each field is spaced `row_height` pixels apart vertically.
/// Pure function: no I/O.
pub fn compute_canvas_layout(
    source_cols: &[String],
    target_cols: &[String],
    mappings: &[(String, String)],
    row_height: f64,
) -> MappingCanvasLayout {
    debug_assert!(row_height.is_finite());
    debug_assert!(!row_height.is_nan());

    let row_h = if row_height <= 0.0 {
        DEFAULT_ROW_HEIGHT
    } else {
        row_height
    };

    let src_count = source_cols.len().min(MAX_CANVAS_COLUMNS);
    let tgt_count = target_cols.len().min(MAX_CANVAS_COLUMNS);

    let mapped_sources: HashSet<&str> = mappings.iter().map(|(s, _)| s.as_str()).collect();
    let mapped_targets: HashSet<&str> = mappings.iter().map(|(_, t)| t.as_str()).collect();

    let source_positions: Vec<FieldPosition> = source_cols[..src_count]
        .iter()
        .enumerate()
        .map(|(i, name)| FieldPosition {
            name: name.clone(),
            y: COLUMN_TOP_PADDING + (i as f64) * row_h,
            is_mapped: mapped_sources.contains(name.as_str()),
        })
        .collect();

    let target_positions: Vec<FieldPosition> = target_cols[..tgt_count]
        .iter()
        .enumerate()
        .map(|(i, name)| FieldPosition {
            name: name.clone(),
            y: COLUMN_TOP_PADDING + (i as f64) * row_h,
            is_mapped: mapped_targets.contains(name.as_str()),
        })
        .collect();

    let max_rows = src_count.max(tgt_count);
    let canvas_height = COLUMN_TOP_PADDING + (max_rows as f64) * row_h + COLUMN_TOP_PADDING;
    // Canvas width is a layout constant — the component decides the actual
    // pixel width; the SVG paths use this to position right-side endpoints.
    let canvas_width = 400.0;

    MappingCanvasLayout {
        source_positions,
        target_positions,
        canvas_width,
        canvas_height,
    }
}

/// Generate SVG cubic bezier paths for each mapping connection.
///
/// Source endpoints sit at the right edge of the left column (x ≈ column_width),
/// target endpoints at the left edge of the right column (x ≈ canvas_width - column_width).
/// The control points push outward horizontally to create smooth S-curves.
/// Pure function: no I/O.
pub fn compute_connection_lines(
    layout: &MappingCanvasLayout,
    mappings: &[(String, String)],
) -> Vec<ConnectionLine> {
    debug_assert!(layout.canvas_width.is_finite());
    debug_assert!(layout.canvas_height.is_finite());

    // Port x-positions — source on the right edge of left column,
    // target on the left edge of right column.
    let src_x = layout.canvas_width * 0.3;
    let tgt_x = layout.canvas_width * 0.7;
    let dx = (tgt_x - src_x) * 0.4;
    // Center the y position on the row (half of row_height).
    let row_center = DEFAULT_ROW_HEIGHT / 2.0;

    mappings
        .iter()
        .filter_map(|(src_name, tgt_name)| {
            let src_pos = layout
                .source_positions
                .iter()
                .find(|f| f.name == *src_name)?;
            let tgt_pos = layout
                .target_positions
                .iter()
                .find(|f| f.name == *tgt_name)?;

            let sy = src_pos.y + row_center;
            let ey = tgt_pos.y + row_center;

            let cp1x = src_x + dx;
            let cp2x = tgt_x - dx;

            let path_data = format!("M {src_x},{sy} C {cp1x},{sy} {cp2x},{ey} {tgt_x},{ey}");

            Some(ConnectionLine {
                source: src_name.clone(),
                target: tgt_name.clone(),
                path_data,
            })
        })
        .collect()
}

/// Match source and target columns by case-insensitive exact name.
///
/// Only suggests matches for columns not already in `existing_mappings`.
/// Returns new (source, target) pairs to add. Pure function: no I/O.
pub fn auto_match_columns(
    source_cols: &[String],
    target_cols: &[String],
    existing_mappings: &[(String, String)],
) -> Vec<(String, String)> {
    let already_mapped_src: HashSet<&str> =
        existing_mappings.iter().map(|(s, _)| s.as_str()).collect();
    let already_mapped_tgt: HashSet<&str> =
        existing_mappings.iter().map(|(_, t)| t.as_str()).collect();

    // Build lowercase→original index for targets
    let target_lower: Vec<(String, &String)> =
        target_cols.iter().map(|t| (t.to_lowercase(), t)).collect();

    source_cols
        .iter()
        .filter(|s| !already_mapped_src.contains(s.as_str()))
        .filter_map(|src| {
            let src_lower = src.to_lowercase();
            target_lower
                .iter()
                .find(|(tl, orig)| *tl == src_lower && !already_mapped_tgt.contains(orig.as_str()))
                .map(|(_, tgt)| (src.clone(), (*tgt).clone()))
        })
        .collect()
}

/// Counts used to format mapping coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappingCoverageCounts {
    pub source_count: u64,
    pub target_count: u64,
    pub mapping_count: u64,
}

/// Format mapping coverage as "X/Y fields mapped".
///
/// `total` = max(source_count, target_count) so the denominator reflects
/// whichever side has more columns. Pure function: no I/O.
pub fn mapping_coverage(counts: MappingCoverageCounts) -> String {
    let total = counts.source_count.max(counts.target_count);
    format!("{}/{} fields mapped", counts.mapping_count, total)
}
