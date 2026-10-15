use hegel::generators::*;

// ── seaglass_data_io::file_formats::FileFormat Properties ───────────────────────────────────────────

#[hegel::test]
fn from_filename_roundtrip(tc: hegel::TestCase) {
    let filenames = vec![
        "data.csv",
        "report.xlsx",
        "out.parquet",
        "config.json",
        "rules.yaml",
        "settings.toml",
        "feed.xml",
    ];
    let filename = tc.draw(sampled_from(filenames));

    let format = match seaglass_data_io::file_formats::FileFormat::from_filename(filename) {
        Ok(format) => format,
        Err(error) => {
            assert!(false, "known extension should parse {filename}: {error:?}");
            return;
        }
    };

    let extension = format.extension();
    if filename.ends_with(extension) {
        return;
    }
    if filename.ends_with("xlsx") {
        assert_eq!(extension, "xls", "Excel alias should map xlsx to xls");
        return;
    }
    if filename.ends_with("yaml") {
        assert_eq!(extension, "yml", "YAML alias should map yaml to yml");
        return;
    }
    assert!(
        false,
        "extension '{extension}' should relate to filename '{filename}'"
    );
}

#[hegel::test]
fn extension_roundtrip(tc: hegel::TestCase) {
    let formats = vec![
        seaglass_data_io::file_formats::FileFormat::Csv,
        seaglass_data_io::file_formats::FileFormat::Excel,
        seaglass_data_io::file_formats::FileFormat::Parquet,
        seaglass_data_io::file_formats::FileFormat::Json,
        seaglass_data_io::file_formats::FileFormat::Yaml,
        seaglass_data_io::file_formats::FileFormat::Toml,
        seaglass_data_io::file_formats::FileFormat::Xml,
    ];
    let format = tc.draw(sampled_from(formats));

    let ext = format.extension();
    let back = seaglass_data_io::file_formats::FileFormat::from_extension(ext);
    assert!(
        back.is_ok(),
        "extension '{}' should roundtrip through from_extension",
        ext
    );
}

#[hegel::test]
fn mime_type_nonempty(tc: hegel::TestCase) {
    let formats = vec![
        seaglass_data_io::file_formats::FileFormat::Csv,
        seaglass_data_io::file_formats::FileFormat::Excel,
        seaglass_data_io::file_formats::FileFormat::Parquet,
        seaglass_data_io::file_formats::FileFormat::Json,
        seaglass_data_io::file_formats::FileFormat::Yaml,
        seaglass_data_io::file_formats::FileFormat::Toml,
        seaglass_data_io::file_formats::FileFormat::Xml,
    ];
    let format = tc.draw(sampled_from(formats));

    let mime = format.mime_type();
    assert!(!mime.is_empty(), "MIME type should not be empty");
    assert!(mime.contains('/'), "MIME type should contain '/'");
}

#[hegel::test]
fn only_csv_supports_delimiter(tc: hegel::TestCase) {
    let formats = vec![
        seaglass_data_io::file_formats::FileFormat::Csv,
        seaglass_data_io::file_formats::FileFormat::Excel,
        seaglass_data_io::file_formats::FileFormat::Parquet,
        seaglass_data_io::file_formats::FileFormat::Json,
        seaglass_data_io::file_formats::FileFormat::Yaml,
        seaglass_data_io::file_formats::FileFormat::Toml,
        seaglass_data_io::file_formats::FileFormat::Xml,
    ];
    let format = tc.draw(sampled_from(formats));

    if format.supports_delimiter() {
        assert_eq!(
            format,
            seaglass_data_io::file_formats::FileFormat::Csv,
            "only CSV should support delimiters"
        );
    }
}

#[hegel::test]
fn unknown_extension_fails(tc: hegel::TestCase) {
    let bad_exts = vec!["exe", "bin", "mp3", "zip", "doc", "png", "gif"];
    let ext = tc.draw(sampled_from(bad_exts));

    let result = seaglass_data_io::file_formats::FileFormat::from_extension(ext);
    assert!(result.is_err(), "unknown extension '{ext}' should fail");
}

#[hegel::test]
fn no_dot_filename_fails(_tc: hegel::TestCase) {
    // A filename with no dot has no extension
    let result = seaglass_data_io::file_formats::FileFormat::from_filename("noextension");
    // from_filename splits on '.', last segment is "noextension" which isn't a known format
    assert!(
        result.is_err(),
        "filename without known extension should fail"
    );
}

// ── CsvDelimiterDetector Properties ─────────────────────────────────

#[hegel::test]
fn detect_returns_known_delimiter(tc: hegel::TestCase) {
    let content = tc.draw(sampled_from(vec![
        "a,b,c\n1,2,3".to_string(),
        "a\tb\tc\n1\t2\t3".to_string(),
        "a;b;c\n1;2;3".to_string(),
        "a|b|c\n1|2|3".to_string(),
    ]));

    let detected = seaglass_data_io::file_formats::CsvDelimiterDetector::detect(&content);
    assert!(
        [',', '\t', ';', '|'].contains(&detected),
        "detected delimiter should be one of the known ones, got '{}'",
        detected.escape_debug()
    );
}

#[hegel::test]
fn detect_empty_defaults_to_comma(_tc: hegel::TestCase) {
    let detected = seaglass_data_io::file_formats::CsvDelimiterDetector::detect("");
    assert_eq!(detected, ',', "empty content should default to comma");
}

#[hegel::test]
fn detect_consistent_delimiter(tc: hegel::TestCase) {
    let delim = tc.draw(sampled_from(vec![',', ';', '|', '\t']));
    let d = delim.to_string();
    let content = format!("col1{d}col2{d}col3\nval1{d}val2{d}val3\nval4{d}val5{d}val6");

    let detected = seaglass_data_io::file_formats::CsvDelimiterDetector::detect(&content);
    assert_eq!(
        detected, delim,
        "consistent delimiter should be detected correctly"
    );
}

#[hegel::test]
fn validate_delimiter_consistent_content(tc: hegel::TestCase) {
    let delim = tc.draw(sampled_from(vec![',', ';', '|']));
    let d = delim.to_string();
    let content = format!("a{d}b{d}c\n1{d}2{d}3\n4{d}5{d}6");

    let is_valid =
        seaglass_data_io::file_formats::CsvDelimiterDetector::validate_delimiter(&content, delim);
    assert!(
        is_valid,
        "consistent content should validate with correct delimiter"
    );
}

#[hegel::test]
fn validate_delimiter_wrong_delimiter(tc: hegel::TestCase) {
    // Content uses comma, but we test with pipe
    let content = "a,b,c\n1,2,3\n4,5,6";
    let wrong = tc.draw(sampled_from(vec![';', '|']));

    let is_valid =
        seaglass_data_io::file_formats::CsvDelimiterDetector::validate_delimiter(content, wrong);
    assert!(
        !is_valid,
        "wrong delimiter '{wrong}' should not validate against comma-separated content"
    );
}
