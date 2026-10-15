use super::*;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Rust test harness entry points cannot be const functions"
    )
)]
#[test]
fn column_ref_serde_round_trip() {
    const COLUMN_NAME: &str = "price";

    debug_assert!(
        !COLUMN_NAME.is_empty(),
        "column fixture should be non-empty"
    );
    let column_ref_result = seaglass_types::parsed::ColumnRef::new(COLUMN_NAME);
    column_ref_from_result(COLUMN_NAME, column_ref_result.clone());
    let column_ref = match column_ref_result {
        Ok(column_ref) => column_ref,
        Err(_) => return,
    };
    let json_result = serde_json::to_string(&column_ref);
    json_serialized(&column_ref, "column ref");
    let json = match json_result {
        Ok(json) => json,
        Err(_) => return,
    };
    let deserialized: Result<seaglass_types::parsed::ColumnRef, _> = serde_json::from_str(&json);
    json_deserialized::<seaglass_types::parsed::ColumnRef>(JsonInput {
        text: &json,
        context: "column ref",
    });
    assert_eq!(
        deserialized
            .ok()
            .as_ref()
            .map(seaglass_types::parsed::ColumnRef::as_str),
        Some("price")
    );
}

#[test]
fn column_ref_try_from_str() {
    let result: Result<seaglass_types::parsed::ColumnRef, _> = "test".try_into();
    column_ref_from_result("test", result.clone());
    assert_eq!(
        result
            .ok()
            .as_ref()
            .map(seaglass_types::parsed::ColumnRef::as_str),
        Some("test")
    );
}

#[test]
fn column_ref_try_from_string() {
    let owned = String::from("test");
    let result: Result<seaglass_types::parsed::ColumnRef, _> = owned.try_into();
    column_ref_from_result("test", result.clone());
    assert_eq!(
        result
            .ok()
            .as_ref()
            .map(seaglass_types::parsed::ColumnRef::as_str),
        Some("test")
    );
}
