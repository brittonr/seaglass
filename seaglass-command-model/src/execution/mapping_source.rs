//! Pure mapping source classification shared by incremental Run and runtime adapters.

use std::collections::HashMap;

const SOURCE_PARAMETER: &str = "mapping_source";
const PATH_PARAMETER: &str = "mapping_path";

/// A malformed file-backed mapping reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingSourceError {
    EmptyReference,
}

/// Return the external mapping reference requiring observation, if any.
/// The default source is `file`; inline content in `mapping_path` is not a path.
pub fn mapping_file_reference<'a>(
    type_name: &str,
    params: &'a HashMap<String, String>,
) -> Result<Option<&'a str>, MappingSourceError> {
    if type_name != "Mapping"
        || params
            .get(SOURCE_PARAMETER)
            .is_some_and(|source| source != "file")
    {
        return Ok(None);
    }

    let Some(reference) = params.get(PATH_PARAMETER) else {
        return Ok(None);
    };
    if reference.trim_start().starts_with('{')
        || reference.contains('\n')
        || reference.contains('=')
    {
        return Ok(None);
    }
    if reference.trim().is_empty() {
        return Err(MappingSourceError::EmptyReference);
    }

    Ok(Some(reference.as_str()))
}
