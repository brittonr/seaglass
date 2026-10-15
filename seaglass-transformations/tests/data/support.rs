pub(crate) type FactoryError = seaglass_transformations::factory::TransformationFactoryError;
pub(crate) type Transform = seaglass_types::pipeline::Transformation;

pub(crate) const SEPARATOR: &str = ",";
pub(crate) const EMPTY_COLUMN: &str = "";
pub(crate) const EMPTY_PARAMS: &str = "";
pub(crate) const AMOUNT_COLUMN: &str = "amount";
pub(crate) const STATUS_COLUMN: &str = "status";
pub(crate) const REGION_COLUMN: &str = "region";
pub(crate) const FILTER_CONDITION: &str = "amount > 10";
pub(crate) const EXPORT_PARAMS: &str = "output_path=target/out.csv,format=csv,overwrite=true";
pub(crate) const EXPORT_WITH_DELIMITER_PARAMS: &str =
    "output_path=target/out.csv,format=csv,overwrite=false,csv_delimiter=pipe";
pub(crate) const EXPORT_PATH: &str = "target/out.csv";
pub(crate) const CSV_FORMAT: &str = "csv";
pub(crate) const TRUE_TEXT: &str = "true";
pub(crate) const FALSE_TEXT: &str = "false";
pub(crate) const PIPE_TEXT: &str = "pipe";
pub(crate) const COMMA_TEXT: &str = "comma";
pub(crate) const REMOVE_COLUMNS_PARAMS: &str = r#"columns=["legacy","unused"]"#;
pub(crate) const REMOVE_COLUMNS_JSON: &str = r#"["legacy","unused"]"#;
pub(crate) const REORDER_COLUMNS_PARAMS: &str = r#"column_order=["name","amount","status"]"#;
pub(crate) const REORDER_COLUMNS_JSON: &str = r#"["name","amount","status"]"#;
pub(crate) const RENAME_PARAMS: &str = "new_name=total_amount";
pub(crate) const RENAMED_COLUMN: &str = "total_amount";
pub(crate) const SORT_PARAMS: &str = "column=amount,ascending=false";
pub(crate) const SORT_COLUMNS_JSON: &str = r#"[{"column":"amount","descending":true}]"#;
pub(crate) const DEDUPLICATE_PARAMS: &str = r#"columns=["email","phone"]"#;
pub(crate) const DEDUPLICATE_COLUMNS_JSON: &str = r#"["email","phone"]"#;
pub(crate) const EMPTY_COLUMNS_JSON: &str = "[]";
pub(crate) const GROUPBY_PARAMS: &str = r#"columns=["region"],aggregations={"amount":"sum"}"#;
pub(crate) const AGGREGATION_ARRAY_JSON: &str =
    r#"[{"column":"amount","function":"sum","alias":"amount_sum"}]"#;
pub(crate) const AGGREGATE_PARAMS: &str = r#"aggregations={"amount":"sum"}"#;
pub(crate) const SIMPLE_AGGREGATE_PARAMS: &str = "alias=total_amount";
pub(crate) const INVALID_BOOLEAN_PARAMS: &str = "column=amount,ascending=maybe";
pub(crate) const INVALID_ARRAY_PARAMS: &str = "columns=not-json";
pub(crate) const MISSING_EXPORT_PATH_PARAMS: &str = "format=csv";
pub(crate) const MISSING_RENAME_VALUE_PARAMS: &str = "new_name=";
pub(crate) const UNKNOWN_TYPE: &str = "NotADataTransform";

pub(crate) struct Request<'a> {
    pub(crate) transformation_type: &'a str,
    pub(crate) column: &'a str,
    pub(crate) params: &'a str,
}

pub(crate) struct Expected<'a> {
    pub(crate) type_name: &'a str,
    pub(crate) column: &'a str,
    pub(crate) description: &'a str,
    pub(crate) params: &'a [(&'a str, &'a str)],
    pub(crate) where_clause: Option<&'a str>,
}

pub(crate) fn create(request: Request<'_>) -> Result<Transform, FactoryError> {
    seaglass_transformations::factory::DataTransformationFactory::create_transformation(
        request.transformation_type,
        request.column,
        request.params,
        SEPARATOR,
    )
}

pub(crate) fn request<'a>(
    transformation_type: &'a str,
    column: &'a str,
    params: &'a str,
) -> Request<'a> {
    Request {
        transformation_type,
        column,
        params,
    }
}

pub(crate) fn assert_transform(transformation: Transform, expected: Expected<'_>) {
    assert_eq!(transformation.type_name.as_str(), expected.type_name);
    assert_eq!(transformation.column, expected.column);
    assert_eq!(transformation.description, expected.description);
    assert_eq!(
        transformation.where_clause.as_deref(),
        expected.where_clause
    );
    assert!(transformation.enabled);
    assert_params(&transformation, expected.params);
}

pub(crate) fn assert_params(transformation: &Transform, expected_params: &[(&str, &str)]) {
    if expected_params.is_empty() {
        assert!(transformation.params.is_none());
        return;
    }

    let params = transformation.params.as_ref().expect("factory params");
    assert_eq!(params.len(), expected_params.len());
    for (key, value) in expected_params {
        assert_eq!(params.get(*key).map(String::as_str), Some(*value));
    }
}

pub(crate) fn assert_missing_parameter(
    result: Result<Transform, FactoryError>,
    expected_parameter: &str,
) {
    let error = result.expect_err("missing parameter should fail");
    assert!(matches!(
        error,
        FactoryError::MissingParameter(parameter) if parameter == expected_parameter
    ));
}

pub(crate) fn assert_invalid_parameter(
    result: Result<Transform, FactoryError>,
    expected_message: &str,
) {
    let error = result.expect_err("invalid parameter should fail");
    assert!(matches!(
        error,
        FactoryError::InvalidParameters(message) if message.contains(expected_message)
    ));
}
