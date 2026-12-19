use super::*;
use polars::prelude::{Column, DataType, TimeUnit};

const EXCEL_FIXTURE: &[u8] = include_bytes!("../../tests/fixtures/simple.xlsx");

fn limits_with_small_budget() -> ExcelImportLimits {
    ExcelImportLimits {
        max_workbook_mib: DEFAULT_EXCEL_WORKBOOK_MAX_MIB,
        max_sheets: DEFAULT_EXCEL_MAX_SHEETS,
        max_rows: DEFAULT_EXCEL_MAX_ROWS,
        max_columns: DEFAULT_EXCEL_MAX_COLUMNS,
        max_cells: DEFAULT_EXCEL_MAX_CELLS,
        max_cell_bytes: DEFAULT_EXCEL_MAX_CELL_BYTES,
    }
}

#[test]
fn buffer_import_allows_default_limits() {
    let dataframe = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, ExcelImportLimits::default())
        .expect("fixture should import within default limits");

    assert_eq!(dataframe.height(), 1);
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn buffer_import_rejects_workbook_byte_budget_before_parse() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_workbook_mib = 0;

    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("oversized workbook should be rejected");

    assert!(error.to_string().contains("workbook byte budget exceeded"));
}

#[test]
fn buffer_import_rejects_row_budget_before_dataframe_build() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_rows = 1;

    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("row budget should be rejected before dataframe build");

    assert!(error.to_string().contains("row budget exceeded"));
}

#[test]
fn path_import_rejects_workbook_byte_budget_before_open() {
    let directory = tempfile::tempdir().expect("tempdir should be created");
    let input = directory.path().join("simple.xlsx");
    std::fs::write(&input, EXCEL_FIXTURE).expect("fixture should write");
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_workbook_mib = 0;

    let error = read_excel_to_dataframe_with_limits(
        input.to_str().expect("path should be utf-8"),
        None,
        excel_budget,
    )
    .expect_err("oversized workbook should be rejected");

    assert!(error.to_string().contains("workbook byte budget exceeded"));
}

#[test]
fn xlsx_preflight_rejects_forged_expanded_zip_entry_before_calamine() {
    let mut forged = EXCEL_FIXTURE.to_vec();
    let central_header = forged.windows(4).position(|window| window == b"PK\x01\x02")
        .expect("fixture must have ZIP central directory");
    forged[central_header + 24..central_header + 28]
        .copy_from_slice(&(128u32 * 1_048_576 + 1).to_le_bytes());
    let error = read_excel_from_buffer(&forged)
        .expect_err("forged ZIP entry claiming >128 MiB must fail before inflate");
    assert!(error.to_string().contains("expanded-byte budget"));
}

#[test]
fn workbook_import_preserves_nullable_numeric_and_text_columns() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    {
        let sheet = workbook.add_worksheet();
        for (column, name) in [
            (0, "id"), (1, "count"), (2, "amount"), (3, "label"), (4, "blank"),
        ] {
            sheet.write_string(0, column, name).unwrap();
        }
        for row in 1..=4 {
            sheet.write_number(row, 0, f64::from(row)).unwrap();
        }
        for (row, column, value) in [
            (2, 1, 10.0),
            (3, 1, 0.0),
            (4, 1, -3.0),
            (1, 2, 2.5),
            (3, 2, 0.0),
            (4, 2, -1.25),
        ] {
            sheet.write_number(row, column, value).unwrap();
        }
        sheet.write_string(1, 3, "Ada").unwrap();
        sheet.write_string(4, 3, "  ").unwrap();
    }
    let bytes = workbook.save_to_buffer().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("nullable.xlsx");
    std::fs::write(&input, &bytes).unwrap();
    for dataframe in [
        read_excel_from_buffer(&bytes).unwrap(),
        read_excel_to_dataframe(input.to_str().unwrap(), None).unwrap(),
    ] {
        assert_eq!(dataframe.shape(), (4, 5));
        let count = dataframe.column("count").unwrap().i64().unwrap();
        assert_eq!(
            count.iter().collect::<Vec<_>>(),
            [None, Some(10), Some(0), Some(-3)]
        );
        let amount = dataframe.column("amount").unwrap().f64().unwrap();
        assert_eq!(
            amount.iter().collect::<Vec<_>>(),
            [Some(2.5), None, Some(0.0), Some(-1.25)]
        );
        let label = dataframe.column("label").unwrap().str().unwrap();
        assert_eq!(
            label.iter().collect::<Vec<_>>(),
            [Some("Ada"), None, None, Some("  ")]
        );
        let blank = dataframe.column("blank").unwrap().str().unwrap();
        assert_eq!(blank.iter().collect::<Vec<_>>(), [None; 4]);
    }
}

