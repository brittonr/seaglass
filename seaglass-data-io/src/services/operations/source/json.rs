pub(super) fn bytes(data: &[u8]) -> Result<polars::prelude::DataFrame, super::FileImportError> {
    crate::records::read_json_to_dataframe(data)
        .map_err(|error| super::FileImportError::JsonError(error.to_string()))
}
