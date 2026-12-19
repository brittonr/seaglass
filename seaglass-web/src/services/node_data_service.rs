//! Node data service facade — components call these instead of NodeService/DataFrameDisplayService.
//!
//! Imperative shell: wraps node data access operations.

use seaglass_dataframe_display_adapter::DataFrameDisplayService;
pub use seaglass_dataframe_display_adapter::{TableData, ViewportData};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_kernel::pipeline::input::InputSource;
#[cfg(test)]
use seaglass_types::pipeline::available_input_source_options_from_nodes;
#[cfg(test)]
use seaglass_types::pipeline::available_input_sources_from_nodes;
#[cfg(test)]
use seaglass_types::pipeline::display_name_to_source_id_from_nodes;
use seaglass_types::pipeline::input_source_candidates_from_nodes;
use seaglass_types::pipeline::resolve_input_source_name_from_nodes;
use seaglass_types::pipeline::resolve_input_source_option_from_nodes;
use seaglass_types::pipeline::source_selection_to_input_source_from_nodes;
use seaglass_types::pipeline::stable_source_value_from_input_source;
#[cfg(test)]
use seaglass_types::pipeline::NodeSourceOption;
use seaglass_types::pipeline::{Node, NodeConnectionCandidate, NodeLookupError, Pipeline};

const ORIGINAL_SOURCE_NAME: &str = "Original";