#[test]
fn sparse_excel_values_preserve_integer_bounds_and_literal_empty_text() {
    use calamine::Data;

    let rows = vec![
        ["wide", "within", "text"]
            .map(|name| Data::String(name.into()))
            .to_vec(),
        vec![
            Data::Float(9_223_372_036_854_775_808.0),
            Data::Float(-9_223_372_036_854_775_808.0),
            Data::String("42".into()),
        ],
        Vec::new(),
        vec![
            Data::Int(i64::MIN),
            Data::Int(i64::MAX),
            Data::String(String::new()),
        ],
        vec![
            Data::Float(-9_223_372_036_854_777_856.0),
            Data::Float(0.0),
            Data::String("  ".into()),
        ],
    ];
    let dataframe = build(&rows);
    let wide = dataframe.column("wide").unwrap().f64().unwrap();
    assert_eq!(
        wide.iter().collect::<Vec<_>>(),
        [
            Some(9_223_372_036_854_775_808.0),
            None,
            Some(-9_223_372_036_854_775_808.0),
            Some(-9_223_372_036_854_777_856.0),
        ]
    );
    let within = dataframe.column("within").unwrap().i64().unwrap();
    assert_eq!(
        within.iter().collect::<Vec<_>>(),
        [Some(i64::MIN), None, Some(i64::MAX), Some(0)]
    );
    let text = dataframe.column("text").unwrap().str().unwrap();
    assert_eq!(
        text.iter().collect::<Vec<_>>(),
        [Some("42"), None, Some(""), Some("  ")]
    );
}

/// Builds a frame from in-memory rows, ignoring the error-cell report.
fn build(rows: &[Vec<calamine::Data>]) -> polars::prelude::DataFrame {
    table::build_dataframe(rows).unwrap().0
}

fn excel_date(serial: f64, is_1904: bool) -> calamine::Data {
    calamine::Data::DateTime(calamine::ExcelDateTime::new(
        serial,
        calamine::ExcelDateTimeType::DateTime,
        is_1904,
    ))
}

fn excel_duration(serial: f64) -> calamine::Data {
    let kind = calamine::ExcelDateTimeType::TimeDelta;
    calamine::Data::DateTime(calamine::ExcelDateTime::new(serial, kind, false))
}

/// Days since the Unix epoch behind a `Date` column.
fn day_numbers(column: &Column) -> Vec<Option<i32>> {
    let days = column.cast(&DataType::Int32).unwrap();
    days.i32().unwrap().iter().collect()
}

/// The `Int64` ticks behind a `Datetime` (microseconds) or `Time` (nanoseconds) column.
fn tick_counts(column: &Column) -> Vec<Option<i64>> {
    let ticks = column.cast(&DataType::Int64).unwrap();
    ticks.i64().unwrap().iter().collect()
}

