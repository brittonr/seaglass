#[test]
fn provider_endpoint_deserializes_scalar_params_and_rejects_non_scalars() {
    let Ok(typed) = serde_json::from_str::<seaglass_kernel::pipeline::ProviderEndpointSpec>(
        r#"{"provider":"mock-source","endpoint":"read_rows","params":{"entity":"records","limit":25,"delta":-5,"strict":true,"include_inactive":false}}"#,
    ) else {
        panic!("typed scalar params must deserialize");
    };
    assert_eq!(
        typed.params().get("entity").map(String::as_str),
        Some("records")
    );
    assert_eq!(typed.params().get("limit").map(String::as_str), Some("25"));
    assert_eq!(typed.params().get("delta").map(String::as_str), Some("-5"));
    assert_eq!(
        typed.params().get("strict").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        typed.params().get("include_inactive").map(String::as_str),
        Some("false")
    );

    let Ok(string_encoded) = serde_json::from_str::<seaglass_kernel::pipeline::ProviderEndpointSpec>(
        r#"{"provider":"mock-source","endpoint":"read_rows","params":{"entity":"records","limit":"25","delta":"-5","strict":"true","include_inactive":"false"}}"#,
    ) else {
        panic!("string-encoded params remain backwards compatible");
    };
    assert_eq!(typed, string_encoded);

    for invalid in [
        r#"{"provider":"p","endpoint":"e","params":{"ratio":1.5}}"#,
        r#"{"provider":"p","endpoint":"e","params":{"items":["a"]}}"#,
        r#"{"provider":"p","endpoint":"e","params":{"nested":{"a":1}}}"#,
        r#"{"provider":"p","endpoint":"e","params":{"empty":null}}"#,
    ] {
        assert!(
            serde_json::from_str::<seaglass_kernel::pipeline::ProviderEndpointSpec>(invalid)
                .is_err(),
            "non-scalar param must be rejected: {invalid}"
        );
    }
}
