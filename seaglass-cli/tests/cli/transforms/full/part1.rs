// Comprehensive transformation coverage tests.
//
// Every transformation type in the registry gets at least one CLI test that
// runs a pipeline and verifies the output data. Grouped by category.

/// Run a single-node CSV→CSV pipeline and return the output content.
fn run_transform(csv: &str, transforms: Vec<TransformConfig>) -> (bool, String, String) {
    debug_assert!(!csv.is_empty(), "CSV fixture must not be empty");
    debug_assert!(!transforms.is_empty(), "transform list must not be empty");
    let dir = temp_dir();
    let csv_path = create_csv(dir.path(), "in.csv", csv);
    let out = dir.path().join("out.csv");
    let config = PipelineConfig::csv_single(
        &csv_path,
        &out,
        NodeConfig {
            id: "n1".into(),
            name: "n1".into(),
            input_source: "original".into(),
            transformations: transforms,
            validations: vec![],
        },
    );
    let ncl = create_pipeline(dir.path(), &config);
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv_path.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run transform test command");
    let is_successful = result.status.success();
    let stderr = String::from_utf8_lossy(&result.stderr).to_string();
    let content = if out.exists() {
        read_text(&out, "read transform output")
    } else {
        String::new()
    };
    (is_successful, content, stderr)
}

// ===========================================================================
// String transformations
// ===========================================================================

#[test]
fn transform_capitalize() {
    let (ok, content, stderr) = run_transform(
        "name\nhello world\nfoo bar\n",
        vec![TransformConfig::simple("Capitalize", "name")],
    );
    assert!(ok, "Capitalize: {stderr}");
    // Capitalize converts entire string to uppercase (same as UpperCase in this engine)
    if !content.contains("HELLO WORLD") {
        assert!(
            content.contains("Hello World"),
            "capitalize should change case: {content}"
        );
    }
}

#[test]
fn transform_concatenate() {
    let (ok, content, stderr) = run_transform(
        "first,last\nJohn,Doe\nJane,Smith\n",
        vec![TransformConfig::with_params(
            "Concatenate",
            "first",
            &[("other_column", "last"), ("separator", " ")],
        )],
    );
    assert!(ok, "Concatenate: {stderr}");
    assert!(
        content.contains("John Doe"),
        "should concatenate with space: {content}"
    );
}

#[test]
fn transform_contains() {
    let (ok, content, stderr) = run_transform(
        "text\nhello world\nfoo bar\nhello again\n",
        vec![
            TransformConfig::with_params("Contains", "text", &[("substring", "hello")])
                .custom_column("has_hello"),
        ],
    );
    assert!(ok, "Contains: {stderr}");
    assert!(content.contains("has_hello"), "new column: {content}");
    assert!(content.contains("true"), "should find hello: {content}");
    assert!(content.contains("false"), "foo bar has no hello: {content}");
}

#[test]
fn transform_contains_matches_the_substring_literally() {
    // A needle is text: regex metacharacters match themselves instead of
    // matching everything (`.`) or failing the run (`+`).
    let (ok, content, stderr) = run_transform(
        "text\na.b\nab\na+b\n",
        vec![
            TransformConfig::with_params("Contains", "text", &[("substring", ".")])
                .custom_column("has_dot"),
        ],
    );
    assert!(ok, "Contains with a dot: {stderr}");
    assert_eq!(content, "text,has_dot\na.b,true\nab,false\na+b,false\n");

    let (ok, content, stderr) = run_transform(
        "text\na+b\nab\n(x)\n",
        vec![
            TransformConfig::with_params("Contains", "text", &[("substring", "+")])
                .custom_column("has_plus"),
        ],
    );
    assert!(ok, "Contains with a plus sign: {stderr}");
    assert_eq!(content, "text,has_plus\na+b,true\nab,false\n(x),false\n");
}

#[test]
fn transform_ends_with() {
    let (ok, content, stderr) = run_transform(
        "email\njohn@test.com\njane@test.org\n",
        vec![
            TransformConfig::with_params("EndsWith", "email", &[("suffix", ".com")])
                .custom_column("is_com"),
        ],
    );
    assert!(ok, "EndsWith: {stderr}");
    assert!(content.contains("true"), ".com should match: {content}");
    assert!(
        content.contains("false"),
        ".org should not match: {content}"
    );
}

#[test]
fn transform_starts_with() {
    let (ok, content, stderr) = run_transform(
        "code\nUS-123\nCA-456\nUS-789\n",
        vec![
            TransformConfig::with_params("StartsWith", "code", &[("prefix", "US")])
                .custom_column("is_us"),
        ],
    );
    assert!(ok, "StartsWith: {stderr}");
    assert!(content.contains("is_us"), "column exists: {content}");
    assert!(content.contains("true"), "US- should match: {content}");
    assert!(content.contains("false"), "CA- should not match: {content}");
}

#[test]
fn transform_length() {
    let (ok, content, stderr) = run_transform(
        "word\nhi\nhello\n\n",
        vec![TransformConfig::simple("Length", "word").custom_column("len")],
    );
    assert!(ok, "Length: {stderr}");
    assert!(content.contains("len"), "len column: {content}");
    assert!(content.contains("2"), "hi = 2: {content}");
    assert!(content.contains("5"), "hello = 5: {content}");
}

