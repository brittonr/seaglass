// Smoke tests for example pipelines from examples/pipelines/.
//
// Every .ncl file in examples/pipelines/ must run through the CLI with exit
// code 0. These tests run each example, verify success, and keep focused
// fail-closed boundary coverage for example-owned transformations.

// ---------------------------------------------------------------------------
// Helper: run an example pipeline, returning the process std::process::Output
// ---------------------------------------------------------------------------

const AGGREGATE_EXAMPLE_PIPELINE: &str = "aggregate_transformation.ncl";
const AGGREGATE_TOTAL_QUANTITY_COLUMN: &str = "total_quantity";
const AGGREGATE_ROW_COUNT_COLUMN: &str = "row_count";
const AGGREGATE_MAX_QUANTITY_COLUMN: &str = "max_quantity";
const AGGREGATE_ELECTRONICS_CATEGORY: &str = "Electronics";
const AGGREGATE_CLOTHING_CATEGORY: &str = "Clothing";
const AGGREGATE_FOOD_CATEGORY: &str = "Food";
const INVALID_AGGREGATE_INPUT_CSV: &str = "category,amount\nA,10\nA,30\n";
const INVALID_AGGREGATE_FIXTURE_NAME: &str = "invalid_aggregate_group_by.ncl";
const INVALID_AGGREGATE_NODE_ID: &str = "invalid_aggregate_group_by";
const INVALID_AGGREGATE_GROUP_BY_PARAM: &str = "[";
const VALID_AGGREGATION_JSON_FOR_INVALID_GROUP_BY: &str =
    r#"[{"column":"amount","function":"sum","alias":"total"}]"#;
const INVALID_AGGREGATE_GROUP_BY_ERROR_FRAGMENT: &str = "group_by";
const INVALID_AGGREGATE_JSON_ERROR_FRAGMENT: &str = "JSON";

struct ExampleRun {
    process: std::process::Output,
    output_text: String,
}

// Keep the shared smoke path format-agnostic: binary-output examples such as
// Parquet must not be read as UTF-8 unless a focused test opts into text reads.
#[derive(Clone, Copy)]
enum ExampleOutputMode {
    SkipTextRead,
    ReadTextOutput,
}

fn run_example(pipeline_name: &str) -> std::process::Output {
    run_example_with_mode(pipeline_name, ExampleOutputMode::SkipTextRead).process
}

fn run_example_with_output(pipeline_name: &str) -> ExampleRun {
    run_example_with_mode(pipeline_name, ExampleOutputMode::ReadTextOutput)
}

fn run_example_with_mode(pipeline_name: &str, output_mode: ExampleOutputMode) -> ExampleRun {
    debug_assert_ne!(pipeline_name, "");
    debug_assert!(pipeline_name.ends_with(".ncl"));
    let root = project_root();
    let ncl = root.join("examples/pipelines").join(pipeline_name);
    let tmp_root = root.join(".seaglass-test-tmp/cli-example-pipelines");
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create CLI example output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("example-")
            .tempdir_in(&tmp_root),
        "create CLI example output directory",
    );
    let out = dir.path().join("output.csv");
    let relative_out = must_ok(
        out.strip_prefix(&root),
        "CLI example output path should be under workspace root",
    );

    let process = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert example pipeline path to UTF-8"),
            "-o",
            relative_out.utf8_or_abort("convert example output path to UTF-8"),
        ])
        .current_dir(&root)
        .output_or_abort("run example pipeline");
    let should_read_output = matches!(output_mode, ExampleOutputMode::ReadTextOutput);
    let output_text = if should_read_output && out.exists() {
        read_text(&out, "read example pipeline output")
    } else {
        String::new()
    };

    ExampleRun {
        process,
        output_text,
    }
}

