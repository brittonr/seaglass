use polars::prelude::{col, lit, IntoLazy};
use seaglass_mapping::executor::MappingExecutor;
use seaglass_types::mapping_schema::{FieldReference, MappingDocument};
use std::sync::Once;

fn initialize_mapping_registry() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        seaglass_transformations::init::try_init_builtin_transformations()
            .expect("initialize builtin transformations");
        seaglass_mapping::bridge::register_mapping_transformations()
            .expect("initialize mapping transformations");
    });
}

#[test]
fn round_helper_executes_on_revenue_rows() {
    initialize_mapping_registry();

    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Round revenue", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.round "Revenue" "revenue_rounded" 2],
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("mapping helper must satisfy the strict document contract");
    let input = polars::df! { "Revenue" => &[1.234_f64, 2.785_f64] }
        .expect("create input rows");
    let output = MappingExecutor::new(document).execute(input)
        .expect("execute numeric mapping");
    let rounded = output.column("revenue_rounded")
        .expect("mapped column").f64().expect("floating-point results");
    assert_eq!(rounded.get(0), Some(1.23));
    assert_eq!(rounded.get(1), Some(2.79));
}

#[test]
fn mapping_index_helpers_execute_signed_and_zero_boundaries() {
    initialize_mapping_registry();

    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Index boundaries", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [
        M.substring "Text" "last_character" (-1) 1,
        M.split "Text" "first_component" "," 0,
        M.add_days "Date" "previous_day" (-1),
      ],
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("mapping helpers must satisfy the strict document contract");
    let mut input = polars::df! {
        "Text" => &["alpha,beta", "one,two"],
        "Date" => &[0_i32, 1_i32],
    }
    .expect("create boundary input rows");
    let date = input
        .column("Date")
        .expect("input date column")
        .cast(&polars::prelude::DataType::Date)
        .expect("convert ordinal days to dates");
    input.with_column(date).expect("replace ordinal date column");
    let output = MappingExecutor::new(document)
        .execute(input)
        .expect("execute mapping index boundaries");
    assert_eq!(
        output
            .column("last_character")
            .expect("substring output")
            .str()
            .expect("string output")
            .get(0),
        Some("a")
    );
    assert_eq!(
        output
            .column("first_component")
            .expect("split output")
            .str()
            .expect("string output")
            .get(1),
        Some("one")
    );
    let previous = output
        .column("previous_day")
        .expect("date output")
        .cast(&polars::prelude::DataType::Int32)
        .expect("convert dates to ordinal days");
    let previous = previous.i32().expect("date ordinals");
    assert_eq!(previous.get(0), Some(-1));
    assert_eq!(previous.get(1), Some(0));
}

#[test]
fn mapping_index_helpers_reject_non_integer_arguments() {
    for helper in [
        r#"M.substring "Text" "last_character" 0.5 1"#,
        r#"M.substring "Text" "last_character" 0 (-1)"#,
        r#"M.split "Text" "first_component" "," "zero""#,
        r#"M.add_days "Date" "previous_day" 1.5"#,
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Invalid indices", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [{helper}],
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<MappingDocument>(&source)
                .is_err(),
            "strict mapping must reject invalid helper argument: {helper}"
        );
    }
}

#[test]
fn mapping_range_filters_out_of_bounds_rows_and_defaults_invalid_values() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in
      let V = import "validations.ncl" in {
      metadata = { name = "Validated amounts", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.round "Amount" "amount" 0],
      validation = {
        on_error = "skip",
        validation_rules = [V.mapping_range "amount" 0 10 "Amount out of range"],
      },
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("range helper should satisfy strict mapping contract");
    let input = polars::df! { "Amount" => &[5.0_f64, 11.0_f64] }
        .expect("create range input rows");
    let output = MappingExecutor::new(document)
        .execute(input.clone())
        .expect("skip out-of-range rows");
    let amount = output.column("amount")
        .expect("validated amount")
        .f64()
        .expect("numeric amount");
    assert_eq!(amount.into_no_null_iter().collect::<Vec<_>>(), vec![5.0]);

    let source_with_default = source
        .replace("on_error = \"skip\"", "on_error = \"default\"")
        .replace(
            "V.mapping_range \"amount\" 0 10 \"Amount out of range\"",
            "(V.mapping_range \"amount\" 0 10 \"Amount out of range\") & { default_value = 8 }",
        );
    let document: MappingDocument =
        seaglass_config_nickel::evaluate_mapping_strict_str(&source_with_default)
            .expect("default handling must be accepted by strict mapping contract");
    let output = MappingExecutor::new(document)
        .execute(input)
        .expect("replace out-of-range amount with authored default");
    let amount = output.column("amount")
        .expect("defaulted amount")
        .f64()
        .expect("numeric amount");
    assert_eq!(amount.into_no_null_iter().collect::<Vec<_>>(), vec![5.0, 8.0]);
}

