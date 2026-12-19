// --- detect_csv_format ---

#[test]
fn detect_comma_delimiter() {
    let csv = "name,age,city\nAlice,30,Boston\nBob,25,NYC\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert_eq!(result.separator_byte, b',');
}

#[test]
fn detect_tab_delimiter() {
    let csv = "name\tage\tcity\nAlice\t30\tBoston\nBob\t25\tNYC\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert_eq!(result.separator_byte, b'\t');
}

#[test]
fn detect_semicolon_delimiter() {
    let csv = "name;age;city\nAlice;30;Boston\nBob;25;NYC\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert_eq!(result.separator_byte, b';');
}

#[test]
fn equal_delimiter_scores_preserve_comma_column_boundaries() {
    let csv = "id,name;alias\n1,Ada;Lovelace\n2,Grace;Hopper\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)
        .expect("equally scored separators should retain the comma dialect");

    assert_eq!(detection.separator_byte, b',');
    assert_eq!(dataframe.shape(), (2, 2));
    let ids = dataframe
        .column("id")
        .expect("id column")
        .i64()
        .expect("integer identifiers");
    let names = dataframe
        .column("name;alias")
        .expect("semicolon-bearing column name")
        .str()
        .expect("literal semicolon-bearing values");
    assert_eq!([ids.get(0), ids.get(1)], [Some(1), Some(2)]);
    assert_eq!(
        [names.get(0), names.get(1)],
        [Some("Ada;Lovelace"), Some("Grace;Hopper")]
    );
}

#[test]
fn quoted_consecutive_delimiters_cannot_win_detection() {
    let cases = [
        ("\"Last, First, Jr.\"|Age\n\"Doe, Jane, Jr.\"|34\n", '|'),
        ("\"Last, First, Jr.\";Age\n\"Doe, Jane, Jr.\";34\n", ';'),
        ("\"Last, First, Jr.\"\tAge\n\"Doe, Jane, Jr.\"\t34\n", '\t'),
    ];
    for (csv, expected) in cases {
        let detected = seaglass_data_io::file_formats::CsvDelimiterDetector::detect(csv);
        assert_eq!(
            detected, expected,
            "quoted commas must not outrank the real separator"
        );
        let dataframe = seaglass_data_io::csv::read_csv_to_dataframe_with_delimiter(
            csv,
            u8::try_from(detected).expect("detected separator is ASCII"),
        )
        .expect("detected separator should parse the quoted dialect");
        assert_eq!(dataframe.shape(), (1, 2));
        assert_eq!(
            dataframe
                .get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            ["Last, First, Jr.", "Age"]
        );
    }
}

#[test]
fn quoted_separators_do_not_invalidate_the_real_delimiter() {
    let csv = "name|note\nAda|\"keeps | and , inside\"\nGrace|\"plain\"\n";
    assert!(
        seaglass_data_io::file_formats::CsvDelimiterDetector::validate_delimiter(csv, '|'),
        "a quoted separator inside a field is not a column boundary"
    );
}

#[test]
fn leading_blank_line_still_detects_the_real_delimiter() {
    let csv = "\nname;age\nAda;30\nGrace;40\n";
    let detected = seaglass_data_io::file_formats::CsvDelimiterDetector::detect(csv);
    assert_eq!(detected, ';', "a blank leading line is not a comma signal");

    let dataframe =
        seaglass_data_io::csv::read_csv_to_dataframe_with_delimiter(csv, b';')
            .expect("semicolon dialect should parse");
    assert_eq!(dataframe.width(), 2);
}

#[test]
fn ragged_record_keeps_a_textual_header() {
    for csv in ["a,b\n1,2,\n3,4\n", "a,b\n1,2,x\n3,4\n"] {
        let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)
            .expect("ragged rows should still import");

        assert!(
            detection.has_header,
            "a textual first record stays a header despite a wider later record: {csv:?}"
        );
        assert_eq!(dataframe.width(), 2);
        assert_eq!(
            dataframe
                .get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        let first = dataframe.column("a").expect("a column").i64().expect("integers");
        assert_eq!(first.iter().collect::<Vec<_>>(), [Some(1), Some(3)]);
    }
}

