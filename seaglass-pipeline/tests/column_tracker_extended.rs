#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::column_tracker::ColumnTracker;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
use seaglass_types::pipeline::{InputSource, Node, Pipeline};
use std::collections::{HashMap, HashSet};

const NODE_ONE_ID: &str = "node_1";
const NODE_TWO_ID: &str = "node_2";
const UNKNOWN_NODE_ID: &str = "nonexistent";
const COLUMN_NAME: &str = "name";
const COLUMN_EMAIL: &str = "email";
const COLUMN_AGE: &str = "age";
const COLUMN_STATUS: &str = "status";
const COLUMN_ID: &str = "id";
const COLUMN_SOURCE: &str = "source_col";
const COLUMN_TARGET: &str = "target";
const COLUMN_UPPER_NAME: &str = "UPPER_NAME";
const GENERATED_UPPERCASE_COLUMN: &str = "name_UpperCase";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const TRANSFORMATION_LOWERCASE: &str = "LowerCase";
const TRANSFORMATION_TRIM: &str = "Trim";
const TRANSFORMATION_SORT: &str = "Sort";
const TRANSFORMATION_DEDUPLICATE: &str = "Deduplicate";
const TRANSFORMATION_CONCATENATE: &str = "Concatenate";
const TRACKER_CAPACITY_TARGET: usize = 100;
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const EMPTY_DESCRIPTION: &str = "";
const PARAM_BY: &str = "by";
const PARAM_DESCENDING: &str = "descending";
const PARAM_SUBSET: &str = "subset";
const PARAM_OTHER_COLUMN: &str = "other_column";
const SORT_BY_JSON: &str = r#"["age", "name"]"#;
const SORT_DESCENDING_JSON: &str = r#"[false, false]"#;
const DEDUPLICATE_SUBSET_JSON: &str = r#"["id", "email"]"#;
const WHERE_CLAUSE_AGE_STATUS: &str = "age > 18 AND status = 'active'";
const WHERE_CLAUSE_PRICE: &str = "price > 100.50";
const WHERE_CLAUSE_ACTIVE: &str = "active = true";
const WHERE_CLAUSE_EMPTY: &str = "";
const WHERE_CLAUSE_PARENTHESES: &str = "(age > 18)";
const WHERE_CLAUSE_STATUS_ACTIVE: &str = "status = 'active'";
const BOOLEAN_TRUE_LITERAL: &str = "true";
const NUMERIC_LITERAL: &str = "100.50";
const LOGICAL_AND_TOKEN: &str = "AND";
const GREATER_THAN_TOKEN: &str = ">";

fn some_or_return<'a, T>(value: Option<&'a T>, context: &str) -> Option<&'a T> {
    match value {
        Some(present) => Some(present),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn analyze_or_return(tracker: &mut ColumnTracker, pipeline: &Pipeline, context: &str) -> bool {
    let result = tracker.analyze_pipeline(pipeline);
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    result.is_ok()
}

fn simple_pipeline(nodes: Vec<Node>) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.pipeline = nodes;
    pipeline
}

fn node_with_transforms(
    node_id: &str,
    input_source: InputSource,
    transforms: Vec<Transformation>,
) -> Node {
    let mut node = Node::new(node_id, node_id);
    node.input_source = input_source;
    node.transformations = transforms;
    node
}

struct TransformArgs<'a> {
    type_name: &'a str,
    column: &'a str,
    params: Option<HashMap<String, String>>,
}

struct TransformModeArgs<'a> {
    type_name: &'a str,
    column: &'a str,
    mode: OutputMode,
}

fn transform(args: TransformArgs<'_>) -> Transformation {
    let mut transformation = Transformation::new(args.type_name, args.column, EMPTY_DESCRIPTION);
    transformation.params = args.params;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn transform_with_output_mode(args: TransformModeArgs<'_>) -> Transformation {
    let mut transformation = Transformation::new(args.type_name, args.column, EMPTY_DESCRIPTION);
    transformation.output_mode = args.mode;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn params_with_pairs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    let mut params = HashMap::with_capacity(pairs.len());
    for (key, value) in pairs {
        params.insert((*key).to_string(), (*value).to_string());
    }
    params
}

struct TrackedColumnsRequest<'a> {
    tracker: &'a ColumnTracker,
    node_id: &'a str,
    context: &'a str,
}

fn required_columns(request: TrackedColumnsRequest<'_>) -> Option<&HashSet<String>> {
    some_or_return(
        request.tracker.required_columns.get(request.node_id),
        request.context,
    )
}

fn produced_columns(request: TrackedColumnsRequest<'_>) -> Option<&HashSet<String>> {
    some_or_return(
        request.tracker.produced_columns.get(request.node_id),
        request.context,
    )
}

#[test]
fn empty_tracker_has_no_columns() {
    let tracker = ColumnTracker::new();
    assert!(tracker.required_columns.is_empty());
    assert!(tracker.produced_columns.is_empty());
    assert!(tracker.output_columns.is_empty());
}