#[test]
fn transform_normalize_whitespace() {
    let (ok, content, stderr) = run_transform(
        "text\n  hello   world  \nfoo    bar\n",
        vec![TransformConfig::simple("NormalizeWhitespace", "text")],
    );
    assert!(ok, "NormalizeWhitespace: {stderr}");
    assert!(
        content.contains("hello world"),
        "whitespace normalized: {content}"
    );
    assert!(
        content.contains("foo bar"),
        "whitespace normalized: {content}"
    );
}

#[test]
fn transform_remove_non_alphanumeric() {
    let (ok, content, stderr) = run_transform(
        "text\nhello-world!\nfoo@bar#123\n",
        vec![TransformConfig::simple("RemoveNonAlphanumeric", "text")],
    );
    assert!(ok, "RemoveNonAlphanumeric: {stderr}");
    assert!(
        content.contains("helloworld"),
        "special chars removed: {content}"
    );
    assert!(
        content.contains("foobar123"),
        "special chars removed: {content}"
    );
}

#[test]
fn transform_split() {
    let (ok, content, stderr) = run_transform(
        "path\n/usr/local/bin\n/home/user\n",
        vec![TransformConfig::with_params(
            "Split",
            "path",
            &[("delimiter", "/"), ("index", "1")],
        )],
    );
    assert!(ok, "Split: {stderr}");
    // index=1 after splitting "/usr/local/bin" by "/" → ["", "usr", "local", "bin"] → "usr"
    assert!(content.contains("usr"), "split index 1: {content}");
}

#[test]
fn transform_substring() {
    let (ok, content, stderr) = run_transform(
        "code\nABCDEF\nGHIJKL\n",
        vec![TransformConfig::with_params(
            "Substring",
            "code",
            &[("start", "0"), ("length", "3")],
        )],
    );
    assert!(ok, "Substring: {stderr}");
    assert!(content.contains("ABC"), "first 3 chars: {content}");
    assert!(content.contains("GHI"), "first 3 chars: {content}");
    assert!(
        !content.contains("ABCDEF"),
        "should be truncated: {content}"
    );
}

// ===========================================================================
// Numeric transformations
// ===========================================================================

#[test]
fn transform_add() {
    let (ok, content, stderr) = run_transform(
        "value\n10\n20\n30\n",
        vec![TransformConfig::with_params(
            "Add",
            "value",
            &[("value", "5")],
        )],
    );
    assert!(ok, "Add: {stderr}");
    assert!(content.contains("15"), "10+5=15: {content}");
    assert!(content.contains("25"), "20+5=25: {content}");
    assert!(content.contains("35"), "30+5=35: {content}");
}

#[test]
fn runner_applies_stable_index_order_in_lazy_and_nonlazy_modes() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "quantity.csv", "quantity\n1\n");
    let pipeline = dir.path().join("ordered.ncl");
    let source = r#"{
          version = "0.1.0",
          metadata = { description = "Stable index order" },
          io = { has_header = true },
          pipeline = [{
            id = "ordered",
            name = "Ordered",
            input_source = "original",
            transformations = [
              { "type" = "Add", column = "renamed", description = "Add ten", index = 10, params = { value = "10" } },
              { "type" = "Multiply", column = "quantity", description = "Double", index = 0, params = { value = "2" } },
              { "type" = "Add", column = "quantity", description = "Add three", params = { value = "3" } },
              { "type" = "Multiply", column = "renamed", description = "Multiply four", index = 10, params = { value = "4" } },
              { "type" = "Add", column = "quantity", description = "Disabled", index = 0, enabled = false, params = { value = "1000" } },
              { "type" = "RenameColumn", column = "quantity", description = "Rename after index-zero arithmetic", index = 5, params = { new_name = "renamed" } },
            ],
          }],
        }"#;
    write_text(&pipeline, source, "write indexed runner pipeline");

    for no_lazy in [false, true] {
        let output_file = dir
            .path()
            .join(if no_lazy { "nonlazy.csv" } else { "lazy.csv" });
        let mut command = runner();
        command.args([
            "-p",
            pipeline.utf8_or_abort("indexed pipeline path"),
            "-i",
            input.utf8_or_abort("indexed input path"),
            "-o",
            output_file.utf8_or_abort("indexed output path"),
        ]);
        if no_lazy {
            command.arg("--no-lazy");
        }
        let output = command.output_or_abort("run stable index pipeline");
        assert!(
            output.status.success(),
            "runner failed in no-lazy={no_lazy}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let csv = read_text(&output_file, "read indexed output CSV");
        assert_eq!(csv.lines().next(), Some("renamed"), "executor-managed rename must run between numeric operations in no-lazy={no_lazy}: {csv}");
        let value = csv.lines().nth(1).and_then(|line| line.parse::<f64>().ok());
        assert_eq!(
            value,
            Some(60.0),
            "index/tie/default/disabled/managed order wrong in no-lazy={no_lazy}: {csv}"
        );
    }
}
