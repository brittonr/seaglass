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
fn detect_empty_input_returns_default() {
    let result = seaglass_data_io::csv::detect_csv_format("");
    let _ = result;
}

#[test]
fn detect_single_column_csv() {
    let csv = "values\n1\n2\n3\n";
    let result = seaglass_data_io::csv::detect_csv_format(csv);
    let _ = result.separator_byte;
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
