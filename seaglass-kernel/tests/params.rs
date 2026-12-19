//! JSON transformation-parameter loading for the durable pipeline spec.

fn spec_from_json(source: &str) -> Result<seaglass_kernel::pipeline::PipelineSpec, String> {
    serde_json::from_str(source).map_err(|error| error.to_string())
}

#[test]
fn transformation_params_accept_scalar_json_values() -> Result<(), String> {
    // A hand-written pipeline writes `true`/`5`, not `"true"`/`"5"`; both used to fail
    // with `invalid type: boolean, expected a string` and no parameter name.
    let spec = spec_from_json(
        r#"{"pipeline":[{"id":"n1","name":"N","transformations":[
            {"type":"Sort","column":"","description":"","order":0,
             "params":{"nulls_last":true,"limit":5,"ratio":0.5,"columns":"id"}}]}]}"#,
    )?;

    let params = spec.pipeline[0].transformations[0]
        .params
        .as_ref()
        .ok_or_else(|| "params should be present".to_string())?;
    assert_eq!(params.get("nulls_last").map(String::as_str), Some("true"));
    assert_eq!(params.get("limit").map(String::as_str), Some("5"));
    assert_eq!(params.get("ratio").map(String::as_str), Some("0.5"));
    assert_eq!(params.get("columns").map(String::as_str), Some("id"));
    Ok(())
}

#[test]
fn transformation_params_refuse_arrays_with_the_json_string_hint() -> Result<(), String> {
    let error = spec_from_json(
        r#"{"pipeline":[{"id":"n1","name":"N","transformations":[
            {"type":"Sort","column":"","description":"","order":0,
             "params":{"columns":["id"]}}]}]}"#,
    )
    .err()
    .ok_or_else(|| "an array parameter value must not load".to_string())?;

    assert!(
        error.contains("an array or object as a JSON string"),
        "{error}"
    );
    Ok(())
}

#[test]
fn absent_or_null_params_stay_none() -> Result<(), String> {
    let absent = spec_from_json(
        r#"{"pipeline":[{"id":"n1","name":"N","transformations":[
            {"type":"Sort","column":"","description":"","order":0}]}]}"#,
    )?;
    assert!(absent.pipeline[0].transformations[0].params.is_none());

    let null = spec_from_json(
        r#"{"pipeline":[{"id":"n1","name":"N","transformations":[
            {"type":"Sort","column":"","description":"","order":0,"params":null}]}]}"#,
    )?;
    assert!(null.pipeline[0].transformations[0].params.is_none());
    Ok(())
}