#[test]
fn typed_excel_dates_become_polars_dates_and_datetimes() {
    use calamine::Data;

    let rows = vec![
        ["day", "stamp", "mixed", "span"]
            .map(|name| Data::String(name.into()))
            .to_vec(),
        vec![
            excel_date(45_296.0, false),
            excel_date(45_296.0 + 0.4375, false),
            excel_date(45_296.0, false),
            excel_duration(1.5),
        ],
        vec![
            Data::Empty,
            Data::Empty,
            Data::String("n/a".into()),
            excel_duration(0.25),
        ],
        vec![
            excel_date(45_291.0, false),
            excel_date(45_291.0 + 86_399.0 / 86_400.0, false),
            Data::Empty,
            Data::Empty,
        ],
    ];

    let dataframe = build(&rows);

    let day = dataframe.column("day").unwrap();
    assert_eq!(day.dtype(), &DataType::Date);
    assert_eq!(day_numbers(day), [Some(19_727), None, Some(19_722)]);
    let stamp = dataframe.column("stamp").unwrap();
    assert_eq!(
        stamp.dtype(),
        &DataType::Datetime(TimeUnit::Microseconds, None)
    );
    assert_eq!(
        tick_counts(stamp),
        [
            Some(1_704_450_600_000_000),
            None,
            Some(1_704_067_199_000_000)
        ],
        "rounded to the millisecond Excel displays"
    );
    let mixed = dataframe.column("mixed").unwrap();
    assert_eq!(mixed.dtype(), &DataType::String);
    let span = dataframe.column("span").unwrap();
    assert_eq!(span.dtype(), &DataType::Duration(TimeUnit::Microseconds));
    assert_eq!(
        tick_counts(span),
        [Some(129_600_000_000), Some(21_600_000_000), None]
    );
}

#[test]
fn typed_excel_dates_in_the_1904_system_keep_their_calendar_day() {
    // 2024-01-05 is 43,834 days after 1904-01-01.
    let rows = vec![
        vec![calamine::Data::String("day".into())],
        vec![excel_date(43_834.0, true)],
    ];

    let dataframe = build(&rows);

    let day = dataframe.column("day").unwrap();
    assert_eq!(day.dtype(), &DataType::Date);
    assert_eq!(day_numbers(day), [Some(19_727)]);
}

#[test]
fn typed_excel_times_of_day_become_polars_times() {
    let rows = vec![
        vec![calamine::Data::String("clock".into())],
        vec![excel_date(34_200.0 / 86_400.0, false)],
        vec![calamine::Data::Empty],
        vec![excel_date(0.0, false)],
        vec![excel_date(86_399.999 / 86_400.0, false)],
    ];

    let dataframe = build(&rows);

    let clock = dataframe.column("clock").unwrap();
    assert_eq!(clock.dtype(), &DataType::Time);
    assert_eq!(
        tick_counts(clock),
        [
            Some(34_200_000_000_000),
            None,
            Some(0),
            Some(86_399_999_000_000)
        ]
    );
}

#[test]
fn times_mixed_with_dates_load_as_calendar_text() {
    let rows = vec![
        vec![calamine::Data::String("when".into())],
        vec![excel_date(0.5, false)],
        vec![excel_date(45_296.0, false)],
    ];

    let dataframe = build(&rows);

    let when = dataframe.column("when").unwrap();
    assert_eq!(when.dtype(), &DataType::String);
    let text = when.str().unwrap();
    assert_eq!(
        text.iter().collect::<Vec<_>>(),
        [Some("12:00:00"), Some("2024-01-05")]
    );
}

#[test]
fn typed_dates_among_text_read_as_calendar_text() {
    let rows = vec![
        vec![calamine::Data::String("when".into())],
        vec![excel_date(45_296.0, false)],
        vec![calamine::Data::String("n/a".into())],
        vec![excel_date(45_296.0 + 0.4375, false)],
        vec![calamine::Data::Empty],
    ];

    let dataframe = build(&rows);

    let when = dataframe.column("when").unwrap();
    assert_eq!(when.dtype(), &DataType::String);
    let text = when.str().unwrap();
    assert_eq!(
        text.iter().collect::<Vec<_>>(),
        [
            Some("2024-01-05"),
            Some("n/a"),
            Some("2024-01-05 10:30:00"),
            None
        ]
    );
}

#[test]
fn typed_dates_in_the_header_row_name_their_columns_as_calendar_text() {
    let rows = vec![
        vec![
            excel_date(45_292.0, false),
            calamine::Data::String("total".into()),
        ],
        vec![calamine::Data::Int(1), calamine::Data::Int(2)],
    ];

    let dataframe = build(&rows);

    let names: Vec<&str> = dataframe
        .get_column_names()
        .into_iter()
        .map(|name| name.as_str())
        .collect();
    assert_eq!(names, ["2024-01-01", "total"]);
}