#[test]
fn mapping_strict_contract_matches_runtime_formats_and_validation_rule_domains() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Accepted validation rules", version = "1.0" },
      source = { format = "xml" },
      target = { format = "parquet" },
      mappings = [M.lower "Name" "name"],
      validation = {
        on_error = "default",
        validation_rules = [
          { field = "name", rule = "length", min_length = 2, max_length = 5, default_value = "unknown" },
        ],
      },
    }"#;
    seaglass_config_nickel::evaluate_mapping_strict_str::<MappingDocument>(source)
        .expect("supported endpoint, length bounds, and default values should pass strict mapping");

    let runtime_source = source.replace("format = \"xml\"", "format = \"csv\"")
        .replace("format = \"parquet\"", "format = \"csv\"");
    let runtime_document: MappingDocument =
        seaglass_config_nickel::evaluate_mapping_strict_str(&runtime_source)
            .expect("supported string length mapping");
    let input = polars::df! { "Name" => &["A", "Ada", "Longword"] }
        .expect("create string lengths");
    let output = MappingExecutor::new(runtime_document)
        .execute(input)
        .expect("apply length rule with default");
    let names = output.column("name")
        .expect("mapped names")
        .str()
        .expect("string names");
    assert_eq!(
        [names.get(0), names.get(1), names.get(2)],
        [Some("unknown"), Some("ada"), Some("unknown")],
    );

    for (format, on_error, rule) in [
        ("excel", "skip", "not_null"),
        ("arrow", "skip", "not_null"),
        ("csv", "warn", "not_null"),
        ("csv", "collect", "not_null"),
        ("csv", "skip", "unique"),
        ("csv", "skip", "email"),
        ("csv", "skip", "required"),
        ("csv", "skip", "type"),
        ("csv", "skip", "custom"),
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Unsupported values", version = "1.0" }},
              source = {{ format = "{format}" }},
              target = {{ format = "csv" }},
              mappings = [M.lower "Name" "name"],
              validation = {{
                on_error = "{on_error}",
                validation_rules = [{{ field = "name", rule = "{rule}" }}],
              }},
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&source)
                .is_err(),
            "strict Nickel must reject unsupported format={format} on_error={on_error} rule={rule}"
        );
    }
}

#[test]
fn mapping_strict_rejects_bounds_that_cannot_execute() {
    for rule in [
        r#"{ field = "amount", rule = "range" }"#,
        r#"{ field = "amount", rule = "length" }"#,
        r#"{ field = "amount", rule = "range", min = "0" }"#,
        r#"{ field = "amount", rule = "length", max_length = 1.5 }"#,
        r#"{ field = "amount", rule = "not_null", default_value = { unexpected = true } }"#,
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Invalid bounds", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [M.round "Amount" "amount" 0],
              validation = {{ validation_rules = [{rule}] }},
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&source)
                .is_err(),
            "strict mapping must reject non-executable rule {rule}"
        );
    }
}