fn assert_example_passes(name: &str) {
    let result = run_example(name);
    assert!(
        result.status.success(),
        "{name} should pass: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn run_authored_transform_example(
    source: &str,
    input_csv: &str,
) -> (std::process::Output, Option<String>) {
    let root = project_root();
    let tmp_root = root.join(".seaglass-test-tmp/cli-example-pipelines");
    must_ok(
        std::fs::create_dir_all(&tmp_root),
        "create authored example output root",
    );
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("authored-predicate-")
            .tempdir_in(&tmp_root),
        "create authored example directory",
    );
    let input = dir.path().join("input.csv");
    let pipeline = dir.path().join("pipeline.ncl");
    let output = dir.path().join("output.csv");
    must_ok(
        std::fs::write(&input, input_csv),
        "write authored example input",
    );
    must_ok(
        std::fs::write(&pipeline, source),
        "write authored example pipeline",
    );
    let relative_output = must_ok(output.strip_prefix(&root), "output must stay in workspace");
    let process = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("authored example pipeline path"),
            "-i",
            input.utf8_or_abort("authored example input path"),
            "-o",
            relative_output.utf8_or_abort("authored example output path"),
            "--no-lazy",
        ])
        .current_dir(&root)
        .output_or_abort("run authored predicate example");
    let text = output
        .exists()
        .then(|| read_text(&output, "read authored example output"));
    (process, text)
}

fn run_invalid_aggregate_group_by_example() -> std::process::Output {
    let dir = temp_dir();
    let csv_path = create_csv(dir.path(), "aggregate.csv", INVALID_AGGREGATE_INPUT_CSV);
    let out = dir.path().join("aggregate-output.csv");
    let config = PipelineConfig::csv_single(
        &csv_path,
        &out,
        NodeConfig::single(
            INVALID_AGGREGATE_NODE_ID,
            TransformConfig::with_params(
                "Aggregate",
                "amount",
                &[
                    ("aggregations", VALID_AGGREGATION_JSON_FOR_INVALID_GROUP_BY),
                    ("group_by", INVALID_AGGREGATE_GROUP_BY_PARAM),
                ],
            ),
        ),
    );
    let ncl = create_named_pipeline(dir.path(), INVALID_AGGREGATE_FIXTURE_NAME, &config);

    cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert invalid aggregate pipeline path to UTF-8"),
            "-i",
            csv_path.utf8_or_abort("convert invalid aggregate input path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert invalid aggregate output path to UTF-8"),
        ])
        .current_dir(project_root())
        .output_or_abort("run invalid aggregate example pipeline")
}

// ---------------------------------------------------------------------------
// All example pipelines
// ---------------------------------------------------------------------------

#[test]
fn example_aggregate_transformation() {
    let result = run_example_with_output(AGGREGATE_EXAMPLE_PIPELINE);
    assert!(
        result.process.status.success(),
        "{AGGREGATE_EXAMPLE_PIPELINE} should pass: {}",
        String::from_utf8_lossy(&result.process.stderr)
    );
    assert!(
        result.output_text.contains(AGGREGATE_TOTAL_QUANTITY_COLUMN),
        "aggregate output should include {AGGREGATE_TOTAL_QUANTITY_COLUMN}: {}",
        result.output_text
    );
    assert!(
        result.output_text.contains(AGGREGATE_ROW_COUNT_COLUMN),
        "aggregate output should include {AGGREGATE_ROW_COUNT_COLUMN}: {}",
        result.output_text
    );
    assert!(
        result.output_text.contains(AGGREGATE_MAX_QUANTITY_COLUMN),
        "aggregate output should include {AGGREGATE_MAX_QUANTITY_COLUMN}: {}",
        result.output_text
    );
    assert!(
        result.output_text.contains(AGGREGATE_ELECTRONICS_CATEGORY),
        "aggregate output should include {AGGREGATE_ELECTRONICS_CATEGORY}: {}",
        result.output_text
    );
    assert!(
        result.output_text.contains(AGGREGATE_CLOTHING_CATEGORY),
        "aggregate output should include {AGGREGATE_CLOTHING_CATEGORY}: {}",
        result.output_text
    );
    assert!(
        result.output_text.contains(AGGREGATE_FOOD_CATEGORY),
        "aggregate output should include {AGGREGATE_FOOD_CATEGORY}: {}",
        result.output_text
    );
}