#[test]
fn headerless_ragged_records_report_the_read_width() {
    let csv = "1,2\n3,4,5\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)
        .expect("headerless ragged records should import");
    let width = dataframe.width();

    assert!(!detection.has_header);
    assert_eq!(detection.columns_detected, width);
    assert_eq!(detection.column_types.len(), width);
    assert_eq!(width, 3, "the wider record defines the read width");
    assert_eq!(
        dataframe
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        detection
            .column_types
            .iter()
            .map(|info| info.name.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn equal_quote_scores_preserve_double_quoted_values() {
    let csv = "name,alias\n\"Ada\",'Lovelace'\n\"Grace\",'Hopper'\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)
        .expect("equally scored quotes should retain the double-quote dialect");

    assert_eq!(detection.quote_char, Some(b'"'));
    assert_eq!(dataframe.shape(), (2, 2));
    let names = dataframe
        .column("name")
        .expect("name column")
        .str()
        .expect("unquoted names");
    let aliases = dataframe
        .column("alias")
        .expect("alias column")
        .str()
        .expect("literal single-quoted aliases");
    assert_eq!([names.get(0), names.get(1)], [Some("Ada"), Some("Grace")]);
    assert_eq!(
        [aliases.get(0), aliases.get(1)],
        [Some("'Lovelace'"), Some("'Hopper'")]
    );
}

#[test]
fn detect_quoted_fields_comma() {
    let csv = "name,desc\n\"Alice\",\"has,comma\"\n\"Bob\",\"normal\"\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert_eq!(result.separator_byte, b',');
}

#[test]
fn detect_has_header_row() {
    let csv = "name,age,city\nAlice,30,Boston\nBob,25,NYC\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert!(result.has_header);
}

#[test]
fn detect_columns_count() {
    let csv = "a,b,c\n1,2,3\n4,5,6\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert_eq!(result.columns_detected, 3);
}

#[test]
fn detect_rows_analyzed() {
    let csv = "a,b\n1,2\n3,4\n5,6\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    assert!(result.rows_analyzed >= 2);
}

#[test]
fn quoted_headers_and_embedded_delimiters_preserve_column_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "\"last, first\",age\n\"Doe, Jane\",30\n\"Smith, John, Jr.\",40\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert_eq!(dataframe.shape(), (2, 2));
    assert!(
        dataframe
            .column("last, first")?
            .str()?
            .iter()
            .eq([Some("Doe, Jane"), Some("Smith, John, Jr.")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    assert!(detection.has_header);
    assert!(detection.characteristics.consistent_columns);
    assert_eq!(detection.column_types[0].name, "last, first");
    assert_eq!(
        detection.column_types[0].sample_values,
        ["Doe, Jane", "Smith, John, Jr."]
    );
    assert_eq!(detection.column_types[1].name, "age");
    assert_eq!(detection.column_types[1].sample_values, ["30", "40"]);
    assert_eq!(
        detection.column_types[1].detected_type,
        seaglass_data_io::csv::DetectedColumnType::Integer
    );
    Ok(())
}

#[test]
fn duplicate_header_metadata_selects_distinct_imported_columns()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "field,field,field\nAda,10,left\nBob,20,right\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert!(
        dataframe
            .column(&detection.column_types[0].name)?
            .str()?
            .iter()
            .eq([Some("Ada"), Some("Bob")])
    );
    assert!(
        dataframe
            .column(&detection.column_types[1].name)?
            .i64()?
            .iter()
            .eq([Some(10), Some(20)])
    );
    assert!(
        dataframe
            .column(&detection.column_types[2].name)?
            .str()?
            .iter()
            .eq([Some("left"), Some("right")])
    );
    Ok(())
}

#[test]
fn multiline_quoted_records_preserve_headers_values_and_logical_row_metadata()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = concat!(
        "\u{feff}\"full\nname\",\"note, detail\",score\r\n",
        "\"Zoë \"\"Z\"\"\n李\",\"red,\r\nblue\",30\r\n",
        "Ada,\"line\n\nbreak\",40\r\n",
    );
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert_eq!(dataframe.shape(), (2, 3));
    assert!(
        dataframe
            .column("full\nname")?
            .str()?
            .iter()
            .eq([Some("Zoë \"Z\"\n李"), Some("Ada")])
    );
    assert!(
        dataframe
            .column("note, detail")?
            .str()?
            .iter()
            .eq([Some("red,\r\nblue"), Some("line\n\nbreak")])
    );
    assert!(
        dataframe
            .column("score")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    assert_eq!(detection.rows_analyzed, 3);
    assert_eq!(detection.sample_rows.len(), 3);
    assert!(detection.characteristics.consistent_columns);
    assert_eq!(detection.column_types[0].name, "full\nname");
    assert_eq!(
        detection.column_types[0].sample_values,
        ["Zoë \"Z\"\n李", "Ada"]
    );
    assert_eq!(
        detection.column_types[1].sample_values,
        ["red,\r\nblue", "line\n\nbreak"]
    );
    assert_eq!(detection.column_types[1].values_analyzed, 2);
    Ok(())
}

#[test]
fn single_quoted_semicolon_records_decode_escaped_quotes_in_metadata()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "'family; given';age\n'O''Brien; Zoë';30\n'D''Arcy; 李';40\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert_eq!(detection.separator_byte, b';');
    assert_eq!(detection.quote_char, Some(b'\''));
    assert_eq!(dataframe.shape(), (2, 2));
    assert!(
        dataframe
            .column("family; given")?
            .str()?
            .iter()
            .eq([Some("O'Brien; Zoë"), Some("D'Arcy; 李")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    assert!(detection.characteristics.consistent_columns);
    assert_eq!(detection.column_types[0].name, "family; given");
    assert_eq!(
        detection.column_types[0].sample_values,
        ["O'Brien; Zoë", "D'Arcy; 李"]
    );
    Ok(())
}

#[test]
fn apostrophes_inside_unquoted_values_do_not_merge_csv_records()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "name,age\nO'Brien,30\nD'Arcy,40\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert_eq!(dataframe.shape(), (2, 2));
    assert!(
        dataframe
            .column("name")?
            .str()?
            .iter()
            .eq([Some("O'Brien"), Some("D'Arcy")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    assert_eq!(detection.quote_char, None);
    assert_eq!(detection.rows_analyzed, 3);
    assert!(detection.characteristics.consistent_columns);
    assert_eq!(
        detection.column_types[0].sample_values,
        ["O'Brien", "D'Arcy"]
    );
    Ok(())
}

#[test]
fn single_column_multiline_values_keep_logical_record_boundaries()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "description\n\"red\nblue\"\n\"green\ngold\"\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert_eq!(dataframe.shape(), (2, 1));
    assert!(
        dataframe
            .column("description")?
            .str()?
            .iter()
            .eq([Some("red\nblue"), Some("green\ngold")])
    );
    assert_eq!(detection.quote_char, Some(b'"'));
    assert_eq!(detection.rows_analyzed, 3);
    assert_eq!(
        detection.column_types[0].sample_values,
        ["red\nblue", "green\ngold"]
    );
    assert_eq!(detection.column_types[0].values_analyzed, 2);
    Ok(())
}

#[test]
fn multiline_field_content_does_not_override_its_opening_quote()
-> Result<(), Box<dyn std::error::Error>> {
    for quote_byte in [b'"', b'\''] {
        let quote = char::from(quote_byte);
        let other_quote = if quote == '"' { '\'' } else { '"' };
        let value = format!(
            "start\n{}end",
            format!("{other_quote}literal{other_quote}\n").repeat(60)
        );
        for (separator_byte, message_first) in [(b',', true), (b';', false)] {
            let separator = char::from(separator_byte);
            let csv = if message_first {
                format!(
                    "message{separator}id\n{quote}{value}{quote}{separator}42\nplain{separator}7\n"
                )
            } else {
                format!(
                    "id{separator}message\n42{separator}{quote}{value}{quote}\n7{separator}plain\n"
                )
            };
            let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(&csv)?;

            assert_eq!(detection.quote_char, Some(quote_byte));
            assert_eq!(detection.separator_byte, separator_byte);
            assert_eq!(dataframe.shape(), (2, 2));
            assert!(
                dataframe
                    .column("message")?
                    .str()?
                    .iter()
                    .eq([Some(value.as_str()), Some("plain")])
            );
            assert!(
                dataframe
                    .column("id")?
                    .i64()?
                    .iter()
                    .eq([Some(42), Some(7)])
            );
            assert_eq!(detection.rows_analyzed, 3);
            let message = detection
                .column_types
                .iter()
                .find(|column| column.name == "message")
                .ok_or("message column metadata should be detected")?;
            assert_eq!(message.sample_values, [value.as_str(), "plain"]);
        }
    }
    Ok(())
}

#[test]
fn blank_records_are_reported_without_losing_imported_null_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "name,age\nAda,30\n\nGrace,40\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert!(detection.characteristics.has_empty_lines);
    assert!(detection.characteristics.consistent_columns);
    assert_eq!(dataframe.shape(), (3, 2));
    assert!(
        dataframe
            .column("name")?
            .str()?
            .iter()
            .eq([Some("Ada"), None, Some("Grace")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), None, Some(40)])
    );
    assert_eq!(detection.rows_analyzed, 3);
    assert_eq!(detection.column_types[0].sample_values, ["Ada", "Grace"]);
    assert_eq!(detection.column_types[1].values_analyzed, 2);
    Ok(())
}

#[test]
fn quoted_blank_fields_and_embedded_newlines_are_not_blank_records()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "description\n\"\n\n\"\n\"\"\n\" \t \"\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert!(!detection.characteristics.has_empty_lines);
    assert_eq!(dataframe.shape(), (3, 1));
    assert_eq!(dataframe.column("description")?.str()?.get(0), Some("\n\n"));
    assert_eq!(dataframe.column("description")?.str()?.get(1), None);
    assert_eq!(dataframe.column("description")?.str()?.get(2), Some(" \t "));
    assert_eq!(detection.rows_analyzed, 4);
    assert_eq!(detection.column_types[0].null_count, 1);
    assert_eq!(
        detection.column_types[0].sample_values,
        ["\n\n", "", " \t "]
    );
    Ok(())
}

#[test]
fn ragged_records_preserve_null_sample_positions() -> Result<(), Box<dyn std::error::Error>> {
    let csv =
        "label,value,tail\nfirst,10,keep\nsecond,,keep\nthird\nfourth,42,keep\nfifth,50,keep\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert!(dataframe.column("value")?.i64()?.iter().eq([
        Some(10),
        None,
        None,
        Some(42),
        Some(50)
    ]));
    assert_eq!(detection.column_types[1].values_analyzed, 5);
    assert_eq!(detection.column_types[1].null_count, 2);
    assert_eq!(
        detection.column_types[1].sample_values,
        ["10", "", "", "42", "50"]
    );
    assert!(dataframe.column("tail")?.str()?.iter().eq([
        Some("keep"),
        Some("keep"),
        None,
        Some("keep"),
        Some("keep")
    ]));
    assert_eq!(detection.column_types[2].values_analyzed, 5);
    assert_eq!(detection.column_types[2].null_count, 1);
    assert_eq!(
        detection.column_types[2].sample_values,
        ["keep", "keep", "", "keep", "keep"]
    );
    Ok(())
}

