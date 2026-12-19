use polars::prelude::StrptimeOptions;
use polars_io::prelude::{CsvEncoding, CsvParseOptions, CsvReadOptions};

pub(crate) fn csv_parse_options() -> CsvParseOptions {
    CsvParseOptions {
        separator: b',',
        quote_char: Some(b'"'),
        eol_char: b'\n',
        encoding: CsvEncoding::Utf8,
        null_values: None,
        missing_is_null: true,
        truncate_ragged_lines: false,
        comment_prefix: None,
        try_parse_dates: false,
        decimal_comma: false,
    }
}

/// Strict CSV reader defaults for tabular imports and generated-fixture checks.
///
/// Infers column types from the first 100 records. Callers can override the
/// header and delimiter settings before reading without forcing a schema.
pub fn csv_read_options() -> CsvReadOptions {
    CsvReadOptions {
        path: None,
        rechunk: false,
        n_threads: None,
        low_memory: false,
        n_rows: None,
        row_index: None,
        columns: None,
        projection: None,
        schema: None,
        schema_overwrite: None,
        column_names_overwrite: None,
        dtype_overwrite: None,
        parse_options: std::sync::Arc::new(csv_parse_options()),
        has_header: true,
        chunk_size: 1 << 18,
        skip_rows: 0,
        skip_lines: 0,
        skip_rows_after_header: 0,
        infer_schema_length: Some(100),
        // Preserve the pre-2.0 all-files inference policy. The strictness
        // change separately audits whether Seaglass must adopt the new limit.
        infer_schema_files: std::num::NonZeroUsize::MAX,
        raise_if_empty: true,
        ignore_errors: false,
        fields_to_cast: Vec::new(),
    }
}

pub(crate) fn strptime_options() -> StrptimeOptions {
    StrptimeOptions {
        format: None,
        strict: true,
        exact: true,
        cache: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::{DataType, Field, Schema};
    use polars_io::SerReader;
    use std::io::Cursor;
    use std::sync::Arc;

    const NAMED_SCHEMA_CSV: &str = "left,right\n7,8\n";

    #[test]
    fn csv_defaults_pin_empty_input_and_all_file_inference() {
        let options = csv_read_options();

        assert!(options.raise_if_empty);
        assert_eq!(options.infer_schema_files, std::num::NonZeroUsize::MAX);
    }

    #[test]
    fn csv_schema_overrides_match_columns_by_name() {
        let schema = Schema::from_iter([
            Field::new("right".into(), DataType::String),
            Field::new("left".into(), DataType::Int64),
        ]);
        let dataframe = csv_read_options()
            .with_schema_overwrite(Some(Arc::new(schema)))
            .into_reader_with_file_handle(Cursor::new(NAMED_SCHEMA_CSV.as_bytes()))
            .finish()
            .expect("named schema override should parse");

        assert_eq!(
            dataframe.column("left").expect("left column").dtype(),
            &DataType::Int64
        );
        assert_eq!(
            dataframe.column("right").expect("right column").dtype(),
            &DataType::String
        );
    }

    #[test]
    fn headerless_empty_csv_with_explicit_schema_can_disable_empty_error() {
        let schema = Schema::from_iter([Field::new("value".into(), DataType::String)]);
        let dataframe = csv_read_options()
            .with_has_header(false)
            .with_schema(Some(Arc::new(schema)))
            .with_raise_if_empty(false)
            .into_reader_with_file_handle(Cursor::new(Vec::<u8>::new()))
            .finish()
            .expect("explicit schema should type an empty headerless CSV");

        assert_eq!(dataframe.height(), 0);
        assert_eq!(dataframe.width(), 1);
        assert_eq!(
            dataframe.column("value").expect("value column").dtype(),
            &DataType::String
        );
    }
}