#[test]
fn mapping_fail_mode_rejects_false_and_null_rows_but_allows_valid_input() {
    initialize_mapping_registry();
    let name_source = r#"let M = import "mappings.ncl" in
      let V = import "validations.ncl" in {
      metadata = { name = "Required names", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.lower "Name" "name", M.upper "Tag" "_valid_name"],
      validation = {
        on_error = "fail",
        validation_rules = [V.mapping_not_null "name" "Name required"],
      },
    }"#;
    let names: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(name_source)
        .expect("parse required name mapping");
    let invalid_names = polars::df! {
        "Name" => &[Some("Ada"), None],
        "Tag" => &["a", "b"],
    }.expect("create missing name");
    let error = MappingExecutor::new(names.clone()).execute(invalid_names.clone())
        .expect_err("fail mode must reject a null name");
    assert!(error.to_string().contains("name"), "error must identify failed field: {error}");
    let lazy = MappingExecutor::new(names.clone())
        .execute_lazy(invalid_names.clone().lazy())
        .expect("build fail-mode lazy mapping");
    let error = lazy.collect().expect_err("lazy fail mode must reject a null name on collect");
    assert!(error.to_string().contains("name"), "lazy error must identify failed field: {error}");
    let error = MappingExecutor::new(names.clone())
        .execute_lazy(invalid_names.lazy())
        .expect("build lazily projected mapping")
        .select([col("name")])
        .filter(col("name").eq(lit("ada")))
        .limit(1)
        .collect()
        .expect_err("projection, filter, and limit must not hide an invalid row");
    assert!(error.to_string().contains("name"), "projected lazy error must identify failed field: {error}");

    let valid_names = polars::df! {
        "Name" => &[Some("Ada"), Some("Bea")],
        "Tag" => &["a", "b"],
    }.expect("create valid names");
    let output = MappingExecutor::new(names)
        .execute(valid_names)
        .expect("valid names must pass fail mode");
    let names = output.column("name")
        .expect("mapped names")
        .str()
        .expect("string names");
    assert_eq!([names.get(0), names.get(1)], [Some("ada"), Some("bea")]);
    let tags = output.column("_valid_name")
        .expect("user-defined target field must not be replaced by validation flag")
        .str()
        .expect("user-defined string values");
    assert_eq!([tags.get(0), tags.get(1)], [Some("A"), Some("B")]);

    let amount_source = r#"let M = import "mappings.ncl" in
      let V = import "validations.ncl" in {
      metadata = { name = "Bounded amounts", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.round "Amount" "amount" 0],
      validation = {
        on_error = "fail",
        validation_rules = [V.mapping_range "amount" 0 10 "Amount out of range"],
      },
    }"#;
    let amounts: MappingDocument =
        seaglass_config_nickel::evaluate_mapping_strict_str(amount_source)
            .expect("parse bounded amount mapping");
    let invalid_amounts = polars::df! { "Amount" => &[5.0_f64, 11.0_f64] }
        .expect("create out-of-range amount");
    let error = MappingExecutor::new(amounts.clone()).execute(invalid_amounts)
        .expect_err("fail mode must reject an out-of-range amount");
    assert!(error.to_string().contains("amount"), "error must identify failed field: {error}");
    let null_amounts = polars::df! { "Amount" => &[Some(5.0_f64), None] }
        .expect("create null range predicate");
    let error = MappingExecutor::new(amounts).execute(null_amounts)
        .expect_err("fail mode must reject a null range predicate");
    assert!(error.to_string().contains("amount"), "error must identify failed field: {error}");
}