#[test]
fn empty_input_and_blank_only_records_have_distinct_blank_record_metadata() {
    let empty = seaglass_data_io::csv::detect_csv_format("");
    let blank = seaglass_data_io::csv::detect_csv_format("\n \t \n\r\n");

    assert!(!empty.characteristics.has_empty_lines);
    assert!(blank.characteristics.has_empty_lines);
    assert_eq!(blank.rows_analyzed, 0);
    assert_eq!(blank.columns_detected, 0);
    assert!(blank.column_types.is_empty());
    assert!(blank.sample_rows.is_empty());
    assert!(seaglass_data_io::csv::read_csv_with_auto_detection("").is_err());
    assert!(seaglass_data_io::csv::read_csv_with_auto_detection("\n \t \n\r\n").is_err());
}

#[test]
fn blank_prefix_does_not_replace_the_detected_header() -> Result<(), Box<dyn std::error::Error>> {
    let csv = "\u{feff}\t \r\n\r\n\" name\",age\r\nAda,30\r\nGrace,40\r\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;

    assert!(detection.characteristics.has_empty_lines);
    assert!(detection.has_header);
    assert_eq!(detection.rows_analyzed, 3);
    assert_eq!(dataframe.shape(), (2, 2));
    assert!(
        dataframe
            .column(" name")?
            .str()?
            .iter()
            .eq([Some("Ada"), Some("Grace")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    assert_eq!(detection.column_types[0].name, " name");
    Ok(())
}

#[test]
fn unquoted_whitespace_is_preserved_in_detected_names_and_samples()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = " customer name ,age\n Ada ,30\n Grace ,40\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;
    let customer = &detection.column_types[0];

    assert_eq!(customer.name, " customer name ");
    assert_eq!(customer.sample_values, [" Ada ", " Grace "]);
    assert!(
        dataframe
            .column(&customer.name)?
            .str()?
            .iter()
            .eq([Some(" Ada "), Some(" Grace ")])
    );
    assert!(
        dataframe
            .column("age")?
            .i64()?
            .iter()
            .eq([Some(30), Some(40)])
    );
    Ok(())
}

#[test]
fn compatible_numeric_metadata_matches_imported_decimal_values()
-> Result<(), Box<dyn std::error::Error>> {
    let csv = "label,amount\nalpha,2\nbeta,2\ngamma,2\ndelta,3.5\nepsilon,0\nzeta,1\n";
    let (dataframe, detection) = seaglass_data_io::csv::read_csv_with_auto_detection(csv)?;
    let amount = &detection.column_types[1];

    assert_eq!(amount.name, "amount");
    assert_eq!(
        amount.detected_type,
        seaglass_data_io::csv::DetectedColumnType::Float
    );
    assert_eq!(amount.confidence, 1.0);
    assert!(dataframe.column("amount")?.f64()?.iter().eq([
        Some(2.0),
        Some(2.0),
        Some(2.0),
        Some(3.5),
        Some(0.0),
        Some(1.0),
    ]));
    Ok(())
}

#[test]
fn numeric_context_disambiguates_bits_without_reclassifying_boolean_words() {
    use seaglass_data_io::csv::{DetectedColumnType, analyze_column_type};

    for (values, expected) in [
        (&["2", "3.5"][..], (DetectedColumnType::Float, 1.0)),
        (&["0", "1", "2"][..], (DetectedColumnType::Integer, 1.0)),
        (&["0", "1"][..], (DetectedColumnType::Boolean, 1.0)),
        (
            &["yes", "0", "1", "2.5"][..],
            (DetectedColumnType::Boolean, 0.75),
        ),
    ] {
        assert_eq!(analyze_column_type(values), expected, "values: {values:?}");
    }
}
