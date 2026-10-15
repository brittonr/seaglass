use super::*;
use polars::df;
use polars::prelude::DataFrame;

const GENERATED_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<dataset>
  <metadata><column_count>2</column_count><row_count>2</row_count></metadata>
  <data>
    <row><name>Alice</name><age>30</age></row>
    <row><name>Bob</name><age null="true"/></row>
  </data>
</dataset>"#;
const EMPTY_METADATA_WITH_ROWS_XML: &str = r#"<dataset><metadata/><data><row><name>Alice</name><age>30</age></row><row><name>Bob</name><age>25</age></row></data></dataset>"#;
const MISSING_METADATA_XML: &str =
    r#"<dataset><data><row><name>Alice</name></row></data></dataset>"#;
const MISSING_DATA_XML: &str = r#"<dataset><metadata/></dataset>"#;
const EMPTY_COLUMNS_XML: &str = r#"<dataset><metadata/><data/></dataset>"#;
const DUPLICATE_COLUMN_XML: &str =
    r#"<dataset><metadata/><data><row><name>Alice</name><name>Ada</name></row></data></dataset>"#;
const INVALID_NULL_MARKER_XML: &str =
    r#"<dataset><metadata/><data><row><name null="false"/></row></data></dataset>"#;
const MALFORMED_XML: &str = r#"<dataset><metadata/><data><row><name>Alice</data></dataset>"#;
const WRONG_ROOT_XML: &str = r#"<root><metadata/><data/></root>"#;
const NAME_COLUMN: &str = "name";
const AGE_COLUMN: &str = "age";
const ALICE: &str = "Alice";
const BOB: &str = "Bob";
const AGE_THIRTY: &str = "30";
const AGE_TWENTY_FIVE: &str = "25";
const EXPECTED_ROW_COUNT: usize = 2;
const EXPECTED_COLUMN_COUNT: usize = 2;
const FIRST_ROW_INDEX: usize = 0;
const SECOND_ROW_INDEX: usize = 1;
const NAME_COLUMN_INDEX: usize = 0;
const AGE_COLUMN_INDEX: usize = 1;

#[test]
fn generated_table_parser_returns_ordered_facts() {
    let table = parse_generated_xml_table(GENERATED_XML).expect("generated XML should parse");
    let expected_columns = vec![NAME_COLUMN.to_string(), AGE_COLUMN.to_string()];

    assert_eq!(table.columns(), expected_columns.as_slice());
    assert_eq!(table.rows().len(), EXPECTED_ROW_COUNT);
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells().len(),
        EXPECTED_COLUMN_COUNT
    );
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells()[NAME_COLUMN_INDEX].column(),
        NAME_COLUMN
    );
    assert_eq!(
        table.rows()[FIRST_ROW_INDEX].cells()[NAME_COLUMN_INDEX].value(),
        Some(ALICE)
    );
    assert_eq!(
        table.rows()[SECOND_ROW_INDEX].cells()[AGE_COLUMN_INDEX].column(),
        AGE_COLUMN
    );
    assert_eq!(
        table.rows()[SECOND_ROW_INDEX].cells()[AGE_COLUMN_INDEX].value(),
        None
    );
}

#[test]
fn empty_metadata_with_rows_is_schema_compatible() {
    let table = parse_generated_xml_table(EMPTY_METADATA_WITH_ROWS_XML)
        .expect("empty metadata sentinel with generated rows should parse");

    assert_eq!(table.rows().len(), EXPECTED_ROW_COUNT);
    assert_eq!(table.columns().len(), EXPECTED_COLUMN_COUNT);
}

#[test]
fn generated_table_renderer_is_deterministic_and_round_trips_facts() {
    let table = table_fixture();

    let first_xml = render_generated_xml_table(&table).expect("table facts should render");
    let second_xml = render_generated_xml_table(&table).expect("table facts should render again");
    let parsed = parse_generated_xml_table(&first_xml).expect("rendered XML should parse");

    assert_eq!(first_xml, second_xml);
    assert!(first_xml.contains("<metadata>"));
    assert!(first_xml.contains("<data>"));
    assert!(first_xml.contains("null=\"true\""));
    assert_eq!(parsed, table);
}

#[test]
fn generated_loads_tabular_rows() {
    let dataframe =
        read_generated_xml_to_dataframe(GENERATED_XML).expect("generated XML should import");

    assert_eq!(dataframe.height(), EXPECTED_ROW_COUNT);
    assert_eq!(dataframe.width(), EXPECTED_COLUMN_COUNT);
    assert!(dataframe.column(NAME_COLUMN).is_ok());
    assert!(dataframe.column(AGE_COLUMN).is_ok());
}