#[test]
fn example_aggregate_invalid_group_by_fails_closed() {
    let result = run_invalid_aggregate_group_by_example();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success(),
        "invalid aggregate group_by should fail closed"
    );
    assert!(
        stderr.contains(INVALID_AGGREGATE_GROUP_BY_ERROR_FRAGMENT),
        "invalid aggregate group_by should mention {INVALID_AGGREGATE_GROUP_BY_ERROR_FRAGMENT}: {stderr}"
    );
    assert!(
        stderr.contains(INVALID_AGGREGATE_JSON_ERROR_FRAGMENT),
        "invalid aggregate group_by should mention {INVALID_AGGREGATE_JSON_ERROR_FRAGMENT}: {stderr}"
    );
}

#[test]
fn example_concatenate_demo() {
    assert_example_passes("concatenate_demo.ncl");
}

#[test]
fn authored_concatenate_preserves_sources_and_names_outputs_with_null_operands() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  metadata = { name = "Concatenate integration" },
  io = {
    input_files = ["input.csv"],
    input_format = "csv",
    output_file = "output.csv",
    output_format = "csv",
    has_header = true,
  },
  pipeline = [{
    id = "concatenate",
    name = "Concatenate",
    input_source = "original",
    transformations = T.indexed [
      T.concatenate "first_name" "last_name" " " "full_name",
      T.concatenate "first_name" "last_name" "_" "joined_key",
    ],
  }],
}"#;
    let input = "first_name,last_name,tag\nJohn,Doe,one\n,Gray,two\nJane,,three\n,,four\n";
    let (result, output) = run_authored_transform_example(PIPELINE, input);
    assert!(
        result.status.success(),
        "Concatenate helper must run: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        output.as_deref(),
        Some("first_name,last_name,tag,full_name,joined_key\nJohn,Doe,one,John Doe,John_Doe\n,Gray,two,Gray,Gray\nJane,,three,Jane,Jane\n,,four,\"\",\"\"\n")
    );
}

#[test]
fn authored_numeric_helpers_change_csv_values() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  io = { input_files = ["input.csv"], output_file = "output.csv" },
  pipeline = [{
    id = "numbers",
    name = "Numbers",
    input_source = "original",
    transformations = [__TRANSFORM__],
  }],
}"#;
    let input = "price\n1.234\n2.781\n";
    for (transform, expected) in [
        (r#"T.round "price" 0"#, "price\n1.0\n3.0\n"),
        (r#"T.add "price" 10"#, "price\n11.234\n12.781\n"),
        (r#"T.multiply "price" 2"#, "price\n2.468\n5.562\n"),
    ] {
        let pipeline = PIPELINE.replace("__TRANSFORM__", transform);
        let (result, output) = run_authored_transform_example(&pipeline, input);
        assert!(
            result.status.success(),
            "{transform} must execute: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(output.as_deref(), Some(expected), "{transform}");
    }
}

#[test]
fn authored_index_boundaries_and_negative_days_produce_expected_rows() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  io = { input_files = ["input.csv"], output_file = "output.csv" },
  pipeline = [{
    id = "indices",
    name = "Numeric boundaries",
    input_source = "original",
    transformations = T.indexed [
      T.pad_left "text" 0 "_",
      T.regex_extract "text" "(a)" 0,
      T.parse_date "date" "%Y-%m-%d",
      T.add_days "date" (-1),
    ],
  }],
}"#;
    let (result, output) =
        run_authored_transform_example(PIPELINE, "date,text\n2024-01-02,abc\n2024-03-01,xabc\n");
    assert!(
        result.status.success(),
        "numeric boundaries must execute: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        output.as_deref(),
        Some("date,text\n2024-01-01,a\n2024-02-29,a\n")
    );
}

#[test]
fn authored_aggregate_groups_rows_without_a_dummy_column_argument() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  io = { input_files = ["input.csv"], output_file = "output.csv" },
  pipeline = [{
    id = "grouped",
    name = "Grouped quantities",
    input_source = "original",
    transformations = [
      T.aggregate ["Category"] [
        { column = "Quantity", function = "sum", alias = "total_quantity" },
        { column = "*", function = "count", alias = "row_count" },
      ],
    ],
  }],
}"#;
    let (result, output) =
        run_authored_transform_example(PIPELINE, "Category,Quantity\nA,2\nB,5\nA,3\n");
    assert!(
        result.status.success(),
        "aggregate helper must execute: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = output.expect("aggregate output CSV");
    let mut rows = output.lines();
    assert_eq!(rows.next(), Some("Category,total_quantity,row_count"));
    let mut groups: Vec<_> = rows.collect();
    groups.sort_unstable();
    assert_eq!(groups, ["A,5,2", "B,5,1"]);
}

