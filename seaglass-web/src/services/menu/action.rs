//! Imperative shell: menu action dispatch.
//!
//! Thin wrappers that read Radio state, delegate to pure functions in
//! `seaglass_viewmodel::display::export_logic`, and perform I/O.

#![allow(dead_code)]

use dioxus_radio::prelude::Radio;
use seaglass_data_io::services::operations::sink::{
    DownloadRequest, DownloadRequestInput, FileExportError,
};
use seaglass_data_io::services::operations::{FileExportService, FileFormat};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_dataframe_model::tabular_export::{DataFrameTsvError, dataframe_to_tsv};
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};
use seaglass_types::common_errors::CommonError;
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::display::export_logic::{
    ExportFilenameRequest, NodeExportFact, NodeExportPlan, SelectedNodeExportRequest,
    export_filename, plan_selected_node_export,
};

const CSV_EXTENSION: &str = "csv";
const CSV_FILENAME_TIMESTAMP_FORMAT: &str = "%Y%m%d_%H%M%S";
const EXCEL_EXTENSION: &str = "xlsx";
const XML_EXTENSION: &str = "xml";

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("Export error: {0}")]
    Export(#[from] FileExportError),

    #[error("Common error: {0}")]
    Common(#[from] CommonError),

    #[error("No node selected")]
    NoNodeSelected,

    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("No data to export in selected node")]
    NoDataToExport,

    #[error("Command execution failed: {0}")]
    CommandExecutionFailed(String),

    #[error("Invalid export request: {0}")]
    InvalidExportRequest(String),

    #[error("Dataframe export failed: {0}")]
    DataframeExport(String),
}

impl From<DataFrameTsvError> for Error {
    fn from(error: DataFrameTsvError) -> Self {
        Error::DataframeExport(error.to_string())
    }
}

impl From<seaglass_viewmodel::display::export_logic::ExportDataError> for Error {
    fn from(error: seaglass_viewmodel::display::export_logic::ExportDataError) -> Self {
        match error {
            seaglass_viewmodel::display::export_logic::ExportDataError::NoNodeSelected => {
                Error::NoNodeSelected
            }
            seaglass_viewmodel::display::export_logic::ExportDataError::NodeNotFound(id) => {
                Error::NodeNotFound(id)
            }
            seaglass_viewmodel::display::export_logic::ExportDataError::NoDataToExport => {
                Error::NoDataToExport
            }
            seaglass_viewmodel::display::export_logic::ExportDataError::InvalidNodeFact(reason) => {
                Error::InvalidExportRequest(reason)
            }
            seaglass_viewmodel::display::export_logic::ExportDataError::DataframeAdapter(
                reason,
            ) => Error::DataframeExport(reason),
        }
    }
}

pub struct Handler;