#[test]
fn mapping_empty_validation_rules_preserve_transformed_rows_eager_and_lazy() {
    initialize_mapping_registry();
    let mapping_source = |validation: &str| format!(
        r#"let M = import "mappings.ncl" in {{
          metadata = {{ name = "Optional validation rules", version = "1.0" }},
          source = {{ format = "csv" }},
          target = {{ format = "csv" }},
          mappings = [M.lower "Name" "name"],
          {validation}
        }}"#
    );
    let no_validation: MappingDocument =
        seaglass_config_nickel::evaluate_mapping_strict_str(&mapping_source(""))
            .expect("strict mapping without validation");
    let empty_rules: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(
        &mapping_source(r#"validation = { on_error = "fail", validation_rules = [] },"#),
    )
    .expect("strict mapping permits an empty validation rule list");
    let input = polars::df! { "Name" => &["ADA", "BeA"] }
        .expect("create named rows");
    let baseline = MappingExecutor::new(no_validation)
        .execute(input.clone())
        .expect("map rows without validation");
    let eager = MappingExecutor::new(empty_rules.clone())
        .execute(input.clone())
        .expect("empty validation rules must not prevent eager mapping");
    let lazy = MappingExecutor::new(empty_rules)
        .execute_lazy(input.lazy())
        .expect("plan lazy mapping with empty validation rules")
        .collect()
        .expect("empty validation rules must not prevent lazy mapping");
    let names = baseline.column("name")
        .expect("mapped name column")
        .str()
        .expect("mapped strings");
    assert_eq!([names.get(0), names.get(1)], [Some("ada"), Some("bea")]);
    assert!(baseline.equals(&eager), "empty rules must preserve eager output values");
    assert!(baseline.equals(&lazy), "empty rules must preserve lazy output values");
}

#[test]
fn mapping_length_helper_filters_unicode_by_inclusive_character_count() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in
      let V = import "validations.ncl" in {
      metadata = { name = "Unicode length", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.lower "Name" "name"],
      validation = {
        on_error = "skip",
        validation_rules = [V.mapping_length "name" 2 4 "Expected two to four characters"],
      },
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("mapping_length must emit a strict, executable length rule");
    let input = polars::df! {
        "Name" => &["A", "ÉÉ", "🚀🚀🚀🚀", "ABCDE", "Ada"],
    }.expect("create character-count boundaries");
    let output = MappingExecutor::new(document)
        .execute(input)
        .expect("apply mapping length rule on Unicode and ASCII rows");
    let names = output.column("name")
        .expect("mapped names")
        .str()
        .expect("UTF-8 text");
    assert_eq!(
        [names.get(0), names.get(1), names.get(2)],
        [Some("éé"), Some("🚀🚀🚀🚀"), Some("ada")],
    );
    assert_eq!(output.height(), 3);
}

#[test]
fn mapping_length_and_range_reject_reversed_or_invalid_bounds() {
    for rule in [
        r#"V.mapping_length "name" (-1) 4 "Invalid""#,
        r#"V.mapping_length "name" 2 (-1) "Invalid""#,
        r#"V.mapping_length "name" 1.5 4 "Invalid""#,
        r#"V.mapping_length "name" 2 4294967296 "Invalid""#,
        r#"V.mapping_length "name" 5 2 "Invalid""#,
        r#"V.mapping_range "name" 5 2 "Invalid""#,
        r#"{ field = "name", rule = "length", min_length = 5, max_length = 2 }"#,
        r#"{ field = "name", rule = "range", min = 5, max = 2 }"#,
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in
              let V = import "validations.ncl" in {{
              metadata = {{ name = "Reversed bounds", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [M.lower "Name" "name"],
              validation = {{ validation_rules = [{rule}] }},
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&source)
                .is_err(),
            "strict mapping must reject unsupported bounds: {rule}"
        );
    }
}

#[test]
fn mapping_direct_one_sided_bounds_filter_rows() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "One-sided bounds", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.round "Amount" "amount" 0, M.lower "Name" "name"],
      validation = {
        on_error = "skip",
        validation_rules = [
          { field = "amount", rule = "range", min = 0 },
          { field = "name", rule = "length", max_length = 4 },
        ],
      },
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("strict mapping must retain one-sided bounds");
    let input = polars::df! {
        "Amount" => &[-1.0_f64, 0.0, 9.0],
        "Name" => &["A", "ÉÉ", "Longword"],
    }.expect("create one-sided validation boundaries");
    let output = MappingExecutor::new(document)
        .execute(input)
        .expect("filter rows outside one-sided bounds");
    let amount = output.column("amount")
        .expect("mapped amount")
        .f64()
        .expect("numeric amount");
    let name = output.column("name")
        .expect("mapped name")
        .str()
        .expect("UTF-8 name");
    assert_eq!(output.height(), 1);
    assert_eq!(amount.get(0), Some(0.0));
    assert_eq!(name.get(0), Some("éé"));
}

