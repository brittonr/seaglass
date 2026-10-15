use super::*;

#[test]
fn rewrites_output_pipeline_and_path() {
    let temp = tempfile::tempdir().expect("tempdir");
    let source = temp.path().join("pipeline.ncl");
    let target = temp.path().join("pipeline-json.ncl");
    std::fs::write(
        &source,
        "io = { output_file = \"output.csv\", output_format = \"csv\" }\n",
    )
    .expect("write source");

    files::make_pipeline(files::PipelineRequest {
        source: &source,
        target: &target,
        format: "json",
        output: "output.json",
    })
    .expect("rewrite");
    let rewritten = std::fs::read_to_string(target).expect("read target");

    assert!(rewritten.contains("output_file = \"output.json\""));
    assert!(rewritten.contains("output_format = \"json\""));
}

#[test]
fn validates_json_output_markers() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.json");
    std::fs::write(&output, r#"[{"name":"ALICE"},{"name":"BOB"}]"#).expect("write json");

    files::assert_json_output(&output).expect("json output matches");
}

#[test]
fn rejects_json_output_missing_marker() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.json");
    std::fs::write(&output, r#"[{"name":"ALICE"}]"#).expect("write json");

    let error = files::assert_json_output(&output).expect_err("missing marker fails");

    assert!(error.to_string().contains("expected transformed output"));
    assert!(error.to_string().contains("BOB"));
}

#[test]
fn validates_parquet_magic_bytes() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.parquet");
    std::fs::write(&output, b"PAR1payloadPAR1").expect("write parquet");

    files::assert_parquet_output(&output).expect("parquet magic matches");
}

#[test]
fn rejects_invalid_parquet_magic_bytes() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.parquet");
    std::fs::write(&output, b"not parquet").expect("write parquet");

    let error = files::assert_parquet_output(&output).expect_err("magic fails");

    assert!(error.to_string().contains("PAR1"));
}

#[test]
fn validates_xml_output_markers() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.xml");
    std::fs::write(&output, "<rows><row>ALICE</row><row>BOB</row></rows>").expect("write xml");

    files::assert_xml_output(&output).expect("xml output matches");
}

#[test]
fn validates_transformed_csv_markers() {
    let temp = tempfile::tempdir().expect("tempdir");
    let output = temp.path().join("output.csv");
    std::fs::write(&output, "name\nALICE\nBOB\n").expect("write csv");

    files::assert_transformed_output(&output, "ALICE").expect("alice exists");
    files::assert_transformed_output(&output, "BOB").expect("bob exists");
}
