#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
fn semver_from_result(
    input: &str,
    result: Result<seaglass_types::parsed::SemVer, seaglass_types::parsed::ParseError>,
) {
    assert!(
        result.is_ok(),
        "expected semver `{input}` to parse successfully"
    );
}

fn column_ref_from_result(
    input: &str,
    result: Result<seaglass_types::parsed::ColumnRef, seaglass_types::parsed::ParseError>,
) {
    assert!(
        result.is_ok(),
        "expected column ref `{input}` to build successfully"
    );
}

fn json_serialized<T: serde::Serialize>(value: &T, context: &str) {
    let result = serde_json::to_string(value);
    assert!(
        result.is_ok(),
        "expected {context} to serialize successfully"
    );
}

struct JsonInput<'a> {
    text: &'a str,
    context: &'a str,
}

fn json_deserialized<T: serde::de::DeserializeOwned>(input: JsonInput<'_>) {
    let result: Result<T, _> = serde_json::from_str(input.text);
    assert!(
        result.is_ok(),
        "expected {} json to deserialize successfully",
        input.context
    );
}

// --- SemVer ---

#[test]
fn semver_new_two_part() {
    let v = seaglass_types::parsed::SemVer::new(1, 0);
    assert_eq!(v.to_string(), "1.0");
    assert_eq!(v.major, 1);
    assert_eq!(v.minor, 0);
    assert_eq!(v.patch, None);
}

#[test]
fn semver_with_patch() {
    let v = seaglass_types::parsed::SemVer::with_patch(2, 3, 4);
    assert_eq!(v.to_string(), "2.3.4");
    assert_eq!(v.patch, Some(4));
}

#[test]
fn semver_parse_two_part() {
    let result = "1.5".parse::<seaglass_types::parsed::SemVer>();
    semver_from_result("1.5", result.clone());
    assert_eq!(result.ok(), Some(seaglass_types::parsed::SemVer::new(1, 5)));
}

#[test]
fn semver_parse_three_part() {
    let result = "3.2.1".parse::<seaglass_types::parsed::SemVer>();
    semver_from_result("3.2.1", result.clone());
    assert_eq!(
        result.ok(),
        Some(seaglass_types::parsed::SemVer::with_patch(3, 2, 1))
    );
}

#[test]
fn semver_parse_invalid_format() {
    assert!("1".parse::<seaglass_types::parsed::SemVer>().is_err());
    assert!("1.2.3.4".parse::<seaglass_types::parsed::SemVer>().is_err());
    assert!("abc".parse::<seaglass_types::parsed::SemVer>().is_err());
    assert!("1.x".parse::<seaglass_types::parsed::SemVer>().is_err());
}

#[test]
fn semver_display_round_trip() {
    let v = seaglass_types::parsed::SemVer::with_patch(10, 20, 30);
    let s = v.to_string();
    let parsed = s.parse::<seaglass_types::parsed::SemVer>();
    semver_from_result(&s, parsed.clone());
    assert_eq!(parsed.ok(), Some(v));
}

#[test]
fn semver_serde_round_trip() {
    let v = seaglass_types::parsed::SemVer::with_patch(1, 2, 3);
    let json_result = serde_json::to_string(&v);
    json_serialized(&v, "semver");
    assert_eq!(
        json_result.as_ref().ok().map(String::as_str),
        Some(r#""1.2.3""#)
    );
    let json = match json_result {
        Ok(json) => json,
        Err(_) => return,
    };
    let deserialized: Result<seaglass_types::parsed::SemVer, _> = serde_json::from_str(&json);
    json_deserialized::<seaglass_types::parsed::SemVer>(JsonInput {
        text: &json,
        context: "semver",
    });
    assert_eq!(deserialized.ok(), Some(v));
}

#[test]
fn semver_zero_constructor_is_zero() {
    let version = seaglass_types::parsed::SemVer::new(0, 0);
    assert_eq!(version.major, 0);
    assert_eq!(version.minor, 0);
    assert_eq!(version.patch, None);
    assert_eq!(version.to_string(), "0.0");
}

// --- ParsedFileFormat ---

#[test]
fn parsed_file_format_accepts_canonical_authored_values() {
    assert_eq!(
        "csv"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Csv)
    );
    assert_eq!(
        "excel"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Excel)
    );
    assert_eq!(
        "parquet"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Parquet)
    );
    assert_eq!(
        "json"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Json)
    );
    assert_eq!(
        "arrow"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Arrow)
    );
    assert_eq!(
        "xml"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Xml)
    );
}

#[test]
fn parsed_file_format_keeps_runtime_extension_aliases_outside_strict_authored_policy() {
    assert_eq!(
        "xlsx"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Excel)
    );
    assert_eq!(
        "xls"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Excel)
    );
    assert_eq!(
        "CSV"
            .parse::<seaglass_types::parsed::ParsedFileFormat>()
            .ok(),
        Some(seaglass_types::parsed::ParsedFileFormat::Csv)
    );
    assert!("yaml"
        .parse::<seaglass_types::parsed::ParsedFileFormat>()
        .is_err());
}

// --- ColumnRef ---

#[test]
fn column_ref_valid() {
    let result = seaglass_types::parsed::ColumnRef::new("my_column");
    column_ref_from_result("my_column", result.clone());
    assert_eq!(
        result
            .ok()
            .as_ref()
            .map(seaglass_types::parsed::ColumnRef::as_str),
        Some("my_column")
    );
}

#[test]
fn column_ref_trims_whitespace() {
    let result = seaglass_types::parsed::ColumnRef::new("  spaced  ");
    column_ref_from_result("  spaced  ", result.clone());
    assert_eq!(
        result
            .ok()
            .as_ref()
            .map(seaglass_types::parsed::ColumnRef::as_str),
        Some("spaced")
    );
}

#[test]
fn column_ref_empty_fails() {
    assert!(matches!(
        seaglass_types::parsed::ColumnRef::new(""),
        Err(seaglass_types::parsed::ParseError::Empty { field: "column" })
    ));
}

#[test]
fn column_ref_whitespace_only_fails() {
    assert!(seaglass_types::parsed::ColumnRef::new("   ").is_err());
}

#[test]
fn column_ref_display() {
    let result = seaglass_types::parsed::ColumnRef::new("name");
    column_ref_from_result("name", result.clone());
    let display_name = result.ok().map(|column_ref| format!("{column_ref}"));
    assert_eq!(display_name.as_deref(), Some("name"));
}

#[test]
fn column_ref_into_inner() {
    let result = seaglass_types::parsed::ColumnRef::new("col");
    column_ref_from_result("col", result.clone());
    let inner = result
        .ok()
        .map(seaglass_types::parsed::ColumnRef::into_inner);
    assert_eq!(inner.as_deref(), Some("col"));
}

#[path = "parsedtypes/columncases.rs"]
mod columncases;
