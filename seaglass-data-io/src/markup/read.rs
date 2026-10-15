use polars::prelude::DataFrame;

pub(super) fn dataframe_from_xml(xml: &str) -> Result<DataFrame, super::model::GeneratedXmlError> {
    super::adapter::dataframe_from_xml(xml)
}
