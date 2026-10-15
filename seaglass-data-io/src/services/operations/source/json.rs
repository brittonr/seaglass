pub(super) fn bytes(data: &[u8]) -> Result<polars::prelude::DataFrame, super::FileImportError> {
    let facts = crate::json::detect_json_format_facts(data);
    crate::json::materialize_json_facts_to_dataframe(data, facts)
        .map_err(|error| super::FileImportError::JsonError(error.to_string()))
}