#[test]
fn mapping_strict_rejects_rules_missing_runtime_requirements() {
    initialize_mapping_registry();
    let input = polars::df! {
        "Name" => &[Some("Ada"), None],
    }.expect("create nullable rows");
    let mut accepted_runtime_errors = Vec::new();
    for (mode, rule) in [
        ("skip", r#"{ field = "name", rule = "regex" }"#),
        ("default", r#"{ field = "name", rule = "not_null" }"#),
        ("default", r#"{ field = "name", rule = "not_null", default_value = "unknown" }, { field = "name", rule = "length", min_length = 2 }"#),
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Missing validation prerequisite", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [M.lower "Name" "name"],
              validation = {{ on_error = "{mode}", validation_rules = [{rule}] }},
            }}"#
        );
        if let Ok(document) = seaglass_config_nickel::evaluate_mapping_strict_str::<MappingDocument>(&source) {
            let error = MappingExecutor::new(document).execute(input.clone())
                .expect_err("missing validation prerequisite must fail execution");
            accepted_runtime_errors.push(format!("{mode} {rule}: {error}"));
        }
    }
    assert!(
        accepted_runtime_errors.is_empty(),
        "strict mapping accepted rules that failed execution: {}",
        accepted_runtime_errors.join("; "),
    );
}

#[test]
fn mapping_strict_regex_preserves_empty_pattern_and_filters_matching_rows() {
    initialize_mapping_registry();
    let input = polars::df! {
        "Name" => &["Ada", "Bob", "Ann"],
    }.expect("create regex candidate rows");
    for (pattern, expected) in [
        ("^a", vec!["ada", "ann"]),
        ("", vec!["ada", "bob", "ann"]),
    ] {
        let source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Regex validation", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [M.lower "Name" "name"],
              validation = {{
                on_error = "skip",
                validation_rules = [{{ field = "name", rule = "regex", pattern = "{pattern}" }}],
              }},
            }}"#
        );
        let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(&source)
            .expect("present regex pattern, including empty, must pass strict authoring");
        let output = MappingExecutor::new(document).execute(input.clone())
            .expect("execute regex validation on mapped rows");
        let names = output.column("name").expect("mapped name column")
            .str().expect("mapped UTF-8 names");
        assert_eq!(output.height(), expected.len());
        for (index, value) in expected.iter().enumerate() {
            assert_eq!(names.get(index), Some(*value), "pattern {pattern:?}, row {index}");
        }
    }
}

#[test]
fn mapping_strict_default_rules_replace_null_and_short_values() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Default validation", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.lower "Name" "name"],
      validation = {
        on_error = "default",
        validation_rules = [
          { field = "name", rule = "not_null", default_value = "unknown" },
          { field = "name", rule = "length", min_length = 2, default_value = "n/a" },
        ],
      },
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("each default-mode rule has a scalar default value");
    let input = polars::df! {
        "Name" => &[Some("ADA"), None, Some("B"), Some("BOB")],
    }.expect("create valid, missing, and short names");
    let output = MappingExecutor::new(document).execute(input)
        .expect("default rules replace only invalid mapped values");
    let names = output.column("name").expect("mapped name column")
        .str().expect("mapped UTF-8 names");
    assert_eq!(
        [names.get(0), names.get(1), names.get(2), names.get(3)],
        [Some("ada"), Some("unknown"), Some("n/a"), Some("bob")],
    );
}