#[test]
fn excel_serials_outside_the_calendar_keep_the_column_as_text() {
    // A workbook is untrusted input: no serial may panic the importer.
    let serials = [
        f64::MAX,
        f64::MIN,
        -1e30,
        1e300,
        f64::INFINITY,
        f64::NAN,
        -1.0,
        3_000_000.0,
    ];
    for serial in serials {
        let rows = vec![
            vec![calamine::Data::String("when".into())],
            vec![excel_date(serial, false)],
        ];

        let dataframe = build(&rows);

        let when = dataframe.column("when").unwrap();
        assert_eq!(when.dtype(), &DataType::String, "serial {serial}");
    }
}

#[test]
fn temporal_cells_written_by_the_sinks_read_back_with_the_same_types() {
    use polars::prelude::AnyValue;

    let formats = crate::sink::ExcelTemporalFormats::default();
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    for (column, name) in (0_u16..).zip(["day", "stamp", "clock"]) {
        sheet.write_string(0, column, name).unwrap();
    }
    let at = |ticks| AnyValue::Datetime(ticks, TimeUnit::Microseconds, None);
    let rows = [
        [
            AnyValue::Date(19_727),
            at(1_704_450_600_000_000),
            AnyValue::Time(34_200_000_000_000),
        ],
        [
            AnyValue::Date(19_722),
            at(1_704_067_199_000_000),
            AnyValue::Time(0),
        ],
    ];
    for (values, row) in rows.iter().zip(1_u32..) {
        for (value, column) in values.iter().zip(0_u16..) {
            assert!(formats.write(sheet, (row, column), value).unwrap());
        }
    }
    let buffer = workbook.save_to_buffer().unwrap();

    let dataframe =
        read_excel_from_buffer_with_limits(&buffer, ExcelImportLimits::default()).unwrap();

    let day = dataframe.column("day").unwrap();
    assert_eq!(day.dtype(), &DataType::Date);
    assert_eq!(day_numbers(day), [Some(19_727), Some(19_722)]);
    let stamp = dataframe.column("stamp").unwrap();
    assert_eq!(
        stamp.dtype(),
        &DataType::Datetime(TimeUnit::Microseconds, None)
    );
    assert_eq!(
        tick_counts(stamp),
        [Some(1_704_450_600_000_000), Some(1_704_067_199_000_000)]
    );
    let clock = dataframe.column("clock").unwrap();
    assert_eq!(clock.dtype(), &DataType::Time);
    assert_eq!(tick_counts(clock), [Some(34_200_000_000_000), Some(0)]);
}

#[test]
fn path_import_skips_single_cell_titles_like_buffer_imports() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(0, 0, "Monthly report").unwrap();
    sheet.write_string(2, 0, "name").unwrap();
    sheet.write_string(2, 1, "amount").unwrap();
    sheet.write_string(3, 0, "Ada").unwrap();
    sheet.write_number(3, 1, 7.0).unwrap();
    sheet.write_string(4, 0, "Grace").unwrap();
    sheet.write_number(4, 1, 9.5).unwrap();
    let bytes = workbook.save_to_buffer().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("titled.xlsx");
    std::fs::write(&input, &bytes).unwrap();

    for dataframe in [
        read_excel_from_buffer(&bytes).unwrap(),
        read_excel_to_dataframe(input.to_str().unwrap(), None).unwrap(),
    ] {
        assert_eq!(dataframe.shape(), (2, 2));
        let names = dataframe.column("name").unwrap().str().unwrap();
        assert_eq!(names.iter().collect::<Vec<_>>(), [Some("Ada"), Some("Grace")]);
        let amounts = dataframe.column("amount").unwrap().f64().unwrap();
        assert_eq!(amounts.iter().collect::<Vec<_>>(), [Some(7.0), Some(9.5)]);
    }
}

