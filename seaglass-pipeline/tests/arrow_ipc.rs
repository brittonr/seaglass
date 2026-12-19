//! Arrow IPC file-format coverage: native round trip through the public sink and loader,
//! format detection, and the refusal that names the format when bytes reach a CSV reader.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg(not(target_arch = "wasm32"))]

use polars::prelude::*;
use seaglass_pipeline::executor::data_format::write_arrow_file;
use seaglass_pipeline::executor::data_loading::{
    DataFormat, DataLoadConfig, DataLoader, PolarsDataLoader, load_csv_from_bytes,
};
use seaglass_pipeline::executor::output_path_policy::RelativeOutputPath;

const ARROW_FILE_NAME: &str = "roundtrip.arrow";

fn typed_frame() -> DataFrame {
    let day = Series::new("day".into(), &[0_i32, 1, 2])
        .cast(&DataType::Date)
        .expect("date column");
    let mut frame = df! {
        "id" => [1_i64, 2, 3],
        "ratio" => [1.5_f64, 2.25, 3.5],
        "name" => ["ada", "grace", "edsger"],
        "ok" => [true, false, true],
        "note" => [Some("x"), None, Some("z")],
    }
    .expect("typed frame");
    frame.with_column(day.into()).expect("date column");
    frame
}

fn arrow_bytes(frame: &DataFrame) -> Vec<u8> {
    let mut buffer = Vec::new();
    IpcWriter::new(&mut buffer)
        .finish(&mut frame.clone())
        .expect("encode Arrow IPC");
    buffer
}

#[test]
fn arrow_ipc_round_trip_preserves_dtypes_and_nulls() -> Result<(), String> {
    let relative_dir = format!("target/arrow-ipc-fixture-{}", std::process::id());
    std::fs::create_dir_all(&relative_dir).map_err(|error| error.to_string())?;
    let relative_text = format!("{relative_dir}/{ARROW_FILE_NAME}");
    let path = std::env::current_dir()
        .map_err(|error| error.to_string())?
        .join(&relative_text);
    let mut frame = typed_frame();
    let relative =
        RelativeOutputPath::try_from(relative_text.as_str()).map_err(|error| format!("output path: {error}"))?;
    write_arrow_file(&mut frame, &relative, false).map_err(|error| error.to_string())?;
    assert!(path.exists(), "Arrow IPC file is written");

    let loader = PolarsDataLoader;
    let config = DataLoadConfig {
        format: DataFormat::Arrow,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    };
    let loaded = loader
        .load_data_from_path(&path.to_string_lossy(), &config)
        .map_err(|error| error.to_string())?;

    assert_eq!(loaded.get_column_names(), frame.get_column_names());
    assert_eq!(loaded.height(), 3);
    for name in ["id", "ratio", "name", "ok", "day", "note"] {
        let original = frame.column(name).map_err(|error| error.to_string())?;
        let read = loaded.column(name).map_err(|error| error.to_string())?;
        assert_eq!(read.dtype(), original.dtype(), "{name} dtype");
        assert!(
            read.as_materialized_series()
                .equals_missing(original.as_materialized_series()),
            "{name} values including nulls"
        );
    }
    assert!(
        loaded
            .column("note")
            .map_err(|error| error.to_string())?
            .as_materialized_series()
            .null_count()
            > 0,
        "the null survives the round trip"
    );
    std::fs::remove_dir_all(&relative_dir).ok();
    Ok(())
}

#[test]
fn arrow_paths_are_recognized_as_a_native_output_format() {
    for format in ["arrow", "ipc", "feather"] {
        let parsed = DataFormat::from_config_string(format).expect("format parses");
        assert_eq!(parsed.as_str(), "Arrow IPC", "{format}");
    }
    assert!(matches!(
        DataFormat::from_extension("data.feather"),
        Some(DataFormat::Arrow)
    ));
    assert_eq!(DataFormat::Arrow.as_str(), "Arrow IPC");
}

#[test]
fn a_csv_reader_names_an_arrow_file_instead_of_publishing_bytes() -> Result<(), String> {
    let bytes = arrow_bytes(&df! { "x" => [1_i64] }.map_err(|error| error.to_string())?);
    assert!(bytes.starts_with(b"ARROW1"), "the fixture is real Arrow IPC");
    let error = load_csv_from_bytes(&bytes, true).expect_err("binary input is refused");
    assert!(
        error.to_string().contains("set input_format = \"arrow\""),
        "unexpected diagnostic: {error}"
    );
    Ok(())
}