#[test]
fn dataframe_exports_round_trip_shape() {
    let dataframe = df!(NAME_COLUMN => [ALICE, BOB], AGE_COLUMN => [AGE_THIRTY, AGE_TWENTY_FIVE])
        .expect("dataframe");

    let xml = dataframe_to_generated_xml(&dataframe).expect("XML should export");
    let round_tripped = read_generated_xml_to_dataframe(&xml).expect("exported XML should import");

    assert!(xml.contains("<dataset>"));
    assert!(xml.contains("<metadata>"));
    assert!(xml.contains("<data>"));
    assert_eq!(round_tripped.height(), EXPECTED_ROW_COUNT);
    assert_eq!(round_tripped.width(), EXPECTED_COLUMN_COUNT);
    assert!(round_tripped.column(NAME_COLUMN).is_ok());
    assert!(round_tripped.column(AGE_COLUMN).is_ok());
}

#[test]
fn malformed_xml_fails_closed() {
    let error = parse_generated_xml_table(MALFORMED_XML)
        .expect_err("malformed XML should not produce table facts");

    assert_error_has_message(error);
}

#[test]
fn wrong_root_fails_closed() {
    let error = parse_generated_xml_table(WRONG_ROOT_XML)
        .expect_err("wrong root should remain unsupported");

    assert_unsupported_shape(error, "unsupported");
}

#[test]
fn missing_metadata_fails_closed() {
    let error = parse_generated_xml_table(MISSING_METADATA_XML)
        .expect_err("generated XML without metadata should fail");

    assert_unsupported_shape(error, "unsupported");
}

#[test]
fn missing_data_fails_closed() {
    let error = parse_generated_xml_table(MISSING_DATA_XML)
        .expect_err("generated XML without data should fail");

    assert_unsupported_shape(error, "complete generated dataset");
}

#[test]
fn empty_columns_fail_closed() {
    let error = parse_generated_xml_table(EMPTY_COLUMNS_XML)
        .expect_err("generated XML without columns should fail");

    assert_unsupported_shape(error, "no columns");
}

#[test]
fn duplicate_row_columns_fail_closed() {
    let error = parse_generated_xml_table(DUPLICATE_COLUMN_XML)
        .expect_err("duplicate row columns should fail");

    assert_unsupported_shape(error, "duplicate columns");
}

#[test]
fn invalid_null_marker_fails_closed() {
    let error = parse_generated_xml_table(INVALID_NULL_MARKER_XML)
        .expect_err("invalid null marker should fail");

    assert_unsupported_shape(error, "null");
}

#[test]
fn render_rejects_duplicate_column_facts() {
    let table = GeneratedXmlTable {
        columns: vec![NAME_COLUMN.to_string(), NAME_COLUMN.to_string()],
        rows: Vec::new(),
    };

    let error =
        render_generated_xml_table(&table).expect_err("duplicate column facts should not render");

    assert_unsupported_shape(error, "duplicate columns");
}

#[test]
fn dataframe_export_rejects_unsupported_column_names() {
    let dataframe = df!("not a tag" => [ALICE]).expect("dataframe");

    let error = dataframe_to_generated_xml(&dataframe)
        .expect_err("unsupported XML element names should fail closed");

    assert_unsupported_shape(error, "column names");
}

#[test]
fn dataframe_export_rejects_empty_column_adapter_input() {
    let dataframe = DataFrame::default();

    let error = dataframe_to_generated_xml(&dataframe)
        .expect_err("empty DataFrame columns should fail before rendering");

    assert_unsupported_shape(error, "no columns");
}

#[test]
fn arbitrary_shape_fails_closed() {
    let error = read_generated_xml_to_dataframe("<root><item>Alice</item></root>")
        .expect_err("arbitrary XML should remain unsupported");

    assert_unsupported_shape(error, "unsupported");
}

fn table_fixture() -> GeneratedXmlTable {
    GeneratedXmlTable::new(
        vec![NAME_COLUMN.to_string(), AGE_COLUMN.to_string()],
        vec![
            GeneratedXmlRow::new(vec![
                GeneratedXmlCell::new(NAME_COLUMN, Some(ALICE.to_string())),
                GeneratedXmlCell::new(AGE_COLUMN, Some(AGE_THIRTY.to_string())),
            ]),
            GeneratedXmlRow::new(vec![
                GeneratedXmlCell::new(NAME_COLUMN, Some(BOB.to_string())),
                GeneratedXmlCell::new(AGE_COLUMN, None),
            ]),
        ],
    )
    .expect("fixture facts should be valid")
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the test helper must verify every generated XML error variant"
    )
)]
fn assert_error_has_message(error: GeneratedXmlError) {
    match error {
        GeneratedXmlError::UnsupportedShape(message)
        | GeneratedXmlError::Parse(message)
        | GeneratedXmlError::DataFrame(message) => assert!(!message.is_empty()),
    }
}

fn assert_unsupported_shape(error: GeneratedXmlError, expected_fragment: &str) {
    assert!(
        matches!(error, GeneratedXmlError::UnsupportedShape(message) if message.contains(expected_fragment))
    );
}