impl Handler {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_clock,
            reason = "the web export shell owns filename timestamp capture"
        )
    )]
    pub fn handle_csv_export(
        global_radio: &Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<DownloadExportResult, Error> {
        let pipeline_state = global_radio.read();
        let node_id = pipeline_state
            .selected_node_id
            .as_ref()
            .ok_or(Error::NoNodeSelected)?;
        build_csv_export_result_at(&pipeline_state, node_id, chrono::Local::now())
    }

    pub fn handle_excel_export(
        global_radio: &Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<ExcelExportResult, Error> {
        build_excel_export_result_for_pipeline(&global_radio.read())
    }

    pub fn handle_xml_export(
        global_radio: &Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<(String, String), Error> {
        let result = build_xml_export_result(&global_radio.read())?;
        Ok((result.content, result.filename))
    }

    #[cfg(any(test, debug_assertions))]
    pub fn handle_schema_test() -> Result<String, Error> {
        seaglass_runtime::export::test_pipeline_schema_at(crate::time::rfc3339_timestamp()).map_err(
            |error| Error::Common(CommonError::Serialization(format!("Schema test: {error}"))),
        )
    }

    pub fn handle_add_node(
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
        global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<(), Error> {
        crate::services::state::node::add_with_commands(command_history_radio, global_radio)
            .map(|_| ())
            .map_err(command_error)
    }

    pub fn handle_remove_node(
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
        global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
        node_id: Option<String>,
    ) -> Result<(), Error> {
        let selected_id = selected_node_id(node_id, global_radio.read().selected_node_id.clone())?;

        crate::services::state::node::remove_with_commands(
            command_history_radio,
            global_radio,
            Some(selected_id),
        )
        .map_err(command_error)
    }

    pub fn handle_arrange_nodes(
        global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<(), Error> {
        crate::services::state::node::arrange(global_radio);
        Ok(())
    }

    pub fn handle_undo(
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
        global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<(), Error> {
        let _idle_guard = crate::services::app_idle_service::begin_command_application();
        crate::commands::undo_command(global_radio, command_history_radio).map_err(command_error)
    }

    pub fn handle_redo(
        command_history_radio: &mut Radio<
            crate::commands::CommandHistory,
            crate::models::DataChannel,
        >,
        global_radio: &mut Radio<Pipeline, crate::models::DataChannel>,
    ) -> Result<(), Error> {
        let _idle_guard = crate::services::app_idle_service::begin_command_application();
        crate::commands::redo_command(global_radio, command_history_radio).map_err(command_error)
    }

    pub fn get_undo_state(
        command_history_radio: &Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
    ) -> UndoRedoState {
        let state = command_history_radio.read().state();
        UndoRedoState {
            can_undo: state.can_undo,
            can_redo: state.can_redo,
            undo_description: state.undo_description.clone(),
            redo_description: state.redo_description.clone(),
        }
    }

    pub fn has_node_selected(global_radio: &Radio<Pipeline, crate::models::DataChannel>) -> bool {
        global_radio.read().selected_node_id.is_some()
    }
}

fn selected_node_id(explicit: Option<String>, current: Option<String>) -> Result<String, Error> {
    seaglass_viewmodel::display::export_logic::resolve_selected_node_id(explicit, current)
        .map_err(Error::from)
}

fn command_error(error: impl std::fmt::Display) -> Error {
    Error::CommandExecutionFailed(error.to_string())
}

fn xml_export_error(error: impl std::fmt::Display) -> Error {
    Error::Export(FileExportError::Export(format!(
        "Failed to convert to XML: {error}"
    )))
}

struct SelectedExport<'a> {
    plan: NodeExportPlan,
    dataframe: &'a SharedDataFrame,
}

fn selected_export(pipeline: &Pipeline) -> Result<SelectedExport<'_>, Error> {
    let node_facts: Vec<NodeExportFact<'_>> = pipeline
        .pipeline
        .iter()
        .map(|node| NodeExportFact {
            node_id: &node.id,
            node_name: &node.name,
            has_data: node.output_df.is_some(),
        })
        .collect();
    let plan = plan_selected_node_export(SelectedNodeExportRequest {
        selected_node_id: pipeline.selected_node_id.as_deref(),
        nodes: &node_facts,
    })?;
    let node = pipeline
        .pipeline
        .iter()
        .find(|node| node.id == plan.node_id)
        .ok_or_else(|| Error::NodeNotFound(plan.node_id.clone()))?;
    let dataframe = node.output_df.as_ref().ok_or(Error::NoDataToExport)?;

    Ok(SelectedExport { plan, dataframe })
}

/// Compose selected-node planning with the dataframe TSV adapter.
pub fn selected_node_tsv(pipeline: &Pipeline) -> Result<String, Error> {
    let selected = selected_export(pipeline)?;
    dataframe_to_tsv(selected.dataframe).map_err(Error::from)
}

fn build_excel_export_result_for_pipeline(pipeline: &Pipeline) -> Result<ExcelExportResult, Error> {
    let selected = selected_export(pipeline)?;
    let filename = export_filename(ExportFilenameRequest {
        node_name: &selected.plan.node_name,
        extension: EXCEL_EXTENSION,
    });

    build_excel_export_result(ExcelExportRequest {
        dataframe: selected.dataframe.clone(),
        filename,
        node_name: selected.plan.node_name,
    })
}

fn build_xml_export_result(pipeline: &Pipeline) -> Result<DownloadExportResult, Error> {
    let selected = selected_export(pipeline)?;
    let mut dataframe = selected.dataframe.as_ref().clone();
    let content =
        seaglass_runtime::export::dataframe_to_xml(&mut dataframe).map_err(xml_export_error)?;
    let filename = export_filename(ExportFilenameRequest {
        node_name: &selected.plan.node_name,
        extension: XML_EXTENSION,
    });

    build_download_export_result(DownloadExportRequest {
        content: Exported::other(content),
        filename,
    })
}

// r[impl type-relocation.services-bucket-decomposition-completion.scenario.callers]
fn build_csv_export_result_at(
    pipeline: &Pipeline,
    node_id: &str,
    now: chrono::DateTime<chrono::Local>,
) -> Result<DownloadExportResult, Error> {
    let node = pipeline
        .pipeline
        .iter()
        .find(|candidate| candidate.id == node_id)
        .ok_or_else(|| Error::NodeNotFound(node_id.to_string()))?;
    let dataframe = node.output_df.as_ref().ok_or(Error::NoDataToExport)?;
    let content = FileExportService::new().export_to_string(dataframe, FileFormat::Csv)?;
    let timestamp = now.format(CSV_FILENAME_TIMESTAMP_FORMAT);
    let filename = format!("{}_export_{timestamp}.{CSV_EXTENSION}", node.name);

    build_download_export_result(DownloadExportRequest { content, filename })
}

struct DownloadExportRequest {
    content: Exported<String>,
    filename: String,
}

fn build_download_export_result(
    request: DownloadExportRequest,
) -> Result<DownloadExportResult, Error> {
    DownloadRequest::new(DownloadRequestInput {
        filename: &request.filename,
        content: &request.content.content,
    })
    .map_err(|error| Error::InvalidExportRequest(error.to_string()))?;

    Ok(DownloadExportResult {
        content: request.content.content,
        filename: request.filename,
        csv_formula_policy: request.content.csv_formula_policy,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownloadExportResult {
    pub content: String,
    pub filename: String,
    pub csv_formula_policy: Option<CsvFormulaPolicy>,
}

struct ExcelExportRequest {
    dataframe: SharedDataFrame,
    filename: String,
    node_name: String,
}

fn build_excel_export_result(request: ExcelExportRequest) -> Result<ExcelExportResult, Error> {
    if request.filename.trim().is_empty() {
        return Err(Error::InvalidExportRequest(
            "Excel export filename must not be empty".to_string(),
        ));
    }

    Ok(ExcelExportResult {
        dataframe: request.dataframe,
        filename: request.filename,
        node_name: request.node_name,
    })
}

#[derive(Debug, Clone)]
pub struct ExcelExportResult {
    pub dataframe: SharedDataFrame,
    pub filename: String,
    pub node_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoRedoState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_description: Option<String>,
    pub redo_description: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{CsvFormulaPolicy, Exported};
    use chrono::TimeZone;
    use polars::prelude::{CsvReader, SerReader};
    use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, empty_shared_dataframe};
    use seaglass_types::pipeline::{Node, Pipeline};

    const DOWNLOAD_FILE_NAME: &str = "orders.csv";
    const DOWNLOAD_CONTENT: &str = "name,count\nalice,1";
    const EXCEL_FILE_NAME: &str = "orders.xlsx";
    const EXCEL_NODE_NAME: &str = "Orders";
    const EXPLICIT_NODE: &str = "explicit-node";
    const SELECTED_NODE: &str = "selected-node";
    const EXPORT_NODE_ID: &str = "orders";
    const EXPORT_NODE_NAME: &str = "Orders";
    const EXPORT_VALUE: &str = "alice";
    const EXPECTED_EXCEL_FILENAME: &str = "orders_export.xlsx";
    const EXPECTED_TSV: &str = "name\nalice\n";
    const EXPECTED_XML_FILENAME: &str = "orders_export.xml";
    const CREATED_AT: &str = "2026-01-01T00:00:00Z";
    const EXPORT_YEAR: i32 = 2026;
    const EXPORT_MONTH: u32 = 1;
    const EXPORT_DAY: u32 = 2;
    const EXPORT_HOUR: u32 = 12;
    const EXPORT_MINUTE: u32 = 34;
    const EXPORT_SECOND: u32 = 56;

    fn export_time() -> chrono::DateTime<chrono::Local> {
        chrono::Local
            .with_ymd_and_hms(
                EXPORT_YEAR,
                EXPORT_MONTH,
                EXPORT_DAY,
                EXPORT_HOUR,
                EXPORT_MINUTE,
                EXPORT_SECOND,
            )
            .single()
            .expect("fixed local export time should exist")
    }

    fn pipeline_with_export_node(has_output: bool) -> Pipeline {
        let mut pipeline = Pipeline::create_pipeline(CREATED_AT.to_string());
        let mut node = Node::new((EXPORT_NODE_ID).try_into().expect("valid fixture ID"), EXPORT_NODE_NAME);
        if has_output {
            node.output_df = Some(
                polars::df!("name" => &[EXPORT_VALUE])
                    .expect("export dataframe should build")
                    .into_shared(),
            );
        }
        pipeline.pipeline.push(node);
        pipeline.selected_node_id = Some(EXPORT_NODE_ID.to_string());
        pipeline
    }

    #[test]
    fn build_csv_export_result_hardens_decoded_formulas_with_policy() {
        let mut pipeline = pipeline_with_export_node(true);
        pipeline.pipeline[0].output_df = Some(
            polars::df!("name" => ["=SUM(1,2)"])
                .expect("hostile CSV frame")
                .into_shared(),
        );

        let result = super::build_csv_export_result_at(&pipeline, EXPORT_NODE_ID, export_time())
            .expect("selected node should export");
        let decoded = CsvReader::new(std::io::Cursor::new(result.content.as_bytes()))
            .finish()
            .expect("CSV export should decode");
        assert_eq!(
            decoded
                .column("name")
                .expect("name")
                .str()
                .expect("text")
                .get(0),
            Some("'=SUM(1,2)"),
        );
        assert_eq!(result.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
    }

    #[test]
    fn selected_node_tsv_composes_plan_and_dataframe_adapter() {
        let pipeline = pipeline_with_export_node(true);

        let output = super::selected_node_tsv(&pipeline)
            .expect("valid selected node should produce clipboard text");

        assert_eq!(output, EXPECTED_TSV);
    }

    #[test]
    fn build_excel_export_result_for_pipeline_preserves_selection() {
        let pipeline = pipeline_with_export_node(true);

        let result = super::build_excel_export_result_for_pipeline(&pipeline)
            .expect("valid selected node should produce Excel export data");

        assert_eq!(result.filename, EXPECTED_EXCEL_FILENAME);
        assert_eq!(result.node_name, EXPORT_NODE_NAME);
        assert_eq!(result.dataframe.height(), 1);
    }

    #[test]
    fn build_xml_export_result_preserves_selected_data() {
        let pipeline = pipeline_with_export_node(true);

        let result = super::build_xml_export_result(&pipeline)
            .expect("valid selected node should produce XML export data");

        assert!(result.content.contains(EXPORT_VALUE));
        assert_eq!(result.filename, EXPECTED_XML_FILENAME);
    }

    #[test]
    fn selected_node_tsv_rejects_missing_output() {
        let pipeline = pipeline_with_export_node(false);

        let error = super::selected_node_tsv(&pipeline)
            .expect_err("selected node without output should fail");

        assert!(matches!(error, super::Error::NoDataToExport));
    }

    #[test]
    fn selected_node_tsv_maps_adapter_failure() {
        let mut pipeline = pipeline_with_export_node(true);
        let node = pipeline
            .pipeline
            .first_mut()
            .expect("export node should exist");
        node.output_df = Some(
            polars::df!("name" => &["invalid\tvalue"])
                .expect("separator dataframe should build")
                .into_shared(),
        );

        let error =
            super::selected_node_tsv(&pipeline).expect_err("unescaped separator value should fail");

        assert!(matches!(error, super::Error::DataframeExport(_)));
    }

    #[test]
    fn build_csv_export_result_rejects_missing_node() {
        let pipeline = pipeline_with_export_node(true);

        let error = super::build_csv_export_result_at(&pipeline, "missing", export_time())
            .expect_err("missing node must fail");

        assert!(matches!(error, super::Error::NodeNotFound(_)));
    }

    #[test]
    fn build_csv_export_result_rejects_missing_output() {
        let pipeline = pipeline_with_export_node(false);

        let error = super::build_csv_export_result_at(&pipeline, EXPORT_NODE_ID, export_time())
            .expect_err("missing output must fail");

        assert!(matches!(error, super::Error::NoDataToExport));
    }

    #[test]
    fn build_download_export_result_preserves_valid_request() {
        let result = super::build_download_export_result(super::DownloadExportRequest {
            content: Exported::other(DOWNLOAD_CONTENT.to_string()),
            filename: DOWNLOAD_FILE_NAME.to_string(),
        })
        .expect("valid download request should succeed");

        assert_eq!(result.content, DOWNLOAD_CONTENT);
        assert_eq!(result.filename, DOWNLOAD_FILE_NAME);
        assert_eq!(result.csv_formula_policy, None);
    }

    #[test]
    fn build_download_export_result_rejects_empty_content() {
        let error = super::build_download_export_result(super::DownloadExportRequest {
            content: Exported::other(String::new()),
            filename: DOWNLOAD_FILE_NAME.to_string(),
        })
        .expect_err("empty content should fail");

        assert!(matches!(error, super::Error::InvalidExportRequest(_)));
    }

    #[test]
    fn build_excel_export_result_preserves_shared_dataframe_metadata() {
        let dataframe = empty_shared_dataframe();

        let result = super::build_excel_export_result(super::ExcelExportRequest {
            dataframe: dataframe.clone(),
            filename: EXCEL_FILE_NAME.to_string(),
            node_name: EXCEL_NODE_NAME.to_string(),
        })
        .expect("valid export request should succeed");

        assert_eq!(result.filename, EXCEL_FILE_NAME);
        assert_eq!(result.node_name, EXCEL_NODE_NAME);
        assert_eq!(result.dataframe.height(), dataframe.height());
    }

    #[test]
    fn build_excel_export_result_rejects_empty_filename() {
        let dataframe = empty_shared_dataframe();

        let error = super::build_excel_export_result(super::ExcelExportRequest {
            dataframe,
            filename: String::new(),
            node_name: EXCEL_NODE_NAME.to_string(),
        })
        .expect_err("empty filename should fail");

        assert!(matches!(error, super::Error::InvalidExportRequest(_)));
    }

    #[test]
    fn selected_node_id_prefers_explicit_node() {
        let actual = super::selected_node_id(
            Some(EXPLICIT_NODE.to_string()),
            Some(SELECTED_NODE.to_string()),
        )
        .expect("explicit node id should be selected");

        assert_eq!(actual, EXPLICIT_NODE);
    }

    #[test]
    fn selected_node_id_rejects_missing_selection() {
        let error = super::selected_node_id(None, None).expect_err("missing node should fail");

        assert!(matches!(error, super::Error::NoNodeSelected));
    }
}