#[test]
fn authored_sql_query_selects_rows_from_the_whole_input_table() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  io = { input_files = ["input.csv"], output_file = "output.csv" },
  pipeline = [{
    id = "sql",
    name = "SQL query",
    input_source = "original",
    transformations = [
      T.sql_query "SELECT name, age FROM input WHERE age > 25 ORDER BY age DESC",
    ],
  }],
}"#;
    let input = "name,age\nalice,20\nbob,40\njohn,30\n";
    let (result, output) = run_authored_transform_example(PIPELINE, input);
    assert!(
        result.status.success(),
        "SQL helper must execute: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(output.as_deref(), Some("name,age\nbob,40\njohn,30\n"));

    let invalid = PIPELINE.replace(
        "SELECT name, age FROM input WHERE age > 25 ORDER BY age DESC",
        "SELECT FROM",
    );
    let (result, output) = run_authored_transform_example(&invalid, input);
    assert!(!result.status.success(), "invalid SQL must fail closed");
    assert!(output.is_none(), "invalid SQL must not write an output CSV");
}

#[test]
fn example_conditional_transformations() {
    assert_example_passes("conditional_transformations.ncl");
}

#[test]
fn authored_filter_and_conditional_replace_preserve_boundary_rows_and_custom_column() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  metadata = { name = "Predicate integration" },
  io = {
    input_files = ["input.csv"],
    input_format = "csv",
    output_file = "output.csv",
    output_format = "csv",
    has_header = true,
  },
  pipeline = [{
    id = "select_and_classify",
    name = "Select and classify",
    input_source = "original",
    transformations = T.indexed [
      (T.conditional_replace "age" "age >= 18 AND country = 'US'" "eligible" "not_eligible")
      & { output_mode = { customcolumn = "eligibility" } },
      (T.conditional_replace "age" "(country = 'US' OR country = 'CA') AND age >= 21" "North_America_Adult" "Other")
      & { output_mode = { customcolumn = "region_group" } },
      T.filter "age >= 18",
    ],
  }],
}"#;
    let input = "age,country,email\n16,US,minor@example.com\n20,CA,adult@example.com\n25,US,eligible@example.com\n";
    let (result, output) = run_authored_transform_example(PIPELINE, input);
    assert!(
        result.status.success(),
        "valid SQL predicates should execute: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        output.as_deref(),
        Some("age,country,email,eligibility,region_group\n20,CA,adult@example.com,not_eligible,Other\n25,US,eligible@example.com,eligible,North_America_Adult\n")
    );

    let invalid = PIPELINE.replace("age >= 18 AND country = 'US'", "age >");
    let (result, output) = run_authored_transform_example(&invalid, input);
    assert!(
        !result.status.success(),
        "invalid SQL condition must fail closed"
    );
    assert!(output.is_none(), "invalid condition must not write a CSV");
}

#[test]
fn authored_literal_replace_does_not_interpret_regex_metacharacters() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  metadata = { name = "Literal and regex replacement" },
  io = {
    input_files = ["input.csv"],
    input_format = "csv",
    output_file = "output.csv",
    output_format = "csv",
    has_header = true,
  },
  pipeline = [{
    id = "replace_text",
    name = "Replace text",
    input_source = "original",
    transformations = T.indexed [
      T.replace "literal" "." "-",
      T.regex_replace "regex" "." "X",
    ],
  }],
}"#;
    let input = "literal,regex\na.b,a.b\nabc,abc\n";
    let (result, output) = run_authored_transform_example(PIPELINE, input);
    assert!(
        result.status.success(),
        "literal and regex replacements should execute: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(output.as_deref(), Some("literal,regex\na-b,XXX\nabc,XXX\n"));
}

#[test]
fn example_cross_column_validation() {
    assert_example_passes("cross_column_validation.ncl");
}

