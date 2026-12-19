#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Offline, source-derived oracles for the committed public dataset portfolio.
//! The source-specific CSV options use the public data-io parser; native file
//! imports use the same path loader as the pipeline executor.

use polars::prelude::{DataFrame, DataType};
use seaglass_data_io::csv::{read_csv_to_dataframe_with_config, CsvConfig};
use seaglass_pipeline::executor::data_loading::{load_data_from_file, DataFormat, DataLoadConfig};
use seaglass_pipeline::executor::transformations::row_ops::apply_filter_transformation;
use seaglass_sql::engine::SqlEngine;
use seaglass_types::pipeline::Transformation;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/data/public-sources")
        .join(name)
}

fn configured_csv(name: &str, config: &CsvConfig) -> Result<DataFrame, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(fixture(name))?;
    Ok(read_csv_to_dataframe_with_config(&text, config)?)
}

fn native_file(
    name: &str,
    format: DataFormat,
    has_header: bool,
    sheet: Option<&str>,
) -> Result<DataFrame, Box<dyn std::error::Error>> {
    let path = fixture(name);
    Ok(load_data_from_file(
        path.to_str().ok_or("fixture path must be UTF-8")?,
        &DataLoadConfig {
            format,
            has_header,
            csv_delimiter: b',',
            excel_sheet_name: sheet.map(str::to_owned),
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        },
    )?)
}

fn query(
    tables: &[(&str, &DataFrame)],
    sql: &str,
) -> Result<DataFrame, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    for (name, frame) in tables {
        engine.register_table(name, frame)?;
    }
    Ok(engine.execute_sql(sql)?)
}

fn number(frame: &DataFrame, name: &str) -> Result<i64, Box<dyn std::error::Error>> {
    assert_eq!(frame.height(), 1, "expected a single aggregate row");
    Ok(frame
        .column(name)?
        .cast(&DataType::Int64)?
        .i64()?
        .get(0)
        .ok_or("aggregate was null")?)
}

#[test]
fn penguins_preserve_quoted_commas_and_missing_measurements(
) -> Result<(), Box<dyn std::error::Error>> {
    let native = native_file(
        "palmer-penguins/penguins_raw.csv",
        DataFormat::Csv,
        true,
        None,
    )?;
    assert_eq!((native.height(), native.width()), (344, 17));
    assert_eq!(
        native.column("Stage")?.str()?.get(0),
        Some("Adult, 1 Egg Stage")
    );

    let parsed = configured_csv(
        "palmer-penguins/penguins_raw.csv",
        &CsvConfig {
            null_values: vec!["NA".into(), String::new()],
            schema_inference_rows: None,
            truncate_ragged_lines: false,
            ..Default::default()
        },
    )?;
    assert_eq!(parsed.column("Sex")?.null_count(), 11);
    let adelie = query(&[("penguins", &parsed)], "SELECT COUNT(*) AS n FROM penguins WHERE \"Species\" = 'Adelie Penguin (Pygoscelis adeliae)'")?;
    assert_eq!(number(&adelie, "n")?, 152);
    Ok(())
}

#[test]
fn automobile_headerless_missing_tokens_survive_sql() -> Result<(), Box<dyn std::error::Error>> {
    let cars = configured_csv(
        "uci-automobile/imports-85.data",
        &CsvConfig {
            has_header: false,
            null_values: vec!["?".into(), String::new()],
            schema_inference_rows: None,
            truncate_ragged_lines: false,
            ..Default::default()
        },
    )?;
    assert_eq!((cars.height(), cars.width()), (205, 26));
    assert_eq!(cars.column("column_1")?.null_count(), 41);
    assert_eq!(cars.column("column_25")?.null_count(), 4);
    let diesel = query(
        &[("cars", &cars)],
        "SELECT COUNT(*) AS n FROM cars WHERE column_3 = 'diesel'",
    )?;
    assert_eq!(number(&diesel, "n")?, 20);
    Ok(())
}

#[test]
fn wine_semicolon_parser_and_filter_keep_high_quality_rows(
) -> Result<(), Box<dyn std::error::Error>> {
    let wine = configured_csv(
        "uci-wine-quality/winequality-red.csv",
        &CsvConfig {
            separator_byte: b';',
            truncate_ragged_lines: false,
            schema_inference_rows: None,
            ..Default::default()
        },
    )?;
    assert_eq!((wine.height(), wine.width()), (1599, 12));
    let mut filter = Transformation::new("Filter", "", "");
    filter.enabled = true;
    filter.where_clause = Some("quality >= 7".to_owned());
    let selected = apply_filter_transformation(wine, &filter)?;
    assert_eq!(
        selected.height(),
        217,
        "199 quality-7 and 18 quality-8 wines"
    );
    let eight = query(
        &[("wine", &selected)],
        "SELECT COUNT(*) AS n FROM wine WHERE quality = 8",
    )?;
    assert_eq!(number(&eight, "n")?, 18);
    Ok(())
}

#[test]
fn vega_join_assigns_people_to_their_real_groups() -> Result<(), Box<dyn std::error::Error>> {
    let people = native_file("vega-lookup/lookup_people.csv", DataFormat::Csv, true, None)?;
    let groups = native_file("vega-lookup/lookup_groups.csv", DataFormat::Csv, true, None)?;
    let result = query(
        &[("people", &people), ("groups", &groups)],
        "SELECT p.name AS person_name, g.\"group\" AS cohort FROM people AS p JOIN groups AS g ON p.name = g.person ORDER BY person_name",
    )?;
    assert_eq!(result.height(), 9);
    let names = result.column("person_name")?.str()?;
    let cohorts = result.column("cohort")?.cast(&DataType::Int64)?;
    let cohorts = cohorts.i64()?;
    let pairs: Vec<_> = (0..result.height())
        .map(|row| (names.get(row), cohorts.get(row)))
        .collect();
    assert_eq!(
        pairs,
        vec![
            (Some("Alan"), Some(1)),
            (Some("Cole"), Some(3)),
            (Some("Fred"), Some(1)),
            (Some("George"), Some(1)),
            (Some("Nick"), Some(2)),
            (Some("Rick"), Some(3)),
            (Some("Steve"), Some(2)),
            (Some("Tom"), Some(3)),
            (Some("Will"), Some(2)),
        ]
    );
    Ok(())
}

#[test]
fn retail_native_excel_identifies_cancellations_and_net_units(
) -> Result<(), Box<dyn std::error::Error>> {
    let retail = native_file(
        "uci-online-retail/online-retail-sample.xlsx",
        DataFormat::Excel,
        true,
        Some("Online Retail"),
    )?;
    assert_eq!((retail.height(), retail.width()), (160, 8));
    let cancelled = query(
        &[("retail", &retail)],
        "SELECT InvoiceNo, Quantity FROM retail WHERE Quantity < 0 ORDER BY InvoiceNo",
    )?;
    let invoices = cancelled.column("InvoiceNo")?.str()?;
    let quantities = cancelled.column("Quantity")?.cast(&DataType::Int64)?;
    let quantities = quantities.i64()?;
    assert_eq!(cancelled.height(), 2);
    assert_eq!(
        (invoices.get(0), quantities.get(0)),
        (Some("C536379"), Some(-1))
    );
    assert_eq!(
        (invoices.get(1), quantities.get(1)),
        (Some("C536383"), Some(-1))
    );
    let units = query(
        &[("retail", &retail)],
        "SELECT SUM(Quantity) AS net_units FROM retail",
    )?;
    assert_eq!(number(&units, "net_units")?, 1915);
    Ok(())
}