#[test]
fn mapping_concat_joins_four_exactly_named_columns_and_skips_null_values() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Multi-source addresses", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [
        M.concat ["Address,Line1", "City", "State", "ZipCode"] "full_address" ", ",
      ],
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("mapping helper should satisfy strict authored contract");
    let input = polars::df! {
        "Address,Line1" => &[Some("123 Main"), None, None],
        "City" => &[Some("Seattle"), Some("Portland"), None],
        "State" => &[Some("WA"), Some("OR"), None],
        "ZipCode" => &[Some("98101"), None, None],
    }.expect("create multi-column nullable input");
    let output = MappingExecutor::new(document.clone())
        .execute(input.clone())
        .expect("execute four-source concatenate mapping");
    let addresses = output.column("full_address")
        .expect("mapped output name")
        .str()
        .expect("UTF-8 concatenated text");
    assert_eq!(
        [addresses.get(0), addresses.get(1), addresses.get(2)],
        [Some("123 Main, Seattle, WA, 98101"), Some("Portland, OR"), Some("")],
    );
    assert_eq!(output.get_column_names(), &["full_address"]);

    seaglass_mapping::parser::MappingParser::parse(source)
        .expect("parser metadata must accept mapped multi-source concatenate");
    let missing_zip = polars::df! {
        "Address,Line1" => &["123 Main"],
        "City" => &["Seattle"],
        "State" => &["WA"],
    }.expect("create input missing a required source column");
    let error = MappingExecutor::new(document).execute(missing_zip)
        .expect_err("missing ZipCode must fail instead of producing incomplete addresses");
    assert!(error.to_string().contains("ZipCode"), "missing source field must be identified: {error}");
}

#[test]
fn mapping_concat_rejects_single_source_and_invalid_separator() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Required concat columns", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.concat ["First", "Second"] "full_name" " "],
    }"#;
    let document: MappingDocument = seaglass_config_nickel::evaluate_mapping_strict_str(source)
        .expect("two-source concatenate document");
    let input = polars::df! {
        "First" => &["Ada"],
        "Second" => &["Lovelace"],
    }.expect("create two-source input");

    let mut one_source = document.clone();
    one_source.mappings[0].source_field = FieldReference::Multiple(vec!["First".to_string()]);
    let parse_error = seaglass_mapping::parser::MappingParser::validate_document_with_catalog(
        &one_source,
        &seaglass_transformations::registry::GlobalTransformationRegistryProvider,
    ).expect_err("metadata parser must reject a one-source concatenate list");
    assert!(parse_error.to_string().contains("at least two"), "{parse_error}");
    let error = MappingExecutor::new(one_source).execute(input.clone())
        .expect_err("direct execution must also reject a one-source concatenate");
    assert!(error.to_string().contains("at least two"), "{error}");

    let mut invalid_separator = document;
    invalid_separator.mappings[0].params.as_mut()
        .expect("separator params")
        .insert("separator".to_string(), serde_json::json!(42));
    let error = MappingExecutor::new(invalid_separator).execute(input)
        .expect_err("direct execution must reject a non-string separator");
    assert!(error.to_string().contains("string separator"), "{error}");

    for rule in [
        r#"M.concat ["First"] "full_name" " ""#,
        r#"{ source_field = ["First"], target_field = "full_name", transformation_type = "Concatenate", params = { separator = " " } }"#,
    ] {
        let authored = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Too few sources", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [{rule}],
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<serde_json::Value>(&authored)
                .is_err(),
            "strict authoring must reject a single concatenate source: {rule}"
        );
    }
}

