//! Thin adapter to export-config owner facts.

pub(super) use seaglass_display_model::export_config_editor_model::{
    delimiter_char_to_name, delimiter_name_to_char, save_plan, validate_csv_delimiter,
    ExportConfigInitialFacts, ExportConfigSavePlan, ExportConfigSaveRequest, PARAM_CSV_DELIMITER,
    PARAM_FORMAT, PARAM_OUTPUT_PATH, PARAM_OVERWRITE,
};

pub(super) fn initial_params(
    params: &Option<std::collections::HashMap<String, String>>,
) -> Result<
    ExportConfigInitialFacts,
    seaglass_display_model::export_config_editor_model::ExportConfigFactsError,
> {
    seaglass_display_model::export_config_editor_model::initial_params(params.as_ref())
}
