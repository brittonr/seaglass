use super::*;

const NICKEL_DEPTH_OVERAGE: u32 = 10;

#[test]
fn depth_capacity_matches_public_limit() {
    assert_eq!(
        usize::try_from(DEFAULT_MAX_NICKEL_SOURCE_DEPTH),
        Ok(SOURCE_DEPTH_CAPACITY)
    );
}

#[test]
fn typical_pipeline_admitted() {
    let source = r#"{ io = { input_files = ["a.csv"], input_format = "csv", output_file = "o.csv", output_format = "csv" }, metadata = { description = "ok" }, pipeline = [], version = "0.1.0" }"#;
    validate_nickel_source_depth(source).expect("typical pipeline admitted");
}

#[test]
fn brackets_inside_strings_are_data() {
    let source = "{ description = \"[[[\" }";
    validate_nickel_source_depth(source).expect("string delimiters are not structure");
}

#[test]
fn comments_do_not_count_toward_depth() {
    let commented = "#[ not depth\n { ok = 1 }";
    validate_nickel_source_depth(commented).expect("line comment ignored");
    let block = "/* [[[[ */ { ok = 1 }";
    validate_nickel_source_depth(block).expect("block comment ignored");
}

fn nested_expression(depth: u32, value: &str) -> String {
    let mut source = String::new();
    for _ in 0..depth {
        source.push('(');
    }
    source.push_str(value);
    for _ in 0..depth {
        source.push(')');
    }
    source
}

fn interpolation(percent_count: usize, expression: &str) -> String {
    if percent_count == 0 {
        return format!("\"%{{{expression}}}\"");
    }
    let percents = "%".repeat(percent_count);
    format!("m{percents}\"{percents}{{{expression}}}\"{percents}")
}

#[test]
fn multiline_quotes_and_structural_characters_remain_literal() {
    let depth = DEFAULT_MAX_NICKEL_SOURCE_DEPTH.saturating_add(NICKEL_DEPTH_OVERAGE);
    let literal = format!("quote \" λ \\ {} # /*", nested_expression(depth, "literal"));
    for percent_count in [1, 2] {
        let percents = "%".repeat(percent_count);
        let source = format!("m{percents}\"{literal}\"{percents}");
        assert_eq!(
            crate::evaluate_str::<String>(&source).expect("valid multiline text"),
            literal
        );
    }
}

#[test]
fn interpolation_expressions_obey_the_source_depth_boundary() {
    for percent_count in [0, 1, 2] {
        let allowed =
            nested_expression(DEFAULT_MAX_NICKEL_SOURCE_DEPTH.saturating_sub(1), "\"ok\"");
        assert_eq!(
            crate::evaluate_str::<String>(&interpolation(percent_count, &allowed))
                .expect("interpolation exactly at the depth limit"),
            "ok"
        );
        let excessive = nested_expression(DEFAULT_MAX_NICKEL_SOURCE_DEPTH, "\"ok\"");
        let error = crate::evaluate_str::<String>(&interpolation(percent_count, &excessive))
            .expect_err("interpolation must not bypass the source depth limit");
        assert!(matches!(
            error,
            seaglass_nickel_eval::NickelError::Evaluation { .. }
        ));
    }
}

#[test]
fn nested_interpolated_strings_obey_the_source_depth_boundary() {
    let mut source = String::from("\"ok\"");
    for _ in 0..DEFAULT_MAX_NICKEL_SOURCE_DEPTH {
        source = interpolation(0, &source);
    }
    assert!(validate_nickel_source_depth(&source).is_ok());
    let error = validate_nickel_source_depth(&interpolation(0, &source))
        .expect_err("nested strings must not reset structural depth");
    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::Evaluation { .. }
    ));
}

#[test]
fn escaped_interpolation_markers_remain_literal() {
    let depth = DEFAULT_MAX_NICKEL_SOURCE_DEPTH.saturating_add(NICKEL_DEPTH_OVERAGE);
    let expression = nested_expression(depth, "literal");
    let literal = format!("%{{{expression}}}");
    for source in [format!("\"\\{literal}\""), format!("m%%\"{literal}\"%%")] {
        assert_eq!(
            crate::evaluate_str::<String>(&source).expect("literal interpolation marker"),
            literal
        );
    }
}

#[test]
fn interpolation_restores_each_enclosing_string_mode() {
    let literal = format!(
        "inner \" {}",
        nested_expression(
            DEFAULT_MAX_NICKEL_SOURCE_DEPTH.saturating_add(NICKEL_DEPTH_OVERAGE),
            "text"
        )
    );
    let expression = format!("({{ value = m%%\"{literal}\"%% }}).value");
    let source = format!("\"before %{{{expression}}} after\"");
    assert_eq!(
        crate::evaluate_str::<String>(&source).expect("nested string modes"),
        format!("before {literal} after")
    );
}