#[test]
fn example_csv_delimiter_demo() {
    assert_example_passes("csv_delimiter_demo.ncl");
}

#[test]
fn example_csv_to_parquet() {
    assert_example_passes("csv_to_parquet.ncl");
}

#[test]
fn example_data_cleaning() {
    assert_example_passes("data_cleaning.ncl");
}

#[test]
fn example_data_migration_delimiters() {
    assert_example_passes("data_migration_delimiters.ncl");
}

#[test]
fn example_deduplicate_demo() {
    assert_example_passes("deduplicate_demo.ncl");
}

#[test]
fn example_excel_processing() {
    assert_example_passes("excel_processing.ncl");
}

#[test]
fn example_export_demo() {
    assert_example_passes("export_demo.ncl");
}

#[test]
fn example_fill_null_demo() {
    assert_example_passes("fill_null_demo.ncl");
}

#[test]
fn authored_fill_null_replaces_missing_age_country_and_email() {
    const PIPELINE: &str = r#"let T = import "transforms.ncl" in
{
  version = "1.0.0",
  metadata = { name = "FillNull integration" },
  io = {
    input_files = ["input.csv"],
    input_format = "csv",
    output_file = "output.csv",
    output_format = "csv",
    has_header = true,
  },
  pipeline = [{
    id = "fill_missing",
    name = "Fill missing values",
    input_source = "original",
    transformations = T.indexed [
      T.fill_null "age" "0",
      T.fill_null "country" "Unknown",
      T.fill_null "email" "no-email@example.com",
    ],
  }],
}"#;
    let input = "age,country,email\n,US,alice@example.com\n27,,bob@example.com\n34,CA,\n";
    let (result, output) = run_authored_transform_example(PIPELINE, input);
    assert!(
        result.status.success(),
        "FillNull helper must execute on missing values: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        output.as_deref(),
        Some("age,country,email\n0,US,alice@example.com\n27,Unknown,bob@example.com\n34,CA,no-email@example.com\n")
    );

    let legacy = PIPELINE.replace(
        "T.fill_null \"age\" \"0\"",
        r#"{ "type" = "FillNull", column = "age", description = "Legacy default", params = { "default" = "0" } }"#,
    );
    let (result, output) = run_authored_transform_example(&legacy, input);
    assert!(
        !result.status.success(),
        "legacy default cannot substitute FillNull's required value"
    );
    assert!(output.is_none(), "invalid FillNull must not write a CSV");
}

#[test]
fn example_indexed_transformations_demo() {
    assert_example_passes("indexed_transformations_demo.ncl");
}

#[test]
fn example_international_csv_formats() {
    assert_example_passes("international_csv_formats.ncl");
}

#[test]
fn example_multi_conditional_demo() {
    assert_example_passes("multi_conditional_demo.ncl");
}

#[test]
fn example_multi_validation() {
    assert_example_passes("multi_validation.ncl");
}

#[test]
fn example_new_transformations_demo() {
    assert_example_passes("new_transformations_demo.ncl");
}

#[test]
fn example_not_operator_demo() {
    assert_example_passes("not_operator_demo.ncl");
}

#[test]
fn example_simple_export_example() {
    assert_example_passes("simple_export_example.ncl");
}

#[test]
fn example_simple_indexed_demo() {
    assert_example_passes("simple_indexed_demo.ncl");
}

#[test]
fn example_simple_where_test() {
    assert_example_passes("simple_where_test.ncl");
}

#[test]
fn example_sort_demo() {
    assert_example_passes("sort_demo.ncl");
}

#[test]
fn example_type_inference_demo() {
    assert_example_passes("type_inference_demo.ncl");
}

#[test]
fn example_validate_columns_demo() {
    assert_example_passes("validate_columns_demo.ncl");
}

#[test]
fn example_validation_modes_example() {
    assert_example_passes("validation_modes_example.ncl");
}

#[test]
fn example_where_clause_demo() {
    assert_example_passes("where_clause_demo.ncl");
}

#[test]
fn example_xml_export_example() {
    assert_example_passes("xml_export_example.ncl");
}

#[test]
fn example_xml_output_demo() {
    assert_example_passes("xml_output_demo.ncl");
}