#[test]
fn customer_mapping_fixtures_execute_complete_documents() {
    initialize_mapping_registry();
    let input = polars::df! {
        "CustomerID" => &["C001", "C002"],
        "FullName" => &["Ada Lovelace", "Grace Hopper"],
        "EmailAddress" => &["ADA@EXAMPLE.COM", "GRACE@EXAMPLE.ORG"],
        "PhoneNumber" => &["(555) 123-4567", "(212) 555-0000"],
        "Status" => &["Active", "Pending"],
        "RegistrationDate" => &["01/17/2025", "01/18/2025"],
        "AddressLine1" => &[Some("1 Main"), None],
        "City" => &["Seattle", "Arlington"],
        "State" => &["WA", "VA"],
        "ZipCode" => &["98101", "22201"],
        "AccountType" => &["Premium", "Enterprise"],
        "Revenue" => &[12.345_f64, -2.785_f64],
        "Notes" => &["  Hello  world  ", "  Data  Science  "],
    }.expect("create complete customer export rows");
    for fixture in ["customer_mapping.ncl", "customer_mapping_v2.ncl"] {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../examples/mappings")
            .join(fixture);
        seaglass_config_nickel::evaluate_mapping_strict_file::<MappingDocument>(&path)
            .expect("authored customer fixture must satisfy the strict contract");
        let document = seaglass_mapping::parser::MappingParser::parse_file(&path)
            .unwrap_or_else(|error| panic!("{fixture} must pass registry validation: {error}"));
        let output = MappingExecutor::new(document)
            .execute(input.clone())
            .unwrap_or_else(|error| panic!("{fixture} must execute every mapping: {error}"));
        assert_eq!(output.height(), 2, "{fixture} must retain both valid customers");
        for (field, expected) in [
            ("customer_id", ["C001", "C002"]),
            ("first_name", ["Ada", "Grace"]),
            ("last_name", ["Lovelace", "Hopper"]),
            ("email", ["ada@example.com", "grace@example.org"]),
            ("phone_normalized", ["5551234567", "2125550000"]),
            ("is_active", ["true", "true"]),
            ("full_address", ["1 Main, Seattle, WA, 98101", "Arlington, VA, 22201"]),
            ("account_tier", ["gold", "platinum"]),
        ] {
            let strings = output.column(field)
                .unwrap_or_else(|error| panic!("{fixture} missing {field}: {error}"))
                .str()
                .expect("mapped text");
            assert_eq!([strings.get(0), strings.get(1)], [Some(expected[0]), Some(expected[1])], "{fixture} {field}");
        }
        let dates = output.column("created_at")
            .expect("parsed registration date");
        assert_eq!(dates.dtype(), &polars::prelude::DataType::Date, "{fixture} date mapping");
        if fixture == "customer_mapping_v2.ncl" {
            let revenues = output.column("revenue_rounded")
                .expect("v2 revenue output")
                .f64()
                .expect("floating point revenue");
            assert_eq!([revenues.get(0), revenues.get(1)], [Some(12.35), Some(-2.79)]);
            let notes = output.column("notes_cleaned")
                .expect("v2 normalized notes")
                .str()
                .expect("normalized text");
            assert_eq!([notes.get(0), notes.get(1)], [Some("Hello world"), Some("Data Science")]);
        }
    }
}

#[test]
fn fill_null_helper_parses_and_preserves_non_null_strings() {
    initialize_mapping_registry();
    let source = r#"let M = import "mappings.ncl" in {
      metadata = { name = "Fill missing nicknames", version = "1.0" },
      source = { format = "csv" },
      target = { format = "csv" },
      mappings = [M.fill_null "Nickname" "nickname" "unknown"],
    }"#;
    seaglass_config_nickel::evaluate_mapping_strict_str::<MappingDocument>(source)
        .expect("fill-null helper must satisfy strict authoring");
    let document = seaglass_mapping::parser::MappingParser::parse(source)
        .expect("fill-null helper must satisfy registered transformation metadata");
    let input = polars::df! {
        "Nickname" => &[Some("Ada"), None, Some("")],
    }.expect("create nullable nickname rows");
    let output = MappingExecutor::new(document).execute(input)
        .expect("execute fill-null mapping");
    let names = output.column("nickname").expect("renamed mapped column")
        .str().expect("string nicknames");
    assert_eq!(
        [names.get(0), names.get(1), names.get(2)],
        [Some("Ada"), Some("unknown"), Some("")],
    );

    for rule in [
        r#"M.fill_null "Nickname" "nickname" 42"#,
        r#"M.mapping_with "Nickname" "nickname" "FillNull" { default = "unknown" }"#,
    ] {
        let invalid_source = format!(
            r#"let M = import "mappings.ncl" in {{
              metadata = {{ name = "Invalid fill", version = "1.0" }},
              source = {{ format = "csv" }},
              target = {{ format = "csv" }},
              mappings = [{rule}],
            }}"#
        );
        assert!(
            seaglass_config_nickel::evaluate_mapping_strict_str::<MappingDocument>(&invalid_source)
                .is_err(),
            "strict authoring must reject invalid FillNull value parameters: {rule}"
        );
    }
}