#[derive(Clone, Copy)]
pub(crate) struct TablePage {
    pub page: usize,
    pub page_size: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct ViewportRange {
    pub start_row: usize,
    pub end_row: usize,
    pub start_col: usize,
    pub end_col: usize,
}

pub(crate) fn empty_viewport_data() -> ViewportData {
    ViewportData {
        rows: Vec::new(),
        column_names: Vec::new(),
    }
}

pub(crate) fn get_input_dataframe(
    node_index: usize,
    pipeline: &Pipeline,
) -> Option<SharedDataFrame> {
    let node = pipeline.pipeline.get(node_index)?;
    match &node.input_source {
        InputSource::Original | InputSource::File => Some(pipeline.original_df.clone()),
        InputSource::Node(node_id) => pipeline
            .pipeline
            .iter()
            .find(|candidate| candidate.id == *node_id)
            .and_then(|candidate| candidate.output_df.clone()),
        InputSource::NodeUnmatched(node_id) => pipeline
            .pipeline
            .iter()
            .find(|candidate| candidate.id == *node_id)
            .and_then(|candidate| candidate.split_unmatched_df.clone()),
    }
}

#[cfg(test)]
pub(crate) fn get_available_input_sources(node_index: usize, nodes: &[Node]) -> Vec<String> {
    available_input_sources_from_nodes(node_index, nodes)
}

#[cfg(test)]
pub(crate) fn get_available_input_source_options(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeSourceOption> {
    available_input_source_options_from_nodes(node_index, nodes)
}

pub(crate) fn get_available_input_source_candidates(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeConnectionCandidate> {
    input_source_candidates_from_nodes(node_index, nodes)
}

#[cfg(test)]
pub(crate) fn get_available_join_source_options(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeSourceOption> {
    get_available_input_source_options(node_index, nodes)
        .into_iter()
        .filter(|option| is_node_backed_source_value(&option.value, nodes))
        .collect()
}

pub(crate) fn get_available_join_source_candidates(
    node_index: usize,
    nodes: &[Node],
) -> Vec<NodeConnectionCandidate> {
    get_available_input_source_candidates(node_index, nodes)
        .into_iter()
        .filter(|candidate| is_node_backed_source_value(&candidate.option.value, nodes))
        .collect()
}

fn is_node_backed_source_value(source_value: &str, nodes: &[Node]) -> bool {
    matches!(
        source_selection_to_input_source_from_nodes(source_value, nodes),
        Ok(InputSource::Node(_) | InputSource::NodeUnmatched(_))
    )
}

pub fn get_initial_source_display_name(node: &Node, pipeline: &Pipeline) -> String {
    source_display_name_or_original(&node.input_source, &pipeline.pipeline)
}

pub fn get_initial_source_value(node: &Node, pipeline: &Pipeline) -> String {
    source_value_or_original(&node.input_source, &pipeline.pipeline)
}

#[cfg(test)]
pub(crate) fn convert_display_name_to_source_id(
    display_name: &str,
    pipeline: &Pipeline,
) -> InputSource {
    display_name_to_source_id_or_original(display_name, &pipeline.pipeline)
}

pub(crate) fn convert_source_value_to_source_id(
    source_value: &str,
    pipeline: &Pipeline,
) -> Result<InputSource, NodeLookupError> {
    source_selection_to_input_source_from_nodes(source_value, &pipeline.pipeline)
}

fn source_display_name_or_original(input_source: &InputSource, nodes: &[Node]) -> String {
    match resolve_input_source_name_from_nodes(input_source, nodes) {
        Ok(name) => name,
        Err(error) => {
            tracing::warn!("{error}, falling back to 'Original'");
            ORIGINAL_SOURCE_NAME.to_string()
        }
    }
}

fn source_value_or_original(input_source: &InputSource, nodes: &[Node]) -> String {
    match resolve_input_source_option_from_nodes(input_source, nodes) {
        Ok(option) => option.value,
        Err(error) => {
            tracing::warn!("{error}, falling back to 'Original'");
            stable_source_value_from_input_source(&InputSource::Original)
        }
    }
}

#[cfg(test)]
fn display_name_to_source_id_or_original(display_name: &str, nodes: &[Node]) -> InputSource {
    match display_name_to_source_id_from_nodes(display_name, nodes) {
        Ok(source) => source,
        Err(error) => {
            tracing::warn!("{error}, falling back to 'Original' source");
            InputSource::Original
        }
    }
}

/// Extract column names from a SharedDataFrame.
pub fn get_columns_from_dataframe(df: Option<&SharedDataFrame>) -> Vec<String> {
    match df {
        Some(shared_df) => {
            let df = shared_df.as_ref();
            df.get_column_names()
                .into_iter()
                .map(|s| s.to_string())
                .collect()
        }
        None => Vec::new(),
    }
}

pub(crate) fn extract_table_data_cached(df: &SharedDataFrame, page: TablePage) -> TableData {
    DataFrameDisplayService::extract_table_data_cached(df.as_ref(), page.page, page.page_size)
}

pub(crate) fn extract_viewport_data_cached(
    df: &SharedDataFrame,
    range: ViewportRange,
) -> ViewportData {
    DataFrameDisplayService::extract_viewport_data_cached(
        df.as_ref(),
        range.start_row,
        range.end_row,
        range.start_col,
        range.end_col,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATED_AT: &str = "2026-01-01T00:00:00Z";
    const NODE_INDEX: usize = 0;
    const CONSUMER_NODE_INDEX: usize = 1;
    const SOURCE_COUNT_WITH_ONE_NODE: usize = 2;
    const NODE_ID: &str = "node_1";
    const NODE_NAME: &str = "Filter";
    const CONSUMER_NODE_ID: &str = "node_2";
    const CONSUMER_NODE_NAME: &str = "Consumer";
    const MATCHED_SOURCE_VALUE: &str = "node:node_1:matched";
    const UNMATCHED_SOURCE_VALUE: &str = "node:node_1:unmatched";
    const MALFORMED_SOURCE_VALUE: &str = "node::matched";
    const MISSING_NODE_ID: &str = "node_missing";
    const FIRST_ROW: i32 = 10;
    const SECOND_ROW: i32 = 20;
    const TABLE_PAGE_SIZE: usize = 2;

    fn source_output_dataframe() -> SharedDataFrame {
        use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

        polars::df!("value" => &[FIRST_ROW, SECOND_ROW])
            .expect("source output dataframe should build")
            .into_shared()
    }

    fn pipeline_with_named_node() -> Pipeline {
        let mut pipeline = Pipeline::create_pipeline(CREATED_AT.to_string());
        pipeline.pipeline.push(Node::new(
            (NODE_ID).try_into().expect("valid fixture ID"),
            NODE_NAME,
        ));
        pipeline
    }

    fn pipeline_with_source_and_consumer() -> Pipeline {
        let mut pipeline = pipeline_with_named_node();
        pipeline.pipeline.push(Node::new(
            (CONSUMER_NODE_ID).try_into().expect("valid fixture ID"),
            CONSUMER_NODE_NAME,
        ));
        pipeline
    }

    #[test]
    fn get_input_dataframe_returns_selected_source_output() {
        let mut pipeline = pipeline_with_source_and_consumer();
        pipeline.pipeline[NODE_INDEX].output_df = Some(source_output_dataframe());
        pipeline.pipeline[CONSUMER_NODE_INDEX].input_source =
            InputSource::Node((NODE_ID.to_string()).try_into().expect("valid fixture ID"));

        let input = get_input_dataframe(CONSUMER_NODE_INDEX, &pipeline)
            .expect("source output should be available");

        assert_eq!(input.height(), TABLE_PAGE_SIZE);
    }

    #[test]
    fn get_input_dataframe_rejects_missing_source_output() {
        let mut pipeline = pipeline_with_source_and_consumer();
        pipeline.pipeline[CONSUMER_NODE_INDEX].input_source = InputSource::Node(
            (MISSING_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );

        let input = get_input_dataframe(CONSUMER_NODE_INDEX, &pipeline);

        assert!(input.is_none());
    }

    #[test]
    fn empty_viewport_data_returns_empty_payload() {
        let data = empty_viewport_data();

        assert_eq!(data.rows.len(), 0);
        assert_eq!(data.column_names.len(), 0);
    }

    #[test]
    fn extract_table_data_cached_returns_rows_from_shared_dataframe() {
        use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

        let dataframe = polars::df!("value" => &[FIRST_ROW, SECOND_ROW])
            .expect("sample dataframe should build")
            .into_shared();

        let data = extract_table_data_cached(
            &dataframe,
            TablePage {
                page: 0,
                page_size: TABLE_PAGE_SIZE,
            },
        );

        assert_eq!(
            data.rows,
            vec![vec![FIRST_ROW.to_string()], vec![SECOND_ROW.to_string()]]
        );
        assert_eq!(data.column_names, vec!["value"]);
        assert_eq!(data.total_rows, TABLE_PAGE_SIZE);
    }

    #[test]
    fn extract_viewport_data_cached_returns_empty_for_empty_shared_dataframe() {
        let dataframe = seaglass_dataframe_model::shared_df::empty_shared_dataframe();
        let data = extract_viewport_data_cached(
            &dataframe,
            ViewportRange {
                start_row: 0,
                end_row: 0,
                start_col: 0,
                end_col: 0,
            },
        );

        assert_eq!(data.rows.len(), 0);
        assert_eq!(data.column_names.len(), 0);
    }

    #[test]
    fn extract_viewport_data_cached_returns_empty_rows_for_reversed_range() {
        use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

        let dataframe = polars::df!("value" => &[FIRST_ROW, SECOND_ROW])
            .expect("sample dataframe should build")
            .into_shared();
        let data = extract_viewport_data_cached(
            &dataframe,
            ViewportRange {
                start_row: TABLE_PAGE_SIZE,
                end_row: 0,
                start_col: 0,
                end_col: 1,
            },
        );

        assert_eq!(data.rows.len(), 0);
        assert_eq!(data.column_names, vec!["value"]);
    }

    #[test]
    fn get_available_input_sources_excludes_current_node() {
        let pipeline = pipeline_with_named_node();
        let sources = get_available_input_sources(NODE_INDEX, &pipeline.pipeline);

        assert_eq!(sources.len(), SOURCE_COUNT_WITH_ONE_NODE);
        assert!(sources.contains(&ORIGINAL_SOURCE_NAME.to_string()));
        assert!(sources.contains(&"File".to_string()));
        assert!(!sources.contains(&NODE_NAME.to_string()));
    }

    #[test]
    fn get_available_input_source_options_preserves_labels_and_stable_values() {
        let pipeline = pipeline_with_source_and_consumer();
        let options = get_available_input_source_options(1, &pipeline.pipeline);

        assert!(options
            .iter()
            .any(|option| option.label == NODE_NAME && option.value == MATCHED_SOURCE_VALUE));
        assert!(
            !options
                .iter()
                .any(|option| option.value == UNMATCHED_SOURCE_VALUE),
            "a node without ConditionalSplit must not offer its unmatched output"
        );
    }

    #[test]
    fn get_available_input_source_options_offers_unmatched_for_a_split_source() {
        let mut pipeline = pipeline_with_source_and_consumer();
        pipeline.pipeline[NODE_INDEX].transformations.push(
            seaglass_types::pipeline::Transformation::new("ConditionalSplit", "", ""),
        );
        let options = get_available_input_source_options(CONSUMER_NODE_INDEX, &pipeline.pipeline);

        assert!(options
            .iter()
            .any(|option| option.label == "Filter (unmatched)"
                && option.value == UNMATCHED_SOURCE_VALUE));

        let join_options =
            get_available_join_source_options(CONSUMER_NODE_INDEX, &pipeline.pipeline);
        assert!(join_options
            .iter()
            .any(|option| option.value == UNMATCHED_SOURCE_VALUE));
    }

    #[test]
    fn get_available_join_source_options_excludes_builtin_sources() {
        let pipeline = pipeline_with_source_and_consumer();
        let options = get_available_join_source_options(1, &pipeline.pipeline);

        assert!(options
            .iter()
            .all(|option| option.value == MATCHED_SOURCE_VALUE));
        assert!(options
            .iter()
            .any(|option| option.value == MATCHED_SOURCE_VALUE));
        assert!(
            !options
                .iter()
                .any(|option| option.value == UNMATCHED_SOURCE_VALUE),
            "a node without ConditionalSplit must not offer its unmatched output as a join source"
        );
    }

    #[test]
    fn get_initial_source_display_name_falls_back_for_missing_node() {
        let pipeline = pipeline_with_named_node();
        let mut node = Node::new(
            ("consumer").try_into().expect("valid fixture ID"),
            "Consumer",
        );
        node.input_source = InputSource::Node(
            (MISSING_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );

        let source_name = get_initial_source_display_name(&node, &pipeline);

        assert_eq!(source_name, ORIGINAL_SOURCE_NAME);
    }

    #[test]
    fn get_initial_source_value_uses_stable_node_value() {
        let pipeline = pipeline_with_source_and_consumer();
        let mut node = Node::new(
            (CONSUMER_NODE_ID).try_into().expect("valid fixture ID"),
            CONSUMER_NODE_NAME,
        );
        node.input_source =
            InputSource::Node((NODE_ID.to_string()).try_into().expect("valid fixture ID"));

        let source_value = get_initial_source_value(&node, &pipeline);

        assert_eq!(source_value, MATCHED_SOURCE_VALUE);
    }

    #[test]
    fn convert_display_name_to_source_id_resolves_node_source() {
        let pipeline = pipeline_with_named_node();
        let source = convert_display_name_to_source_id(NODE_NAME, &pipeline);

        match source {
            InputSource::Node(node_id) => assert_eq!(node_id, NODE_ID),
            other => panic!("expected node source, got {other:?}"),
        }
    }

    #[test]
    fn convert_display_name_to_source_id_falls_back_for_unknown_name() {
        let pipeline = pipeline_with_named_node();
        let source = convert_display_name_to_source_id("Missing", &pipeline);

        assert!(matches!(source, InputSource::Original));
    }

    #[test]
    fn convert_source_value_to_source_id_resolves_stable_node_value() {
        let pipeline = pipeline_with_source_and_consumer();
        let source = convert_source_value_to_source_id(MATCHED_SOURCE_VALUE, &pipeline)
            .expect("stable value should resolve");

        assert_eq!(
            source,
            InputSource::Node(NODE_ID.try_into().expect("valid fixture ID"))
        );
    }

    #[test]
    fn convert_source_value_to_source_id_rejects_malformed_stable_value() {
        let pipeline = pipeline_with_source_and_consumer();
        let error = convert_source_value_to_source_id(MALFORMED_SOURCE_VALUE, &pipeline)
            .expect_err("malformed stable value should fail closed");

        assert!(matches!(error, NodeLookupError::MissingSourceNodeId { .. }));
    }
}