#[test]
fn with_capacity_preallocates() {
    let cap_result = u32::try_from(TRACKER_CAPACITY_TARGET);
    assert!(cap_result.is_ok(), "capacity target should fit u32");
    let Ok(cap) = cap_result else {
        return;
    };
    let tracker = ColumnTracker::with_capacity(cap);
    assert!(tracker.required_columns.capacity() >= TRACKER_CAPACITY_TARGET);
}

#[test]
fn analyze_single_node_uppercase() {
    debug_assert!(!TRANSFORMATION_UPPERCASE.is_empty());
    debug_assert!(!COLUMN_NAME.is_empty());
    let mut tracker = ColumnTracker::new();
    let node = node_with_transforms(
        NODE_ONE_ID,
        InputSource::Original,
        vec![transform(TransformArgs {
            type_name: TRANSFORMATION_UPPERCASE,
            column: COLUMN_NAME,
            params: None,
        })],
    );
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "single-node uppercase analysis should succeed",
    ) {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "uppercase node should track required columns",
    }) else {
        return;
    };
    assert!(required.contains(COLUMN_NAME));
}

#[test]
fn analyze_disabled_transform_ignored() {
    debug_assert!(!TRANSFORMATION_UPPERCASE.is_empty());
    debug_assert!(!COLUMN_NAME.is_empty());
    let mut tracker = ColumnTracker::new();
    let mut uppercase = transform(TransformArgs {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
        params: None,
    });
    uppercase.enabled = false;
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![uppercase]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "disabled transform analysis should succeed",
    ) {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "disabled node should track required columns",
    }) else {
        return;
    };
    assert!(!required.contains(COLUMN_NAME));
}

#[test]
fn analyze_new_column_output_mode() {
    debug_assert!(!TRANSFORMATION_UPPERCASE.is_empty());
    debug_assert!(!GENERATED_UPPERCASE_COLUMN.is_empty());
    let mut tracker = ColumnTracker::new();
    let transformation = transform_with_output_mode(TransformModeArgs {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
        mode: OutputMode::NewColumn,
    });
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "new-column mode analysis should succeed",
    ) {
        return;
    }

    let Some(produced) = produced_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "new-column mode should track produced columns",
    }) else {
        return;
    };
    assert!(produced.contains(GENERATED_UPPERCASE_COLUMN));
}

#[test]
fn analyze_custom_column_output_mode() {
    debug_assert!(!TRANSFORMATION_UPPERCASE.is_empty());
    debug_assert!(!COLUMN_UPPER_NAME.is_empty());
    let mut tracker = ColumnTracker::new();
    let transformation = transform_with_output_mode(TransformModeArgs {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
        mode: OutputMode::CustomColumn(COLUMN_UPPER_NAME.to_string()),
    });
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "custom-column mode analysis should succeed",
    ) {
        return;
    }

    let Some(produced) = produced_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "custom-column mode should track produced columns",
    }) else {
        return;
    };
    assert!(produced.contains(COLUMN_UPPER_NAME));
}

#[test]
fn analyze_sort_requires_by_columns() {
    let mut tracker = ColumnTracker::new();
    let transformation = transform(TransformArgs {
        type_name: TRANSFORMATION_SORT,
        column: EMPTY_DESCRIPTION,
        params: Some(params_with_pairs(&[
            (PARAM_BY, SORT_BY_JSON),
            (PARAM_DESCENDING, SORT_DESCENDING_JSON),
        ])),
    });
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(&mut tracker, &pipeline, "sort analysis should succeed") {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "sort node should track required columns",
    }) else {
        return;
    };
    assert!(required.contains(COLUMN_AGE));
    assert!(required.contains(COLUMN_NAME));
}

#[test]
fn analyze_deduplicate_requires_subset_columns() {
    let mut tracker = ColumnTracker::new();
    let transformation = transform(TransformArgs {
        type_name: TRANSFORMATION_DEDUPLICATE,
        column: EMPTY_DESCRIPTION,
        params: Some(params_with_pairs(&[(
            PARAM_SUBSET,
            DEDUPLICATE_SUBSET_JSON,
        )])),
    });
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "deduplicate analysis should succeed",
    ) {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "deduplicate node should track required columns",
    }) else {
        return;
    };
    assert!(required.contains(COLUMN_ID));
    assert!(required.contains(COLUMN_EMAIL));
}

#[test]
fn where_clause_extracts_column_names() {
    let tracker = ColumnTracker::new();
    let columns = tracker.extract_columns_from_where_clause(WHERE_CLAUSE_AGE_STATUS);
    assert!(columns.contains(COLUMN_AGE));
    assert!(columns.contains(COLUMN_STATUS));
    assert!(!columns.contains(LOGICAL_AND_TOKEN));
    assert!(!columns.contains(GREATER_THAN_TOKEN));
}

