//! Dates and datetimes must reach xlsx and XML outputs as dates, not as the days
//! and ticks that frames store.

use std::fs;
use std::path::Path;

use calamine::{Data, Reader};
use polars::prelude::{DataFrame, DataType, NamedFrom, Series, TimeUnit};
use seaglass_pipeline::executor::data_format::{dataframe_to_xml, write_excel_file};
use seaglass_pipeline::executor::data_loading::{DataFormat, DataLoadConfig, load_data_from_file};
use seaglass_pipeline::executor::output_path_policy::RelativeOutputPath;
use tempfile::TempDir;

const JAN_5_2024_DAYS: i32 = 19_727;
const DEC_31_2023_DAYS: i32 = 19_722;
const JAN_5_2024_SERIAL: f64 = 45_296.0;
const DEC_31_2023_SERIAL: f64 = 45_291.0;
const TEN_THIRTY_MICROS: i64 = 1_704_450_600_000_000;
const LAST_SECOND_2023_MICROS: i64 = 1_704_067_199_000_000;
/// 1899-12-31 precedes the first date Excel can show.
const BEFORE_EXCEL_DAYS: i32 = -25_568;
const SECONDS_PER_DAY: f64 = 86_400.0;
const TEN_THIRTY_FRACTION: f64 = 0.4375;
const NINE_THIRTY_NANOS: i64 = 34_200_000_000_000;
const SERIAL_TOLERANCE: f64 = 1e-9;

fn dated_frame() -> DataFrame {
    let days = Series::new(
        "when".into(),
        [
            Some(JAN_5_2024_DAYS),
            Some(DEC_31_2023_DAYS),
            Some(BEFORE_EXCEL_DAYS),
            None,
        ],
    )
    .cast(&DataType::Date)
    .expect("date column");
    let instants = Series::new(
        "at".into(),
        [
            Some(TEN_THIRTY_MICROS),
            Some(LAST_SECOND_2023_MICROS),
            None,
            None,
        ],
    )
    .cast(&DataType::Datetime(TimeUnit::Microseconds, None))
    .expect("datetime column");
    DataFrame::new(4, vec![days.into(), instants.into()]).expect("dated frame")
}

/// Every value representable as an Excel date. The missing row sits in the middle
/// because a workbook does not keep trailing blank rows.
fn round_trip_frame() -> DataFrame {
    let days = Series::new(
        "when".into(),
        [Some(JAN_5_2024_DAYS), None, Some(DEC_31_2023_DAYS)],
    )
    .cast(&DataType::Date)
    .expect("date column");
    let instants = Series::new(
        "at".into(),
        [Some(TEN_THIRTY_MICROS), None, Some(LAST_SECOND_2023_MICROS)],
    )
    .cast(&DataType::Datetime(TimeUnit::Microseconds, None))
    .expect("datetime column");
    let clock = Series::new("clock".into(), [Some(NINE_THIRTY_NANOS), None, Some(0_i64)])
        .cast(&DataType::Time)
        .expect("time column");
    DataFrame::new(3, vec![days.into(), instants.into(), clock.into()]).expect("round-trip frame")
}

fn excel_load_config() -> DataLoadConfig {
    DataLoadConfig {
        format: DataFormat::Excel,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    }
}

fn scratch_dir() -> TempDir {
    let root = Path::new("target/tmp");
    fs::create_dir_all(root).expect("scratch root");
    tempfile::Builder::new()
        .tempdir_in(root)
        .expect("scratch directory")
}

/// Output paths must be relative to the working directory.
fn relative_output(dir: &TempDir, name: &str) -> RelativeOutputPath {
    let path = dir.path().join(name);
    let working_directory = std::env::current_dir().expect("working directory");
    let relative = path.strip_prefix(&working_directory).unwrap_or(&path);
    RelativeOutputPath::try_from(relative.to_string_lossy().into_owned()).expect("relative path")
}

fn serial(cell: Option<&Data>) -> Option<f64> {
    match cell {
        Some(Data::DateTime(value)) => Some(value.as_f64()),
        _ => None,
    }
}

#[test]
fn xlsx_output_stores_dates_and_datetimes_as_typed_cells() {
    let dir = scratch_dir();
    let path = relative_output(&dir, "dates.xlsx");
    let mut frame = dated_frame();

    write_excel_file(&mut frame, &path).expect("xlsx export");

    let mut workbook = calamine::open_workbook_auto(path.as_path()).expect("xlsx consumer");
    let range = workbook.worksheet_range("Sheet1").expect("worksheet");
    assert_eq!(serial(range.get((1, 0))), Some(JAN_5_2024_SERIAL));
    assert_eq!(serial(range.get((2, 0))), Some(DEC_31_2023_SERIAL));
    assert_eq!(
        serial(range.get((1, 1))),
        Some(JAN_5_2024_SERIAL + TEN_THIRTY_FRACTION)
    );
    let last_second = serial(range.get((2, 1))).expect("typed datetime");
    let expected = DEC_31_2023_SERIAL + (SECONDS_PER_DAY - 1.0) / SECONDS_PER_DAY;
    assert!(
        (last_second - expected).abs() < SERIAL_TOLERANCE,
        "{last_second}"
    );
    assert_eq!(
        range.get((4, 0)),
        None,
        "a row of missing dates writes no cells"
    );
}

#[test]
fn xlsx_output_writes_calendar_text_for_dates_excel_cannot_show() {
    let dir = scratch_dir();
    let path = relative_output(&dir, "early.xlsx");
    let mut frame = dated_frame();

    write_excel_file(&mut frame, &path).expect("xlsx export");

    let mut workbook = calamine::open_workbook_auto(path.as_path()).expect("xlsx consumer");
    let range = workbook.worksheet_range("Sheet1").expect("worksheet");
    assert_eq!(
        range.get((3, 0)),
        Some(&Data::String("1899-12-31".to_string())),
        "not the day count the frame stores"
    );
}

#[test]
fn xlsx_output_loads_back_with_the_same_temporal_types_and_values() {
    let dir = scratch_dir();
    let path = relative_output(&dir, "round-trip.xlsx");
    let mut frame = round_trip_frame();

    write_excel_file(&mut frame, &path).expect("xlsx export");
    let location = path.as_path().to_string_lossy().into_owned();
    let loaded = load_data_from_file(&location, &excel_load_config()).expect("xlsx import");

    assert_eq!(loaded.schema(), frame.schema());
    assert!(loaded.equals_missing(&frame), "{loaded:?}");
}

#[test]
fn xml_output_spells_dates_and_datetimes_as_calendar_text() {
    let xml = dataframe_to_xml(&mut dated_frame()).expect("xml export");

    assert!(xml.contains("<when>2024-01-05</when>"), "{xml}");
    assert!(xml.contains("<at>2024-01-05 10:30:00</at>"), "{xml}");
    assert!(!xml.contains("19727"), "the day count leaked: {xml}");
    assert!(
        !xml.contains("1704450600000000"),
        "the tick count leaked: {xml}"
    );
}