#[test]
fn single_column_workbook_import_preserves_header_and_null_rows() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(0, 0, "id").unwrap();
    sheet.write_number(1, 0, 10.0).unwrap();
    sheet.write_number(3, 0, -3.0).unwrap();
    let bytes = workbook.save_to_buffer().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("single-column.xlsx");
    std::fs::write(&input, &bytes).unwrap();

    for dataframe in [
        read_excel_from_buffer(&bytes).unwrap(),
        read_excel_to_dataframe(input.to_str().unwrap(), None).unwrap(),
    ] {
        assert_eq!(dataframe.shape(), (3, 1));
        let values = dataframe.column("id").unwrap().i64().unwrap();
        assert_eq!(
            values.iter().collect::<Vec<_>>(),
            [Some(10), None, Some(-3)]
        );
    }
}

#[test]
fn buffer_import_skips_single_cell_titles_in_wider_sheets() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(0, 0, "Monthly report").unwrap();
    sheet.write_string(2, 0, "name").unwrap();
    sheet.write_string(2, 1, "amount").unwrap();
    sheet.write_string(3, 0, "Ada").unwrap();
    sheet.write_number(3, 1, 7.0).unwrap();
    let bytes = workbook.save_to_buffer().unwrap();
    let dataframe = read_excel_from_buffer(&bytes).unwrap();

    assert_eq!(dataframe.shape(), (1, 2));
    assert_eq!(
        dataframe.column("name").unwrap().str().unwrap().get(0),
        Some("Ada")
    );
    assert_eq!(
        dataframe.column("amount").unwrap().i64().unwrap().get(0),
        Some(7)
    );
}

