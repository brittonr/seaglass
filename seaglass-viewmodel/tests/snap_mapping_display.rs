#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_debug_snapshot;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::Transformation;
use seaglass_viewmodel::display::mapping_display::*;
use std::collections::HashSet;

struct TransformationSpec<'a> {
    type_name: TransformationType,
    column: &'a str,
    description: &'a str,
}

fn default_transformation(spec: TransformationSpec<'_>) -> Transformation {
    Transformation {
        type_name: spec.type_name,
        column: spec.column.to_string(),
        description: spec.description.to_string(),
        enabled: false,
        index: 0,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: seaglass_types::pipeline::OutputMode::Replace,
    }
}

fn make_transformations() -> Vec<Transformation> {
    vec![
        default_transformation(TransformationSpec {
            type_name: TransformationType::Trim,
            column: "name",
            description: "Trim whitespace",
        }),
        default_transformation(TransformationSpec {
            type_name: TransformationType::ValueMap,
            column: "status",
            description: "Map status codes",
        }),
        default_transformation(TransformationSpec {
            type_name: TransformationType::UpperCase,
            column: "code",
            description: "Uppercase codes",
        }),
        default_transformation(TransformationSpec {
            type_name: TransformationType::ValueMapExpr,
            column: "category",
            description: "Expression-based mapping",
        }),
    ]
}

// ---------- filter_mapping_transformations ----------

#[test]
fn filter_mapping_only() {
    let transforms = make_transformations();
    let result = filter_mapping_transformations(&transforms);
    let indices: Vec<_> = result.iter().map(|(idx, _)| *idx).collect();
    let names: Vec<_> = result.iter().map(|(_, t)| t.column.as_str()).collect();
    assert_debug_snapshot!("mapping_indices", indices);
    assert_debug_snapshot!("mapping_columns", names);
}

// ---------- select_mapping_transformations ----------

#[test]
fn select_all_when_empty_selection() {
    let transforms = make_transformations();
    let mappings = filter_mapping_transformations(&transforms);
    let selected = HashSet::new(); // empty = select all
    let result = select_mapping_transformations(&mappings, &selected);
    let indices: Vec<_> = result.iter().map(|(idx, _)| *idx).collect();
    assert_debug_snapshot!(indices);
}

#[test]
fn select_specific_indices() {
    let transforms = make_transformations();
    let mappings = filter_mapping_transformations(&transforms);
    let mut selected = HashSet::new();
    selected.insert(1); // Only the ValueMap at index 1
    let result = select_mapping_transformations(&mappings, &selected);
    let columns: Vec<_> = result.iter().map(|(_, t)| t.column.as_str()).collect();
    assert_debug_snapshot!(columns);
}

// ==========================================================================
// Canvas layout tests
// ==========================================================================

fn source_cols() -> Vec<String> {
    vec!["id".into(), "name".into(), "status".into()]
}

fn target_cols() -> Vec<String> {
    vec![
        "ID".into(),
        "full_name".into(),
        "status".into(),
        "extra".into(),
    ]
}

#[test]
fn canvas_layout_positions() {
    let mappings = vec![("id".into(), "ID".into())];
    let layout = compute_canvas_layout(&source_cols(), &target_cols(), &mappings, 32.0);
    assert_debug_snapshot!("canvas_source_positions", layout.source_positions);
    assert_debug_snapshot!("canvas_target_positions", layout.target_positions);
    assert_debug_snapshot!(
        "canvas_dimensions",
        (layout.canvas_width, layout.canvas_height)
    );
}

#[test]
fn canvas_layout_mapped_flags() {
    let mappings = vec![
        ("id".into(), "ID".into()),
        ("status".into(), "status".into()),
    ];
    let layout = compute_canvas_layout(&source_cols(), &target_cols(), &mappings, 32.0);
    let src_mapped: Vec<_> = layout
        .source_positions
        .iter()
        .map(|f| (&f.name, f.is_mapped))
        .collect();
    let tgt_mapped: Vec<_> = layout
        .target_positions
        .iter()
        .map(|f| (&f.name, f.is_mapped))
        .collect();
    assert_debug_snapshot!("mapped_sources", src_mapped);
    assert_debug_snapshot!("mapped_targets", tgt_mapped);
}

#[test]
fn canvas_layout_empty_columns() {
    let layout = compute_canvas_layout(&[], &[], &[], 32.0);
    assert!(layout.source_positions.is_empty());
    assert!(layout.target_positions.is_empty());
}

// ---------- connection lines ----------

#[test]
fn connection_lines_basic() {
    let mappings = vec![
        ("id".into(), "ID".into()),
        ("status".into(), "status".into()),
    ];
    let layout = compute_canvas_layout(&source_cols(), &target_cols(), &mappings, 32.0);
    let lines = compute_connection_lines(&layout, &mappings);
    assert_debug_snapshot!("connection_lines", lines);
}

#[test]
fn connection_lines_missing_column_skipped() {
    let mappings = vec![("nonexistent".into(), "ID".into())];
    let layout = compute_canvas_layout(&source_cols(), &target_cols(), &mappings, 32.0);
    let lines = compute_connection_lines(&layout, &mappings);
    assert!(
        lines.is_empty(),
        "Mapping with unknown source should be skipped"
    );
}

// ---------- auto_match_columns ----------

#[test]
fn auto_match_case_insensitive() {
    let matches = auto_match_columns(&source_cols(), &target_cols(), &[]);
    // "id" matches "ID" (case-insensitive), "status" matches "status"
    assert_debug_snapshot!("auto_matches", matches);
}

#[test]
fn auto_match_skips_existing() {
    let existing = vec![("status".into(), "status".into())];
    let matches = auto_match_columns(&source_cols(), &target_cols(), &existing);
    // "status" already mapped, so only "id" → "ID" should match
    assert_debug_snapshot!("auto_matches_with_existing", matches);
}

#[test]
fn auto_match_empty() {
    let matches = auto_match_columns(&[], &[], &[]);
    assert!(matches.is_empty());
}

// ---------- mapping_coverage ----------

#[test]
fn coverage_formatting() {
    assert_eq!(
        mapping_coverage(MappingCoverageCounts {
            source_count: 3,
            target_count: 4,
            mapping_count: 2,
        }),
        "2/4 fields mapped"
    );
    assert_eq!(
        mapping_coverage(MappingCoverageCounts {
            source_count: 5,
            target_count: 3,
            mapping_count: 0,
        }),
        "0/5 fields mapped"
    );
    assert_eq!(
        mapping_coverage(MappingCoverageCounts {
            source_count: 0,
            target_count: 0,
            mapping_count: 0,
        }),
        "0/0 fields mapped"
    );
}
