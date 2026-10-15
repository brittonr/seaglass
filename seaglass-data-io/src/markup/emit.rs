use polars::prelude::DataFrame;

pub(super) fn dataframe_to_xml(
    dataframe: &DataFrame,
) -> Result<String, super::model::GeneratedXmlError> {
    super::adapter::dataframe_to_xml(dataframe)
}