#[test]
fn empty_xlsx_workbook_returns_an_import_error() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    workbook.add_worksheet();
    let bytes = workbook.save_to_buffer().unwrap();
    let error = read_excel_from_buffer(&bytes).expect_err("an empty worksheet must be rejected");

    assert!(matches!(error, polars::prelude::PolarsError::ComputeError(_)));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn truncated_xls_buffers_return_import_errors_instead_of_panicking() {
    let bytes = crate::sink::encode_biff8_dataframe(&crate::TabularDataFrame::empty(), None).unwrap();
    let step = (bytes.len() / 32).max(1);
    for length in (0..bytes.len()).step_by(step) {
        let prefix = bytes[..length].to_vec();
        let outcome = std::panic::catch_unwind(move || read_excel_from_buffer(&prefix));
        assert!(
            outcome.is_ok(),
            "truncated XLS buffer of {length} bytes must return an error, not panic"
        );
        assert!(
            outcome.unwrap().is_err(),
            "truncated XLS buffer of {length} bytes must not import"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn xls_path_import_honors_the_requested_sheet() {
    let bytes = crate::sink::encode_biff8_dataframe(&crate::TabularDataFrame::empty(), None).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("sheets.xls");
    std::fs::write(&input, &bytes).unwrap();
    let path = input.to_str().unwrap();

    let selected = read_excel_to_dataframe(path, Some("data"))
        .expect_err("an empty worksheet still reports missing data");
    assert!(
        !selected.to_string().contains("not found"),
        "the existing sheet name must resolve: {selected}"
    );
    let error = read_excel_to_dataframe(path, Some("Missing"))
        .expect_err("an unknown sheet name must be rejected");
    let message = error.to_string();
    assert!(message.contains("Sheet 'Missing' not found"), "{message}");
    assert!(message.contains("available sheets: 'Data'"), "{message}");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn xlsx_path_import_lists_available_sheets_for_a_missing_sheet() {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Data").unwrap();
    sheet.write_string(0, 0, "id").unwrap();
    sheet.write_number(1, 0, 1.0).unwrap();
    let bytes = workbook.save_to_buffer().unwrap();
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("sheets.xlsx");
    std::fs::write(&input, &bytes).unwrap();
    let path = input.to_str().unwrap();

    let error = read_excel_to_dataframe(path, Some("Missing"))
        .expect_err("an unknown sheet name must be rejected");
    let message = error.to_string();
    assert!(
        message.contains("Worksheet 'Missing' not found"),
        "{message}"
    );
    assert!(message.contains("available sheets: 'Data'"), "{message}");

    let selected = read_excel_to_dataframe(path, Some("data")).expect("the named sheet reads case-insensitively");
    assert_eq!(selected.height(), 1);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn empty_xls_workbook_returns_an_import_error() {
    let bytes = crate::sink::encode_biff8_dataframe(&crate::TabularDataFrame::empty(), None).unwrap();
    let error = read_excel_from_buffer(&bytes).expect_err("an empty worksheet must be rejected");

    assert!(matches!(error, polars::prelude::PolarsError::ComputeError(_)));
}

#[test]
fn zero_row_budget_returns_an_import_error() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_rows = 0;
    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("a zero row budget must reject a nonempty worksheet");

    assert!(matches!(error, polars::prelude::PolarsError::ComputeError(_)));
}

#[test]
fn zero_column_budget_returns_an_import_error() {
    let mut excel_budget = limits_with_small_budget();
    excel_budget.max_columns = 0;
    let error = read_excel_from_buffer_with_limits(EXCEL_FIXTURE, excel_budget)
        .expect_err("a zero column budget must reject a nonempty worksheet");

    assert!(matches!(error, polars::prelude::PolarsError::ComputeError(_)));
}

/// Days between the 1900 and 1904 date-system epochs.
const DAYS_1900_TO_1904: f64 = 1_462.0;

/// Marks a workbook written by `rust_xlsxwriter` as using the 1904 date system,
/// which the writer cannot set itself.
fn with_1904_date_system(xlsx: &[u8]) -> Vec<u8> {
    use std::io::{Read, Write};
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap();
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_string();
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).unwrap();
        if name == "xl/workbook.xml" {
            let text = String::from_utf8(contents).unwrap();
            assert!(text.contains("<workbookPr"), "{text}");
            contents = text
                .replacen("<workbookPr", "<workbookPr date1904=\"1\"", 1)
                .into_bytes();
        }
        writer.start_file(name, options).unwrap();
        writer.write_all(&contents).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// A worksheet with blanks, booleans, dates, date-times, times, durations, error
/// cells, integers out of the `Int64` range, and a genuinely mixed column.
///
/// Date serials are written for the requested date system so every system
/// spells the same calendar days.
fn typed_cells_workbook(is_1904: bool) -> Vec<u8> {
    use rust_xlsxwriter::{Format, Formula, Workbook};

    let offset = if is_1904 { DAYS_1900_TO_1904 } else { 0.0 };
    let day_format = Format::new().set_num_format("yyyy-mm-dd");
    let stamp_format = Format::new().set_num_format("yyyy-mm-dd hh:mm:ss");
    let clock_format = Format::new().set_num_format("hh:mm:ss");
    let span_format = Format::new().set_num_format("[h]:mm:ss");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let headers = ["flag", "day", "stamp", "clock", "span", "count", "wide", "mixed"];
    for (column, name) in (0_u16..).zip(headers) {
        sheet.write_string(0, column, name).unwrap();
    }
    // Row 1.
    sheet.write_boolean(1, 0, true).unwrap();
    sheet.write_number_with_format(1, 1, 45_296.0 - offset, &day_format).unwrap();
    sheet.write_number_with_format(1, 2, 45_296.437_5 - offset, &stamp_format).unwrap();
    sheet.write_number_with_format(1, 3, 0.375, &clock_format).unwrap();
    sheet.write_number_with_format(1, 4, 1.5, &span_format).unwrap();
    sheet.write_number(1, 5, 7.0).unwrap();
    sheet.write_number(1, 6, 1e19).unwrap();
    sheet.write_boolean(1, 7, true).unwrap();
    // Row 2: blank except an error count, an in-range wide value, and a number.
    sheet
        .write_formula(2, 5, Formula::new("=1/0").set_result("#DIV/0!"))
        .unwrap();
    sheet.write_number(2, 6, 2.0).unwrap();
    sheet.write_number(2, 7, 3.0).unwrap();
    // Row 3.
    sheet.write_boolean(3, 0, false).unwrap();
    sheet.write_number_with_format(3, 1, 45_291.0 - offset, &day_format).unwrap();
    let late = 45_291.0 + 86_399.0 / 86_400.0 - offset;
    sheet.write_number_with_format(3, 2, late, &stamp_format).unwrap();
    sheet
        .write_formula(3, 3, Formula::new("=NA()").set_result("#N/A"))
        .unwrap();
    sheet.write_number_with_format(3, 4, 0.25, &span_format).unwrap();
    sheet.write_number(3, 6, -2.0).unwrap();
    sheet.write_string(3, 7, "x").unwrap();
    // Row 4.
    sheet
        .write_formula(4, 0, Formula::new("=NA()").set_result("#N/A"))
        .unwrap();
    sheet.write_number_with_format(4, 3, 0.5, &clock_format).unwrap();
    sheet.write_number(4, 5, -3.0).unwrap();
    let bytes = workbook.save_to_buffer().unwrap();
    if is_1904 {
        with_1904_date_system(&bytes)
    } else {
        bytes
    }
}

fn assert_typed_cells_frame(dataframe: &polars::prelude::DataFrame, label: &str) {
    assert_eq!(dataframe.shape(), (4, 8), "{label}");
    let flag = dataframe.column("flag").unwrap();
    assert_eq!(flag.dtype(), &DataType::Boolean, "{label}");
    assert_eq!(
        flag.bool().unwrap().iter().collect::<Vec<_>>(),
        [Some(true), None, Some(false), None],
        "{label}"
    );
    let day = dataframe.column("day").unwrap();
    assert_eq!(day.dtype(), &DataType::Date, "{label}");
    assert_eq!(day_numbers(day), [Some(19_727), None, Some(19_722), None], "{label}");
    let stamp = dataframe.column("stamp").unwrap();
    assert_eq!(
        stamp.dtype(),
        &DataType::Datetime(TimeUnit::Microseconds, None),
        "{label}"
    );
    assert_eq!(
        tick_counts(stamp),
        [Some(1_704_450_600_000_000), None, Some(1_704_067_199_000_000), None],
        "{label}"
    );
    let clock = dataframe.column("clock").unwrap();
    assert_eq!(clock.dtype(), &DataType::Time, "{label}");
    assert_eq!(
        tick_counts(clock),
        [Some(32_400_000_000_000), None, None, Some(43_200_000_000_000)],
        "{label}"
    );
    let span = dataframe.column("span").unwrap();
    assert_eq!(span.dtype(), &DataType::Duration(TimeUnit::Microseconds), "{label}");
    assert_eq!(
        tick_counts(span),
        [Some(129_600_000_000), None, Some(21_600_000_000), None],
        "{label}"
    );
    let count = dataframe.column("count").unwrap();
    assert_eq!(
        count.i64().unwrap().iter().collect::<Vec<_>>(),
        [Some(7), None, None, Some(-3)],
        "{label}"
    );
    let wide = dataframe.column("wide").unwrap();
    assert_eq!(
        wide.f64().unwrap().iter().collect::<Vec<_>>(),
        [Some(1e19), Some(2.0), Some(-2.0), None],
        "{label}: 1e19 is integral but outside Int64, so the column stays Float64"
    );
    let mixed = dataframe.column("mixed").unwrap();
    assert_eq!(
        mixed.str().unwrap().iter().collect::<Vec<_>>(),
        [Some("true"), Some("3"), Some("x"), None],
        "{label}"
    );
}

#[test]
fn generated_workbooks_load_typed_nullable_columns_in_both_date_systems() {
    let expected_errors = ["flag", "clock", "count"].map(|column| ExcelColumnErrorCells {
        column: column.to_string(),
        count: 1,
    });
    for is_1904 in [false, true] {
        let bytes = typed_cells_workbook(is_1904);
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("typed.xlsx");
        std::fs::write(&input, &bytes).unwrap();
        let imports = [
            (
                "buffer",
                read_excel_from_buffer_with_report(&bytes, ExcelImportLimits::default()),
            ),
            (
                "path",
                read_excel_to_dataframe_with_report(
                    input.to_str().unwrap(),
                    None,
                    ExcelImportLimits::default(),
                ),
            ),
        ];
        for (api, import) in imports {
            let label = format!("{api} import, 1904 date system: {is_1904}");
            let (dataframe, report) = import.unwrap();
            assert_typed_cells_frame(&dataframe, &label);
            assert_eq!(report.error_cells, expected_errors, "{label}");
            assert_eq!(report.total_error_cells(), 3, "{label}");
        }
    }
}

#[test]
fn error_cells_load_as_nulls_in_text_and_all_error_columns() {
    use calamine::{CellErrorType, Data};

    let rows = vec![
        ["note", "broken"].map(|name| Data::String(name.into())).to_vec(),
        vec![Data::String("ok".into()), Data::Error(CellErrorType::Ref)],
        vec![Data::Error(CellErrorType::Value), Data::Empty],
        vec![Data::Int(4), Data::Error(CellErrorType::Div0)],
    ];

    let (dataframe, report) = table::build_dataframe(&rows).unwrap();

    let note = dataframe.column("note").unwrap().str().unwrap();
    assert_eq!(note.iter().collect::<Vec<_>>(), [Some("ok"), None, Some("4")]);
    let broken = dataframe.column("broken").unwrap();
    assert_eq!(broken.dtype(), &DataType::String);
    assert_eq!(broken.null_count(), 3);
    let counts: Vec<(&str, usize)> = report
        .error_cells
        .iter()
        .map(|column| (column.column.as_str(), column.count))
        .collect();
    assert_eq!(counts, [("note", 1), ("broken", 2)]);
}

#[test]
fn kinds_of_value_never_merge_into_one_typed_column() {
    use calamine::Data;

    let pairs = [
        (Data::Bool(true), Data::Int(1)),
        (excel_duration(0.5), excel_date(0.5, false)),
        (excel_duration(0.5), Data::Float(0.5)),
        (excel_date(45_296.0, false), Data::Int(45_296)),
        (Data::Bool(false), excel_date(45_296.0, false)),
    ];
    for (first, second) in pairs {
        let label = format!("{first:?} then {second:?}");
        let rows = vec![vec![Data::String("value".into())], vec![first], vec![second]];

        let dataframe = build(&rows);

        let value = dataframe.column("value").unwrap();
        assert_eq!(value.dtype(), &DataType::String, "{label}");
        assert_eq!(value.null_count(), 0, "{label}");
    }
}

#[test]
fn iso_cells_load_as_dates_times_and_durations() {
    use calamine::Data;

    let rows = vec![
        ["day", "stamp", "clock", "span"]
            .map(|name| Data::String(name.into()))
            .to_vec(),
        vec![
            Data::DateTimeIso("2024-01-05".into()),
            Data::DateTimeIso("2024-01-05T10:30:00".into()),
            Data::DateTimeIso("09:00:00".into()),
            Data::DurationIso("PT1H30M0S".into()),
        ],
        vec![
            excel_date(45_291.0, false),
            Data::DateTimeIso("2024-01-05".into()),
            Data::Empty,
            excel_duration(0.25),
        ],
    ];

    let dataframe = build(&rows);

    let day = dataframe.column("day").unwrap();
    assert_eq!(day.dtype(), &DataType::Date);
    assert_eq!(day_numbers(day), [Some(19_727), Some(19_722)]);
    let stamp = dataframe.column("stamp").unwrap();
    assert_eq!(
        stamp.dtype(),
        &DataType::Datetime(TimeUnit::Microseconds, None)
    );
    assert_eq!(
        tick_counts(stamp),
        [Some(1_704_450_600_000_000), Some(1_704_412_800_000_000)]
    );
    let clock = dataframe.column("clock").unwrap();
    assert_eq!(clock.dtype(), &DataType::Time);
    assert_eq!(tick_counts(clock), [Some(32_400_000_000_000), None]);
    let span = dataframe.column("span").unwrap();
    assert_eq!(span.dtype(), &DataType::Duration(TimeUnit::Microseconds));
    assert_eq!(tick_counts(span), [Some(5_400_000_000), Some(21_600_000_000)]);
}

#[test]
fn durations_outside_the_calendar_span_keep_the_column_as_text() {
    for serial in [f64::MAX, -1e30, f64::INFINITY, f64::NAN, 3_000_000.0] {
        let rows = vec![
            vec![calamine::Data::String("span".into())],
            vec![excel_duration(serial)],
        ];

        let dataframe = build(&rows);

        let span = dataframe.column("span").unwrap();
        assert_eq!(span.dtype(), &DataType::String, "serial {serial}");
    }
}