#[test]
fn where_clause_skips_numeric_literals() {
    let tracker = ColumnTracker::new();
    let columns = tracker.extract_columns_from_where_clause(WHERE_CLAUSE_PRICE);
    assert!(columns.contains("price"));
    assert!(!columns.contains(NUMERIC_LITERAL));
}

#[test]
fn where_clause_skips_boolean_literals() {
    let tracker = ColumnTracker::new();
    let columns = tracker.extract_columns_from_where_clause(WHERE_CLAUSE_ACTIVE);
    assert!(columns.contains("active"));
    assert!(!columns.contains(BOOLEAN_TRUE_LITERAL));
}

#[test]
fn where_clause_empty_returns_empty() {
    let tracker = ColumnTracker::new();
    let columns = tracker.extract_columns_from_where_clause(WHERE_CLAUSE_EMPTY);
    assert!(columns.is_empty());
}

#[test]
fn where_clause_with_parentheses_cleans_tokens() {
    let tracker = ColumnTracker::new();
    let columns = tracker.extract_columns_from_where_clause(WHERE_CLAUSE_PARENTHESES);
    assert!(columns.contains(COLUMN_AGE));
}

#[test]
fn get_required_columns_returns_tracked() {
    let mut tracker = ColumnTracker::new();
    let node = node_with_transforms(
        NODE_ONE_ID,
        InputSource::Original,
        vec![
            transform(TransformArgs {
                type_name: TRANSFORMATION_UPPERCASE,
                column: COLUMN_NAME,
                params: None,
            }),
            transform(TransformArgs {
                type_name: TRANSFORMATION_LOWERCASE,
                column: COLUMN_EMAIL,
                params: None,
            }),
        ],
    );
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "tracked required-columns analysis should succeed",
    ) {
        return;
    }

    let Some(columns) = tracker.get_input_columns(NODE_ONE_ID) else {
        assert!(false, "tracked node should expose input columns");
        return;
    };
    assert!(columns.contains(COLUMN_NAME));
    assert!(columns.contains(COLUMN_EMAIL));
}

#[test]
fn get_input_columns_unknown_node_returns_none() {
    let tracker = ColumnTracker::new();
    assert!(tracker.get_input_columns(UNKNOWN_NODE_ID).is_none());
}

#[test]
fn analyze_two_node_pipeline() {
    let mut tracker = ColumnTracker::new();
    let node_one = node_with_transforms(
        NODE_ONE_ID,
        InputSource::Original,
        vec![transform(TransformArgs {
            type_name: TRANSFORMATION_UPPERCASE,
            column: COLUMN_NAME,
            params: None,
        })],
    );
    let node_two = node_with_transforms(
        NODE_TWO_ID,
        InputSource::Node(NODE_ONE_ID.to_string()),
        vec![transform(TransformArgs {
            type_name: TRANSFORMATION_TRIM,
            column: COLUMN_NAME,
            params: None,
        })],
    );
    let pipeline = simple_pipeline(vec![node_one, node_two]);
    if !analyze_or_return(&mut tracker, &pipeline, "two-node analysis should succeed") {
        return;
    }

    assert!(tracker.required_columns.contains_key(NODE_ONE_ID));
    assert!(tracker.required_columns.contains_key(NODE_TWO_ID));
}

#[test]
fn analyze_other_column_param_tracked() {
    debug_assert!(!TRANSFORMATION_CONCATENATE.is_empty());
    debug_assert!(!COLUMN_SOURCE.is_empty());
    let mut tracker = ColumnTracker::new();
    let transformation = transform(TransformArgs {
        type_name: TRANSFORMATION_CONCATENATE,
        column: COLUMN_TARGET,
        params: Some(params_with_pairs(&[(PARAM_OTHER_COLUMN, COLUMN_SOURCE)])),
    });
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "other-column analysis should succeed",
    ) {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "other-column node should track required columns",
    }) else {
        return;
    };
    assert!(required.contains(COLUMN_SOURCE));
}

#[test]
fn transform_with_where_clause_tracks_columns() {
    let mut tracker = ColumnTracker::new();
    let mut transformation = transform(TransformArgs {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
        params: None,
    });
    transformation.where_clause = Some(WHERE_CLAUSE_STATUS_ACTIVE.to_string());
    let node = node_with_transforms(NODE_ONE_ID, InputSource::Original, vec![transformation]);
    let pipeline = simple_pipeline(vec![node]);
    if !analyze_or_return(
        &mut tracker,
        &pipeline,
        "where-clause analysis should succeed",
    ) {
        return;
    }

    let Some(required) = required_columns(TrackedColumnsRequest {
        tracker: &tracker,
        node_id: NODE_ONE_ID,
        context: "where-clause node should track required columns",
    }) else {
        return;
    };
    assert!(required.contains(COLUMN_NAME));
    assert!(required.contains(COLUMN_STATUS));
}
