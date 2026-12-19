    #[test]
    fn upper_string() {
        let schema = sample_schema();
        for function in ["UPPER", "UCASE", "LOWER", "LCASE"] {
            for input in ["name", "NULL", "missing"] {
                let expression = format!("{function}({input})");
                assert_eq!(check_expr(&expression, &schema).expect("case conversion input"), ExprType::String, "{expression}");
            }
            let expression = format!("COALESCE({function}(name), first_name)");
            assert_eq!(check_expr(&expression, &schema).expect("string composition"), ExprType::String, "{expression}");
        }
    }

    #[test]
    fn case_functions_require_exactly_one_argument() {
        let schema = sample_schema();
        for function in ["UPPER", "UCASE", "LOWER", "LCASE"] {
            for arguments in ["", "name, first_name"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn case_functions_reject_nonstring_operands_and_invalid_compositions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["UPPER", "UCASE", "LOWER", "LCASE"] {
            for input in ["quantity", "price", "active", "day", "event_time"] {
                let expression = format!("{function}({input})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("{function}(name) + quantity"), format!("COALESCE({function}(name), quantity)"), format!("{function}(name AND active)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn trim_functions_infer_strings_for_supported_operands() {
        let schema = sample_schema();
        for function in ["BTRIM", "LTRIM", "RTRIM"] {
            for arguments in ["name", "NULL", "missing", "name, first_name", "NULL, first_name", "name, NULL", "name, missing", "missing, first_name"] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("trim operands"), ExprType::String, "{expression}");
            }
            let expression = format!("COALESCE({function}(name, first_name), last_name)");
            assert_eq!(check_expr(&expression, &schema).expect("string composition"), ExprType::String, "{expression}");
        }
    }

    #[test]
    fn trim_functions_reject_nonstring_operands_in_both_roles() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["BTRIM", "LTRIM", "RTRIM"] {
            for invalid in ["quantity", "price", "active", "day", "event_time"] {
                let expression = format!("{function}({invalid})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                for peer in ["name", "NULL", "missing"] {
                    for expression in [format!("{function}({invalid}, {peer})"), format!("{function}({peer}, {invalid})")] {
                        assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                    }
                }
            }
        }
    }

    #[test]
    fn trim_functions_reject_invalid_arity_children_and_compositions() {
        let schema = sample_schema();
        for function in ["BTRIM", "LTRIM", "RTRIM"] {
            for arguments in ["", "name, first_name, last_name", "name AND active", "name, first_name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("{function}(name) + quantity"), format!("COALESCE({function}(name), quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn length_string() {
        let schema = sample_schema();
        for function in ["LENGTH", "LEN", "CHAR_LENGTH", "CHARACTER_LENGTH", "OCTET_LENGTH", "BYTE_LENGTH", "BIT_LENGTH"] {
            for input in ["name", "NULL", "missing"] {
                let expression = format!("{function}({input})");
                assert_eq!(check_expr(&expression, &schema).expect("string length"), ExprType::Integer, "{expression}");
            }
            let integer = format!("COALESCE({function}(name), quantity)");
            assert_eq!(check_expr(&integer, &schema).expect("integer length composition"), ExprType::Integer, "{integer}");
            let float = format!("{function}(name) + price");
            assert_eq!(check_expr(&float, &schema).expect("float length composition"), ExprType::Float, "{float}");
        }
    }

    #[test]
    fn concatenation_infers_strings_for_native_coercions_and_separator_only_calls() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for expression in ["CONCAT(name, first_name)", "CONCAT(name, quantity, price, active, day, event_time, NULL, missing)", "CONCAT_WS('-', name, first_name)", "CONCAT_WS('', name, quantity, price, active, day, event_time, NULL, missing)", "CONCAT_WS('-')", "CONCAT_WS(NULL)", "CONCAT_WS(NULL, name, quantity)", "COALESCE(CONCAT_WS('-', name), first_name)"] {
            assert_eq!(check_expr(expression, &schema).expect("native concatenation types"), ExprType::String, "{expression}");
        }
    }

    #[test]
    fn concatenation_rejects_missing_values_nonliteral_separators_and_wildcards() {
        let schema = sample_schema();
        for expression in ["CONCAT()", "CONCAT(name)", "CONCAT(NULL)", "CONCAT_WS()", "CONCAT_WS(name, first_name)", "CONCAT_WS(missing, name)", "CONCAT_WS(1, name)", "CONCAT_WS(TRUE, name)", "CONCAT_WS(('-'), name)", "CONCAT_WS(CAST('-' AS STRING), name)", "CONCAT(name, *)", "CONCAT_WS('-', name, *)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn concatenation_checks_children_and_string_result_compositions() {
        let schema = sample_schema();
        for expression in ["CONCAT(name, name AND active)", "CONCAT(NULL, name + quantity)", "CONCAT_WS('-', name, name AND active)", "CONCAT_WS(NULL, name + quantity)", "CONCAT_WS('-', name) AND active", "CONCAT_WS('-', name) + quantity", "COALESCE(CONCAT_WS('-', name), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn length_functions_require_exactly_one_argument() {
        let schema = sample_schema();
        for function in ["LENGTH", "LEN", "CHAR_LENGTH", "CHARACTER_LENGTH", "OCTET_LENGTH", "BYTE_LENGTH", "BIT_LENGTH"] {
            for arguments in ["", "name, first_name"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn length_functions_reject_nonstring_inputs_and_invalid_compositions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["LENGTH", "LEN", "CHAR_LENGTH", "CHARACTER_LENGTH", "OCTET_LENGTH", "BYTE_LENGTH", "BIT_LENGTH"] {
            for input in ["quantity", "price", "active", "day", "event_time"] {
                let expression = format!("{function}({input})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("UPPER({function}(name))"), format!("COALESCE({function}(name), name)"), format!("{function}(name + quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn replace_infers_string_for_nullable_and_unknown_operands() {
        let schema = sample_schema();
        for expression in ["REPLACE(name, first_name, last_name)", "REPLACE(NULL, first_name, last_name)", "REPLACE(name, NULL, last_name)", "REPLACE(name, first_name, NULL)", "REPLACE(missing, first_name, last_name)", "REPLACE(name, missing, last_name)", "REPLACE(name, first_name, missing)"] {
            assert_eq!(check_expr(expression, &schema).expect("string-compatible replacement"), ExprType::String, "{expression}");
        }
    }

    #[test]
    fn replace_rejects_nonstring_operands_independently_in_every_role() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for invalid in ["quantity", "price", "active", "day", "event_time"] {
            for peer in ["name", "NULL", "missing"] {
                for role in 0..3 {
                    let mut arguments = [peer; 3];
                    arguments[role] = invalid;
                    let expression = format!("REPLACE({}, {}, {})", arguments[0], arguments[1], arguments[2]);
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }

    #[test]
    fn replace_rejects_wrong_arity_and_malformed_children() {
        let schema = sample_schema();
        for expression in ["REPLACE()", "REPLACE(name)", "REPLACE(name, first_name)", "REPLACE(name, first_name, last_name, 'extra')", "REPLACE(name AND active, first_name, last_name)", "REPLACE(name, first_name + quantity, last_name)", "REPLACE(name, first_name, NOT quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn overlay_infers_string_with_length_sensitive_replacement_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for input in ["name", "NULL", "missing_input"] {
            for replacement in ["first_name", "NULL", "missing_replacement"] {
                let expression = format!("OVERLAY({input} PLACING {replacement} FROM 1)");
                assert_eq!(check_expr(&expression, &schema).expect("default overlay length"), ExprType::String, "{expression}");
            }
            for replacement in ["first_name", "quantity", "price", "active", "day", "event_time", "NULL", "missing_replacement"] {
                let expression = format!("OVERLAY({input} PLACING {replacement} FROM 1 FOR 2)");
                assert_eq!(check_expr(&expression, &schema).expect("explicit overlay length"), ExprType::String, "{expression}");
            }
        }
        for bound in ["quantity", "price", "name", "active", "day", "event_time", "NULL", "missing_bound"] {
            for expression in [format!("OVERLAY(name PLACING 'Z' FROM {bound})"), format!("OVERLAY(name PLACING 'Z' FROM 1 FOR {bound})")] {
                assert_eq!(check_expr(&expression, &schema).expect("native bound cast"), ExprType::String, "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(OVERLAY(name PLACING 'Z' FROM 1), first_name)", &schema).expect("string composition"), ExprType::String);
    }

    #[test]
    fn overlay_rejects_invalid_sources_default_replacements_and_nested_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for operand in ["quantity", "price", "active", "day", "event_time"] {
            for expression in [format!("OVERLAY({operand} PLACING NULL FROM 1)"), format!("OVERLAY({operand} PLACING missing FROM 1 FOR 1)"), format!("OVERLAY(name PLACING {operand} FROM 1)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["OVERLAY((name + quantity) PLACING 'Z' FROM 1)", "OVERLAY(name PLACING (name AND active) FROM 1)", "OVERLAY(name PLACING (name AND active) FROM 1 FOR 1)", "OVERLAY(name PLACING 'Z' FROM (NOT quantity))", "OVERLAY(NULL PLACING 'Z' FROM 1 FOR (name + quantity))", "OVERLAY(name PLACING 'Z' FROM 1) AND active", "OVERLAY(name PLACING 'Z' FROM 1) + quantity", "COALESCE(OVERLAY(name PLACING 'Z' FROM 1), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn overlay_enforces_depth_on_every_operand_with_and_without_length() {
        type Ast = sqlparser::ast::Expr;
        let schema = sample_schema();
        for with_length in [false, true] {
            for branch in ["input", "replacement", "start", "length"] {
                if branch == "length" && !with_length { continue; }
                for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                    let mut child = Ast::Identifier(sqlparser::ast::Ident::new(if matches!(branch, "input" | "replacement") { "name" } else { "quantity" }));
                    for _ in 0..nesting.saturating_sub(1) { child = Ast::Nested(Box::new(child)); }
                    let mut child = Some(child);
                    let mut operand = |role: &str, identifier: &str| Box::new(if role == branch { child.take().expect("selected overlay child") } else { Ast::Identifier(sqlparser::ast::Ident::new(identifier)) });
                    let expression = Ast::Overlay {
                        expr: operand("input", "name"), overlay_what: operand("replacement", "name"),
                        overlay_from: operand("start", "quantity"), overlay_for: with_length.then(|| operand("length", "quantity")),
                    };
                    let result = check(&expression, &schema);
                    if nesting == MAX_DEPTH { assert_eq!(result.expect("overlay at depth boundary"), ExprType::String, "{branch}: length {with_length}"); }
                    else { assert!(result.is_err(), "{branch}: length {with_length}, depth {nesting}"); }
                }
            }
        }
    }

    #[test]
    fn position_and_search_aliases_infer_integer_with_native_needle_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for needle in ["first_name", "quantity", "price", "active", "day", "event_time", "NULL", "missing"] {
            for expression in [format!("POSITION({needle} IN name)"), format!("INSTR(name, {needle})"), format!("STRPOS(name, {needle})"), format!("LOCATE({needle}, name)"), format!("CHARINDEX({needle}, name)")] {
                assert_eq!(check_expr(&expression, &schema).expect("search needle"), ExprType::Integer, "{expression}");
            }
        }
        for expression in ["POSITION(name IN NULL)", "POSITION(name IN missing)", "STRPOS(NULL, name)", "LOCATE(name, missing)", "POSITION(first_name IN name) + quantity", "COALESCE(POSITION(first_name IN name), quantity)"] {
            assert_eq!(check_expr(expression, &schema).expect("nullable or numeric search"), ExprType::Integer, "{expression}");
        }
    }

    #[test]
    fn search_rejects_invalid_haystacks_children_arity_and_compositions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for haystack in ["quantity", "price", "active", "day", "event_time"] {
            for expression in [format!("POSITION(NULL IN {haystack})"), format!("INSTR({haystack}, name)"), format!("STRPOS({haystack}, name)"), format!("LOCATE(name, {haystack})"), format!("CHARINDEX(name, {haystack})")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for function in ["INSTR", "STRPOS", "LOCATE", "CHARINDEX"] {
            for arguments in ["", "name", "name, name, name"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["POSITION((name AND active) IN name)", "POSITION(name IN (name + quantity))", "INSTR(name, name AND active)", "POSITION(name IN name) AND active", "UPPER(POSITION(name IN name))", "CHARINDEX(name, name) OR active", "COALESCE(STRPOS(name, name), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn position_enforces_depth_on_both_operands() {
        type Ast = sqlparser::ast::Expr;
        let schema = sample_schema();
        for needle_branch in [true, false] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut child = Ast::Identifier(sqlparser::ast::Ident::new("name"));
                for _ in 0..nesting.saturating_sub(1) { child = Ast::Nested(Box::new(child)); }
                let peer = Ast::Identifier(sqlparser::ast::Ident::new("name"));
                let (needle, haystack) = if needle_branch { (child, peer) } else { (peer, child) };
                let expression = Ast::Position { expr: Box::new(needle), r#in: Box::new(haystack) };
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH { assert_eq!(result.expect("position at depth boundary"), ExprType::Integer); }
                else { assert!(result.is_err(), "needle branch {needle_branch}: {nesting}"); }
            }
        }
    }

    #[test]
    fn substring_infers_strings_for_supported_bound_forms() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for input in ["name", "NULL", "missing"] {
            for expression in [format!("SUBSTRING({input})"), format!("SUBSTRING({input} FOR 2)"), format!("SUBSTRING({input} FROM 2 FOR 2)")] {
                assert_eq!(check_expr(&expression, &schema).expect("substring syntax"), ExprType::String, "{expression}");
            }
            for function in ["SUBSTRING", "SUBSTR"] {
                for start in ["quantity", "price", "active", "NULL", "missing_start"] {
                    let expression = format!("{function}({input}, {start})");
                    assert_eq!(check_expr(&expression, &schema).expect("substring start"), ExprType::String, "{expression}");
                }
                for length in ["quantity", "price", "date_value", "event_time", "NULL", "missing_length"] {
                    let expression = format!("{function}({input}, 1, {length})");
                    assert_eq!(check_expr(&expression, &schema).expect("substring length"), ExprType::String, "{expression}");
                }
            }
        }
    }

    #[test]
    fn substring_rejects_invalid_sources_bounds_arity_and_compositions() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["SUBSTRING", "SUBSTR"] {
            for expression in [
                format!("{function}(quantity, 1)"), format!("{function}(name, name)"),
                format!("{function}(name, date_value)"), format!("{function}(name, event_time)"),
                format!("{function}(NULL, 1, active)"), format!("{function}(name, 1, name)"),
                format!("{function}(name + quantity, 1)"), format!("{function}(name, NOT quantity)"),
                format!("{function}(name, 1, name AND active)"),
            ] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["SUBSTR()", "SUBSTR(name)", "SUBSTR(name, 1, 2, 3)", "SUBSTRING(name, 1) AND active", "SUBSTRING(name, 1) + quantity"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn substring_enforces_depth_on_source_and_both_bounds() {
        type Ast = sqlparser::ast::Expr;
        let schema = sample_schema();
        for branch in ["input", "start", "length"] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(sqlparser::ast::Ident::new(if branch == "input" { "name" } else { "quantity" }));
                if branch == "input" {
                    for _ in 0..nesting {
                        expression = Ast::Substring { expr: Box::new(expression), substring_from: None, substring_for: None, special: false };
                    }
                } else {
                    for _ in 0..nesting.saturating_sub(1) {
                        expression = Ast::UnaryOp { op: sqlparser::ast::UnaryOperator::Plus, expr: Box::new(expression) };
                    }
                    let (start, length) = if branch == "start" { (Some(Box::new(expression)), None) } else { (None, Some(Box::new(expression))) };
                    expression = Ast::Substring { expr: Box::new(Ast::Identifier(sqlparser::ast::Ident::new("name"))), substring_from: start, substring_for: length, special: false };
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("substring at depth boundary"), ExprType::String, "{branch}");
                } else {
                    assert!(result.is_err(), "{branch}: {nesting}");
                }
            }
        }
    }

    #[test]
    fn trim_infers_string_for_supported_nullable_and_unknown_operands() {
        let schema = sample_schema();
        for input in ["name", "NULL", "missing"] {
            let expression = format!("TRIM({input})");
            assert_eq!(check_expr(&expression, &schema).expect("TRIM input"), ExprType::String, "{expression}");
            for characters in ["'x'", "NULL", "missing_characters"] {
                for expression in [
                    format!("TRIM({characters} FROM {input})"),
                    format!("TRIM(LEADING {characters} FROM {input})"),
                    format!("TRIM(TRAILING {characters} FROM {input})"),
                    format!("TRIM(BOTH {characters} FROM {input})"),
                    format!("TRIM({input}, {characters})"),
                ] {
                    assert_eq!(check_expr(&expression, &schema).expect("TRIM character set"), ExprType::String, "{expression}");
                }
            }
        }
        assert_eq!(check_expr("COALESCE(TRIM(name), 'fallback')", &schema).expect("TRIM composition"), ExprType::String);
    }

    #[test]
    fn trim_rejects_invalid_input_character_sets_and_compositions() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for invalid in ["quantity", "price", "active", "date_value", "event_time"] {
            for expression in [format!("TRIM({invalid})"), format!("TRIM(NULL FROM {invalid})"), format!("TRIM({invalid} FROM name)"), format!("TRIM(NULL, {invalid})")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["TRIM(name + quantity)", "TRIM((name AND active) FROM name)", "TRIM(name, NOT quantity)", "TRIM(name) + quantity", "TRIM(name) AND active", "LENGTH(TRIM(quantity))"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
        for characters in [Vec::new(), vec![sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString("x".into())); 2]] {
            let expression = sqlparser::ast::Expr::Trim {
                expr: Box::new(sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new("name"))),
                trim_where: None, trim_what: None, trim_characters: Some(characters),
            };
            assert!(check(&expression, &schema).is_err());
        }
    }

    #[test]
    fn trim_enforces_depth_on_input_and_both_character_set_forms() {
        type Ast = sqlparser::ast::Expr;
        let schema = sample_schema();
        for branch in ["input", "what", "characters"] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(sqlparser::ast::Ident::new("name"));
                for _ in 0..nesting {
                    let name = Box::new(Ast::Identifier(sqlparser::ast::Ident::new("name")));
                    expression = match branch {
                        "input" => Ast::Trim { expr: Box::new(expression), trim_where: None, trim_what: None, trim_characters: None },
                        "what" => Ast::Trim { expr: name, trim_where: None, trim_what: Some(Box::new(expression)), trim_characters: None },
                        _ => Ast::Trim { expr: name, trim_where: None, trim_what: None, trim_characters: Some(vec![expression]) },
                    };
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("TRIM at depth boundary"), ExprType::String, "{branch}");
                } else {
                    assert!(result.is_err(), "{branch}: {nesting}");
                }
            }
        }
    }

    #[test]
    fn concat_strings() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CONCAT(first_name, ' ', last_name)", &s).unwrap(),
            ExprType::String
        );
    }

    #[test]
    fn concat_operator_accepts_every_modeled_operand_type_like_native() {
        let mut schema = sample_schema();
        schema.insert("null_value".to_string(), ExprType::Null);
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        let operands = ["name", "NULL", "missing", "null_value", "quantity", "price", "active", "date_value", "event_time"];
        for left in operands {
            for right in operands {
                let expression = format!("{left} || {right}");
                assert_eq!(check_expr(&expression, &schema).expect("native converts operands to text"), ExprType::String, "{expression}");
            }
        }
        // Operand errors still surface through concatenation.
        assert!(check_expr("name || (active + name)", &schema).is_err());
    }

    // ── Math functions ───────────────────────────────────────────────────

    #[test]
    fn abs_numeric() {
        let schema = sample_schema();
        for (operand, expected) in [("quantity", ExprType::Integer), ("price", ExprType::Float), ("NULL", ExprType::Float), ("missing", ExprType::Float)] {
            let expression = format!("ABS({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("absolute value input"), expected, "{expression}");
        }
        assert_eq!(check_expr("COALESCE(ABS(quantity), age)", &schema).expect("integer composition"), ExprType::Integer);
        assert_eq!(check_expr("ABS(quantity) + price", &schema).expect("floating composition"), ExprType::Float);
    }

    #[test]
    fn abs_requires_exactly_one_argument() {
        let schema = sample_schema();
        for expression in ["ABS()", "ABS(quantity, price)", "ABS(NULL, age)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn abs_keeps_operand_child_and_result_type_errors() {
        let schema = sample_schema();
        for expression in ["ABS(name)", "ABS(name AND active)", "ABS(quantity) AND active", "UPPER(ABS(quantity))", "COALESCE(ABS(quantity), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn string_predicates_infer_boolean_and_keep_native_pattern_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["STARTS_WITH", "ENDS_WITH", "CONTAINS"] {
            for source in ["name", "NULL", "missing"] {
                for pattern in ["first_name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                    let expression = format!("{function}({source}, {pattern})");
                    assert_eq!(check_expr(&expression, &schema).expect("native pattern coercion and inference null tolerance"), ExprType::Boolean, "{expression}");
                }
            }
            let expression = format!("{function}(name, quantity) AND active");
            assert_eq!(check_expr(&expression, &schema).expect("Boolean composition"), ExprType::Boolean, "{expression}");
        }
    }

    #[test]
    fn string_predicates_reject_wrong_arity_sources_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["STARTS_WITH", "ENDS_WITH", "CONTAINS"] {
            for arguments in ["", "name", "name, name, name", "quantity, name", "price, NULL", "active, missing", "day, name", "moment, name", "name AND active, first_name", "name, name + quantity", "NULL, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name, quantity) + price"), format!("UPPER({function}(name, active))"), format!("COALESCE({function}(name, NULL), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn regex_operators_reject_known_nonstring_sources_even_with_null_patterns() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for operator in ["~", "!~", "~*", "!~*"] {
            for source in ["quantity", "price", "active", "day", "moment", "1", "TRUE", "CAST(NULL AS BIGINT)", "CAST(NULL AS DATE)"] {
                for pattern in ["'x'", "NULL", "missing"] {
                    let expression = format!("{source} {operator} {pattern}");
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }

    #[test]
    fn regex_operators_preserve_nullable_sources_pattern_coercions_and_child_checks() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for operator in ["~", "!~", "~*", "!~*"] {
            for source in ["name", "NULL", "missing", "CAST(quantity AS STRING)"] {
                for pattern in ["first_name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                    let expression = format!("{source} {operator} {pattern}");
                    assert_eq!(check_expr(&expression, &schema).expect("native regex source/pattern policy"), ExprType::Boolean, "{expression}");
                }
            }
            for expression in [format!("(name AND active) {operator} 'x'"), format!("name {operator} (name + quantity)"), format!("NULL {operator} (name AND active)"), format!("(name {operator} 'x') + quantity"), format!("COALESCE(name {operator} NULL, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            assert_eq!(check_expr(&format!("(name {operator} 'x') AND active"), &schema).expect("Boolean regex composition"), ExprType::Boolean);
        }
    }

    #[test]
    fn left_and_right_infer_strings_with_native_count_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LEFT", "RIGHT"] {
            for arguments in ["name, quantity", "name, price", "name, name", "name, active", "name, day", "name, moment", "name, NULL", "NULL, quantity", "missing, quantity", "name, missing"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String selector result"), ExprType::String, "{expression}");
                }
                assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("selected text length"), ExprType::Integer);
            }
        }
    }

    #[test]
    fn left_and_right_reject_invalid_arity_sources_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LEFT", "RIGHT"] {
            for arguments in ["", "name", "name, 2, 3", "quantity, 2", "price, 2", "active, 2", "day, 2", "moment, 2", "quantity, NULL", "quantity, missing", "name AND active, 2", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, 2)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn array_literals_preserve_unknown_without_unifying_element_types() {
        let schema = sample_schema();
        for expression in ["ARRAY[]", "ARRAY[quantity, NULL]", "ARRAY[quantity, name, active]", "ARRAY[ARRAY[quantity], ARRAY[NULL]]", "ARRAY[missing]", "ARRAY[ROUND(price, 2), CASE WHEN active THEN quantity ELSE 0 END]"] {
            assert_eq!(check_expr(expression, &schema).expect("valid array children"), ExprType::Unknown, "{expression}");
        }
    }

    #[test]
    fn array_literals_propagate_element_errors_at_every_position_and_nesting() {
        let schema = sample_schema();
        for array in ["ARRAY[name AND active, quantity]", "ARRAY[quantity, name AND active]", "ARRAY[quantity, NULL, ROUND(quantity, 16)]", "ARRAY[quantity, ARRAY[name AND active]]", "ARRAY[ARRAY[], name AND active]"] {
            for expression in [array.to_string(), format!("LIST_LEN({array})")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn array_literals_enforce_the_shared_depth_boundary_for_both_ast_forms() {
        use sqlparser::ast::{Array, Expr as Ast, Ident};
        let schema = sample_schema();
        for named in [true, false] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(Ident::new("quantity"));
                for _ in 0..nesting {
                    expression = Ast::Array(Array { elem: vec![expression], named });
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("array at depth boundary"), ExprType::Unknown);
                } else {
                    assert!(result.is_err(), "named={named}, nesting={nesting}");
                }
            }
        }
    }

    #[test]
    fn null_element_counts_infer_integer_for_lists_and_nulls() {
        let schema = sample_schema();
        for function in ["LIST_NULL_COUNT", "ARRAY_NULL_COUNT"] {
            for operand in ["ARRAY[quantity, NULL]", "ARRAY[active, NULL]", "SPLIT(name, ',')", "ARRAY[NULL]", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer NULL count"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn null_element_counts_reject_invalid_arguments_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_NULL_COUNT", "ARRAY_NULL_COUNT"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1])");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_occurrence_counts_infer_integer_without_inventing_element_types() {
        let schema = sample_schema();
        for function in ["LIST_COUNT", "ARRAY_COUNT"] {
            for arguments in ["SPLIT(name, ','), name", "ARRAY[quantity, NULL], quantity", "ARRAY[active], active", "ARRAY[quantity], price", "ARRAY[quantity], name", "ARRAY[NULL], NULL", "ARRAY[1], 1 + 0", "NULL, quantity", "missing, NULL"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer occurrence count"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn list_occurrence_counts_reject_scalar_sources_bad_arguments_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_COUNT", "ARRAY_COUNT"] {
            for arguments in ["", "ARRAY[1]", "ARRAY[1], 1, 2", "name, name", "quantity, NULL", "price, 1", "active, NULL", "day, NULL", "moment, NULL", "*, 1", "t.*, 1", "ARRAY[1], *", "value => ARRAY[1], 1", "ARRAY[name AND active], quantity", "ARRAY[quantity], name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1], 1)");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_positions_infer_integer_and_reject_scalar_sources_and_invalid_uses() {
        let schema = sample_schema();
        for function in ["LIST_POSITION", "ARRAY_POSITION"] {
            for arguments in ["SPLIT(name, ','), name", "ARRAY[quantity,NULL], quantity", "ARRAY[active], active", "ARRAY[NULL], NULL", "NULL, quantity", "missing, NULL"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer list position"), ExprType::Integer, "{expression}");
                }
            }
            for arguments in ["", "ARRAY[1]", "ARRAY[1],1,2", "name,name", "quantity,NULL", "active,NULL", "*,1", "ARRAY[1],*", "value => ARRAY[1],1", "ARRAY[quantity],name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"), &schema).is_err(), "{function}({arguments})");
            }
            let call = format!("{function}(ARRAY[1],1)");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call},name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn array_removal_checks_list_sources_without_inventing_element_types() {
        let schema = sample_schema();
        for arguments in ["SPLIT(name, ','),name", "ARRAY[quantity,NULL],price", "ARRAY[active],active", "ARRAY[NULL],NULL", "NULL,quantity", "missing,NULL"] {
            let call = format!("ARRAY_REMOVE({arguments})");
            assert_eq!(check_expr(&call, &schema).expect("list removal type"), ExprType::Unknown, "{call}");
        }
        for arguments in ["", "ARRAY[1]", "ARRAY[1],1,2", "name,name", "quantity,NULL", "active,NULL", "*,1", "ARRAY[1],*", "value => ARRAY[1],1", "ARRAY[name AND active],quantity", "ARRAY[quantity],name AND active"] {
            assert!(check_expr(&format!("ARRAY_REMOVE({arguments})"), &schema).is_err(), "{arguments}");
        }
    }

    #[test]
    fn list_null_fill_aliases_validate_sources_and_leave_promoted_elements_unknown() {
        let schema = sample_schema();
        for function in ["LIST_FILL_NULL", "ARRAY_FILL_NULL"] {
            for arguments in ["SPLIT(name, ','),name", "ARRAY[quantity,NULL],price", "ARRAY[quantity],name", "ARRAY[active],active", "ARRAY[NULL],NULL", "NULL,quantity", "missing,NULL"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call, &schema).expect("filled list type"), ExprType::Unknown, "{call}");
            }
            for arguments in ["", "ARRAY[1]", "ARRAY[1],1,2", "name,name", "quantity,NULL", "active,NULL", "*,1", "ARRAY[1],*", "value => ARRAY[1],1", "ARRAY[name AND active],quantity", "ARRAY[quantity],name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"), &schema).is_err(), "{function}({arguments})");
            }
        }
    }

    #[test]
    fn fixed_array_conversion_validates_list_sources_without_inventing_a_model_array_type() {
        let schema = sample_schema();
        for arguments in ["SPLIT(name, ','),2", "ARRAY[quantity,NULL],2", "ARRAY[active],1", "ARRAY[NULL,NULL],2", "NULL,2", "missing,2"] {
            let call = format!("LIST_TO_ARRAY({arguments})");
            assert_eq!(check_expr(&call, &schema).expect("fixed-array conversion type"), ExprType::Unknown, "{call}");
        }
        for arguments in ["", "ARRAY[1]", "ARRAY[1],1,2", "name,2", "quantity,2", "active,2", "*,2", "ARRAY[1],*", "value => ARRAY[1],2", "ARRAY[name AND active],2", "ARRAY[quantity],name AND active"] {
            assert!(check_expr(&format!("LIST_TO_ARRAY({arguments})"), &schema).is_err(), "{arguments}");
        }
    }

    #[test]
    fn list_gather_aliases_require_two_lists_without_inventing_element_types() {
        let schema = sample_schema();
        for function in ["LIST_GATHER", "ARRAY_GATHER"] {
            for arguments in ["SPLIT(name, ','),ARRAY[0,-1]", "ARRAY[quantity,NULL],SPLIT(name, ',')", "ARRAY[active],ARRAY[NULL]", "ARRAY[NULL],NULL", "NULL,ARRAY[0]", "missing,ARRAY[0]", "ARRAY[1],missing"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call, &schema).expect("gathered list type"), ExprType::Unknown, "{call}");
            }
            for arguments in ["", "ARRAY[1]", "ARRAY[1],ARRAY[0],2", "name,ARRAY[0]", "quantity,ARRAY[0]", "ARRAY[1],name", "ARRAY[1],quantity", "ARRAY[1],active", "*,ARRAY[0]", "ARRAY[1],*", "value => ARRAY[1],ARRAY[0]", "ARRAY[name AND active],ARRAY[0]", "ARRAY[1],ARRAY[name AND active]"] {
                assert!(check_expr(&format!("{function}({arguments})"), &schema).is_err(), "{function}({arguments})");
            }
        }
    }

    #[test]
    fn array_flatten_requires_one_list_and_retains_unknown_element_types() {
        let schema = sample_schema();
        for source in ["ARRAY[quantity,NULL]","ARRAY[active]","SPLIT(name, ',')","ARRAY[NULL,NULL]","NULL","missing"] {
            let call = format!("ARRAY_FLATTEN({source})");
            assert_eq!(check_expr(&call,&schema).expect("flattened list type"),ExprType::Unknown,"{call}");
        }
        for arguments in ["","ARRAY[1],2","name","quantity","active","*","t.*","value => ARRAY[1]","ARRAY[name AND active]","SPLIT(name AND active, ',')"] {
            assert!(check_expr(&format!("ARRAY_FLATTEN({arguments})"),&schema).is_err(),"{arguments}");
        }
    }

    #[test]
    fn list_difference_aliases_validate_list_sources_without_inventing_element_types() {
        let schema = sample_schema();
        for function in ["LIST_DIFF","ARRAY_DIFF"] {
            for arguments in ["ARRAY[quantity,NULL],1","ARRAY[active],-1","ARRAY[NULL],0","NULL,1","missing,1"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("difference list type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],1,2","name,1","quantity,1","active,1","*,1","ARRAY[1],*","value => ARRAY[1],1","ARRAY[name AND active],1","ARRAY[1],name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_sets_require_two_lists_and_keep_element_types_unknown() {
        let schema = sample_schema();
        for function in ["LIST_UNION","ARRAY_UNION","LIST_INTERSECT","ARRAY_INTERSECT","LIST_DIFFERENCE","ARRAY_EXCEPT","LIST_SYMMETRIC_DIFFERENCE"] {
            for arguments in ["ARRAY[quantity],ARRAY[quantity,NULL]","SPLIT(name, ','),NULL","NULL,SPLIT(name, ',')","NULL,NULL","missing,ARRAY[1]"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("set output type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],ARRAY[2],ARRAY[3]","name,ARRAY[1]","ARRAY[1],name","quantity,NULL","NULL,active","*,ARRAY[1]","ARRAY[1],*","value => ARRAY[1],ARRAY[2]","ARRAY[name AND active],ARRAY[1]"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn array_to_list_validates_unary_array_sources_without_inventing_element_types() {
        let schema = sample_schema();
        for source in ["LIST_TO_ARRAY(ARRAY[quantity,NULL],2)","LIST_TO_ARRAY(ARRAY[active],1)","NULL","missing"] {
            let call = format!("ARRAY_TO_LIST({source})");
            assert_eq!(check_expr(&call,&schema).expect("converted list type"),ExprType::Unknown,"{call}");
        }
        for arguments in ["","NULL,NULL","name","quantity","active","*","t.*","value => NULL","LIST_TO_ARRAY(ARRAY[name AND active],1)"] {
            assert!(check_expr(&format!("ARRAY_TO_LIST({arguments})"),&schema).is_err(),"{arguments}");
        }
    }

    #[test]
    fn head_and_tail_validate_list_sources_and_preserve_unknown_element_types() {
        let schema = sample_schema();
        for function in ["LIST_HEAD","LIST_TAIL"] {
            for arguments in ["SPLIT(name, ','),quantity","ARRAY[quantity,NULL],2","ARRAY[active],1","ARRAY[NULL],NULL","NULL,quantity","missing,1"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("list edge type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],1,2","name,1","quantity,1","active,1","*,1","ARRAY[1],*","value => ARRAY[1],1","ARRAY[name AND active],1","ARRAY[1],name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_slice_aliases_validate_three_expressions_and_list_sources() {
        let schema = sample_schema();
        for function in ["LIST_SLICE","ARRAY_SLICE"] {
            for arguments in ["SPLIT(name, ','),1,quantity","ARRAY[quantity,NULL],2,1","ARRAY[active],1,1","NULL,1,NULL","missing,1,2"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("slice list type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],1","ARRAY[1],1,2,3","name,1,1","quantity,1,1","active,1,1","*,1,1","ARRAY[1],*,1","value => ARRAY[1],1,1","ARRAY[name AND active],1,1","ARRAY[1],name AND active,1","ARRAY[1],1,name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_min_max_aliases_validate_list_sources_without_assuming_numeric_results() {
        let schema = sample_schema();
        for function in ["LIST_MIN","ARRAY_MIN","LIST_MAX","ARRAY_MAX"] {
            for source in ["ARRAY[quantity,NULL]","ARRAY[active]","SPLIT(name, ',')","NULL","missing"] {
                let call = format!("{function}({source})");
                assert_eq!(check_expr(&call,&schema).expect("element extrema type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1],2","name","quantity","active","*","t.*","value => ARRAY[1]","ARRAY[name AND active]","SPLIT(name AND active, ',')"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_mean_median_aliases_validate_sources_without_assuming_float_results() {
        let schema = sample_schema();
        for function in ["LIST_MEAN","ARRAY_AVG","LIST_MEDIAN","ARRAY_MEDIAN"] {
            for source in ["ARRAY[quantity,NULL]","ARRAY[price]","ARRAY[CAST('2026-11-06' AS DATE)]","NULL","missing"] {
                let call = format!("{function}({source})");
                assert_eq!(check_expr(&call,&schema).expect("average result type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1],2","name","quantity","active","*","t.*","value => ARRAY[1]","ARRAY[name AND active]","SPLIT(name AND active, ',')"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_dispersion_aliases_validate_sources_and_preserve_unknown_native_result_types() {
        let schema = sample_schema();
        for function in ["LIST_STD","ARRAY_STD","LIST_VAR","ARRAY_VAR"] {
            for source in ["ARRAY[quantity,NULL]","ARRAY[price]","ARRAY[NULL,NULL]","NULL","missing"] {
                let call = format!("{function}({source})");
                assert_eq!(check_expr(&call,&schema).expect("dispersion result type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1],2","name","quantity","active","*","t.*","value => ARRAY[1]","ARRAY[name AND active]","SPLIT(name AND active, ',')"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_sum_aliases_validate_sources_without_assuming_integer_results() {
        let schema = sample_schema();
        for function in ["LIST_SUM","ARRAY_SUM"] {
            for source in ["ARRAY[quantity,NULL]","ARRAY[price]","ARRAY[active]","NULL","missing"] {
                let call = format!("{function}({source})");
                assert_eq!(check_expr(&call,&schema).expect("sum result type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1],2","name","quantity","active","*","t.*","value => ARRAY[1]","ARRAY[name AND active]","SPLIT(name AND active, ',')"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn list_replace_aliases_require_three_expressions_and_a_list_source() {
        let schema = sample_schema();
        for function in ["LIST_REPLACE","ARRAY_REPLACE"] {
            for arguments in ["SPLIT(name, ','),name,name","ARRAY[quantity,NULL],quantity,price","ARRAY[active],TRUE,FALSE","NULL,NULL,NULL","missing,1,2"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("replacement result type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],1","ARRAY[1],1,2,3","name,1,2","quantity,1,2","active,TRUE,FALSE","*,1,2","ARRAY[1],*,2","value => ARRAY[1],1,2","ARRAY[name AND active],1,2","ARRAY[1],name AND active,2","ARRAY[1],1,name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn array_insert_requires_three_expressions_and_a_list_source() {
        let schema = sample_schema();
        for arguments in ["SPLIT(name, ','),quantity,name","ARRAY[quantity,NULL],1,price","ARRAY[active],1,TRUE","NULL,1,NULL","missing,1,2"] {
            let call = format!("ARRAY_INSERT({arguments})");
            assert_eq!(check_expr(&call,&schema).expect("insertion result type"),ExprType::Unknown,"{call}");
        }
        for arguments in ["","ARRAY[1]","ARRAY[1],1","ARRAY[1],1,2,3","name,1,2","quantity,1,2","active,1,TRUE","*,1,2","ARRAY[1],*,2","value => ARRAY[1],1,2","ARRAY[name AND active],1,2","ARRAY[1],name AND active,2","ARRAY[1],1,name AND active"] {
            assert!(check_expr(&format!("ARRAY_INSERT({arguments})"),&schema).is_err(),"{arguments}");
        }
    }

    #[test]
    fn array_append_prepend_validate_two_expressions_and_list_sources() {
        let schema = sample_schema();
        for function in ["ARRAY_APPEND","ARRAY_PREPEND"] {
            for arguments in ["SPLIT(name, ','),name","ARRAY[quantity,NULL],price","ARRAY[active],TRUE","NULL,name","missing,NULL"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call,&schema).expect("appended result type"),ExprType::Unknown,"{call}");
            }
            for arguments in ["","ARRAY[1]","ARRAY[1],1,2","name,name","quantity,1","active,TRUE","*,1","ARRAY[1],*","value => ARRAY[1],1","ARRAY[name AND active],1","ARRAY[1],name AND active"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}({arguments})");
            }
        }
    }

    #[test]
    fn array_concat_validates_every_variadic_list_argument() {
        let schema = sample_schema();
        for arguments in ["ARRAY[quantity],ARRAY[price]","SPLIT(name, ','),NULL","NULL,NULL,NULL","missing,ARRAY[1]","ARRAY[1],ARRAY[2],ARRAY[active]"] {
            let call = format!("ARRAY_CONCAT({arguments})");
            assert_eq!(check_expr(&call,&schema).expect("concatenated list type"),ExprType::Unknown,"{call}");
        }
        for arguments in ["","ARRAY[1]","name,ARRAY[1]","ARRAY[1],quantity","ARRAY[1],ARRAY[2],active","*,ARRAY[1]","ARRAY[1],*","value => ARRAY[1],ARRAY[2]","ARRAY[name AND active],ARRAY[1]"] {
            assert!(check_expr(&format!("ARRAY_CONCAT({arguments})"),&schema).is_err(),"{arguments}");
        }
    }

    #[test]
    fn list_extrema_positions_infer_integer_for_comparable_lists_and_nulls() {
        let schema = sample_schema();
        for function in ["LIST_ARG_MIN", "LIST_ARG_MAX"] {
            for operand in ["ARRAY[quantity, NULL]", "ARRAY[active]", "SPLIT(name, ',')", "ARRAY[NULL]", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer extrema position"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn list_extrema_positions_reject_invalid_inputs_arguments_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_ARG_MIN", "LIST_ARG_MAX"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1])");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_shift_aliases_keep_unknown_lists_and_native_period_conversions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_SHIFT", "ARRAY_SHIFT"] {
            for arguments in ["SPLIT(name, ','), quantity", "ARRAY[quantity,NULL], -1", "ARRAY[active,NULL], active", "ARRAY[quantity], price", "ARRAY[quantity], name", "ARRAY[quantity], day", "ARRAY[quantity], moment", "NULL, quantity", "missing, NULL", "NULL, missing"] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("shifted list"), ExprType::Unknown, "{expression}");
                assert_eq!(check_expr(&format!("LIST_LEN({expression})"), &schema).expect("shifted list length"), ExprType::Integer);
                assert_eq!(check_expr(&format!("ARRAY_JOIN({expression}, ',')"), &schema).expect("shifted list join"), ExprType::String);
            }
        }
    }

    #[test]
    fn list_shift_aliases_reject_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_SHIFT", "ARRAY_SHIFT"] {
            for arguments in ["", "ARRAY[1]", "ARRAY[1],1,2", "name,1", "quantity,NULL", "price,1", "active,1", "day,1", "moment,1", "*,1", "t.*,1", "ARRAY[1],*", "ARRAY[1],t.*", "value => ARRAY[1], periods => 1", "ARRAY[name AND active],1", "ARRAY[1],name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn indexed_list_access_keeps_native_index_conversion_and_unknown_element_types() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_GET", "ARRAY_GET"] {
            for arguments in ["SPLIT(name, ','), quantity", "ARRAY[quantity,NULL], 2", "ARRAY[active,NULL], TRUE", "ARRAY[quantity], 1.9", "ARRAY[quantity], '1'", "ARRAY[quantity], name", "ARRAY[quantity], day", "ARRAY[quantity], moment", "ARRAY[NULL,NULL], 0", "NULL, quantity", "missing, NULL", "NULL, missing"] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("indexed element"), ExprType::Unknown, "{expression}");
            }
        }
    }

    #[test]
    fn indexed_list_access_rejects_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_GET", "ARRAY_GET"] {
            for arguments in ["", "ARRAY[1]", "ARRAY[1], 1, 2", "name, 1", "quantity, NULL", "price, 1", "active, 1", "day, 1", "moment, 1", "*, 1", "t.*, 1", "ARRAY[1], *", "ARRAY[1], t.*", "value => ARRAY[1], index => 1", "ARRAY[name AND active], 1", "ARRAY[1], name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_endpoint_aliases_accept_lists_without_inventing_element_types() {
        let schema = sample_schema();
        for function in ["LIST_FIRST", "ARRAY_FIRST", "LIST_LAST", "ARRAY_LAST"] {
            for operand in ["ARRAY[quantity, NULL]", "ARRAY[active, NULL]", "SPLIT(name, ',')", "ARRAY[NULL,NULL]", "LIST_DROP_NULLS(ARRAY[NULL])", "NULL", "missing"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("list endpoint"), ExprType::Unknown, "{expression}");
            }
        }
    }

    #[test]
    fn list_endpoint_aliases_reject_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_FIRST", "ARRAY_FIRST", "LIST_LAST", "ARRAY_LAST"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn uniqueness_aliases_keep_unknown_lists_and_typed_downstream_results() {
        let schema = sample_schema();
        for function in ["LIST_UNIQUE", "ARRAY_DISTINCT"] {
            for operand in ["ARRAY[quantity, NULL, quantity]", "ARRAY[active, NULL]", "SPLIT(name, ',')", "ARRAY[NULL,NULL]", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                assert_eq!(check_expr(&call, &schema).expect("unique list"), ExprType::Unknown, "{call}");
                assert_eq!(check_expr(&format!("LIST_LEN({call})"), &schema).expect("unique list length"), ExprType::Integer);
                assert_eq!(check_expr(&format!("ARRAY_JOIN({call}, ',')"), &schema).expect("unique list join"), ExprType::String);
            }
        }
    }

    #[test]
    fn uniqueness_aliases_reject_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_UNIQUE", "ARRAY_DISTINCT"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn reversal_aliases_keep_unknown_lists_and_typed_downstream_results() {
        let schema = sample_schema();
        for function in ["LIST_REVERSE", "ARRAY_REVERSE"] {
            for operand in ["ARRAY[quantity, NULL, quantity]", "ARRAY[active, NULL]", "SPLIT(name, ',')", "ARRAY[NULL,NULL]", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                assert_eq!(check_expr(&call, &schema).expect("reversed list"), ExprType::Unknown, "{call}");
                assert_eq!(check_expr(&format!("LIST_LEN({call})"), &schema).expect("reversed list length"), ExprType::Integer);
                assert_eq!(check_expr(&format!("ARRAY_JOIN({call}, ',')"), &schema).expect("reversed list join"), ExprType::String);
            }
        }
    }

    #[test]
    fn reversal_aliases_reject_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_REVERSE", "ARRAY_REVERSE"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn compaction_aliases_keep_unknown_lists_and_typed_downstream_results() {
        let schema = sample_schema();
        for function in ["LIST_DROP_NULLS", "ARRAY_COMPACT"] {
            for operand in ["ARRAY[quantity, NULL, quantity]", "ARRAY[active, NULL]", "SPLIT(name, ',')", "ARRAY[NULL,NULL]", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                assert_eq!(check_expr(&call, &schema).expect("compacted list"), ExprType::Unknown, "{call}");
                assert_eq!(check_expr(&format!("LIST_LEN({call})"), &schema).expect("compacted list length"), ExprType::Integer);
                assert_eq!(check_expr(&format!("ARRAY_JOIN({call}, ',')"), &schema).expect("compacted list join"), ExprType::String);
            }
        }
    }

    #[test]
    fn compaction_aliases_reject_scalar_sources_bad_arguments_and_children() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_DROP_NULLS", "ARRAY_COMPACT"] {
            for arguments in ["", "ARRAY[1], 2", "name", "quantity", "price", "active", "day", "moment", "*", "t.*", "value => ARRAY[1]", "ARRAY[name AND active]", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_sort_aliases_keep_unknown_lists_and_typed_downstream_results() {
        let schema = sample_schema();
        for function in ["LIST_SORT", "ARRAY_SORT"] {
            for arguments in ["ARRAY[quantity, NULL]", "SPLIT(name, ','), TRUE", "ARRAY[active], FALSE", "NULL", "NULL, TRUE", "missing"] {
                let call = format!("{function}({arguments})");
                assert_eq!(check_expr(&call, &schema).expect("sorted list"), ExprType::Unknown, "{call}");
                assert_eq!(check_expr(&format!("LIST_LEN({call})"), &schema).expect("sorted list length"), ExprType::Integer);
                assert_eq!(check_expr(&format!("ARRAY_JOIN({call}, ',')"), &schema).expect("sorted list join"), ExprType::String);
            }
        }
    }

    #[test]
    fn list_sort_aliases_reject_scalar_sources_and_nonliteral_boolean_flags() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_SORT", "ARRAY_SORT"] {
            for arguments in ["", "ARRAY[1], TRUE, FALSE", "name", "quantity", "price", "active", "day", "moment", "ARRAY[1], NULL", "ARRAY[1], active", "ARRAY[1], 'true'", "ARRAY[1], 1", "ARRAY[1], (TRUE)", "ARRAY[1], NOT FALSE", "ARRAY[1], CAST(TRUE AS BOOLEAN)", "NULL, active", "*", "t.*", "ARRAY[1], *", "value => ARRAY[1]", "ARRAY[name AND active]", "ARRAY[1], name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_join_aliases_infer_string_and_preserve_replacement_coercions() {
        let schema = sample_schema();
        for function in ["LIST_JOIN", "ARRAY_JOIN"] {
            for arguments in ["SPLIT(name, ','), name", "ARRAY[quantity, NULL], NULL", "ARRAY[active], name", "ARRAY[quantity], name, 0", "ARRAY[quantity], name, TRUE", "ARRAY[quantity], name, NULL", "NULL, name", "missing, missing"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String list join"), ExprType::String, "{expression}");
                }
            }
        }
    }

    #[test]
    fn list_join_aliases_reject_scalar_sources_invalid_separators_and_bad_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_JOIN", "ARRAY_JOIN"] {
            for arguments in ["", "ARRAY[1]", "ARRAY[1], name, 'x', 'y'", "name, NULL", "quantity, name", "price, name", "active, name", "day, name", "moment, name", "NULL, quantity", "ARRAY[1], price", "ARRAY[1], active", "ARRAY[1], day", "ARRAY[1], moment", "*, name", "ARRAY[1], *", "ARRAY[1], name, *", "value => ARRAY[1], name", "ARRAY[name AND active], name", "ARRAY[1], name AND active", "ARRAY[1], name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1], name)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_membership_aliases_infer_boolean_without_inventing_element_types() {
        let schema = sample_schema();
        for function in ["LIST_CONTAINS", "ARRAY_CONTAINS"] {
            for arguments in ["SPLIT(name, ','), name", "ARRAY[quantity, NULL], quantity", "ARRAY[active], active", "ARRAY[quantity], price", "ARRAY[quantity], name", "NULL, quantity", "missing, NULL", "ARRAY[quantity], missing"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("NOT ({call})"), format!("{call} AND active"), format!("COALESCE({call}, active)"), format!("CASE WHEN active THEN {call} ELSE active END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Boolean membership"), ExprType::Boolean, "{expression}");
                }
            }
        }
    }

    #[test]
    fn list_membership_aliases_reject_scalar_sources_bad_arguments_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_CONTAINS", "ARRAY_CONTAINS"] {
            for arguments in ["", "ARRAY[1]", "ARRAY[1], 1, 2", "name, name", "quantity, NULL", "price, 1", "active, NULL", "day, NULL", "moment, NULL", "*, 1", "t.*, 1", "ARRAY[1], *", "value => ARRAY[1], 1", "ARRAY[name AND active], quantity", "ARRAY[quantity], name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1], 1)");
            for expression in [format!("{call} + quantity"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn list_length_aliases_infer_integer_for_list_producers_and_nulls() {
        let schema = sample_schema();
        for function in ["LIST_LEN", "ARRAY_LENGTH", "ARRAY_SIZE", "CARDINALITY"] {
            for operand in ["SPLIT(name, ',')", "ARRAY[1, NULL, 3]", "LIST_DROP_NULLS(ARRAY[NULL])", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer list length"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn list_length_aliases_reject_known_scalars_arguments_and_invalid_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["LIST_LEN", "ARRAY_LENGTH", "ARRAY_SIZE", "CARDINALITY"] {
            for arguments in ["", "name", "quantity", "price", "active", "day", "moment", "ARRAY[1], 2", "*", "t.*", "value => ARRAY[1]", "name AND active", "SPLIT(name AND active, ',')"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(ARRAY[1])");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn rounding_helpers_accept_native_literal_precision_and_numeric_result_types() {
        let schema = sample_schema();
        for function in ["ROUND", "TRUNC", "TRUNCATE"] {
            for (operand, expected, fallback) in [("quantity", ExprType::Integer, "quantity"), ("price", ExprType::Float, "price"), ("NULL", ExprType::Float, "price"), ("missing", ExprType::Float, "price")] {
                for precision in std::iter::once(None).chain((0..=15).map(Some)) {
                    let call = match precision { Some(value) => format!("{function}({operand}, {value})"), None => format!("{function}({operand})") };
                    for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, {fallback})"), format!("CASE WHEN active THEN {call} ELSE {fallback} END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("native numeric rounding type"), expected, "{expression}");
                    }
                }
            }
        }
    }

    #[test]
    fn rounding_helpers_reject_nonliteral_precision_arity_arguments_and_result_uses() {
        let schema = sample_schema();
        for function in ["ROUND", "TRUNC", "TRUNCATE"] {
            for precision in ["16", "-19", "-0", "+1", "1.0", "'1'", "TRUE", "NULL", "quantity", "(1)", "0+1", "4294967296", "name AND active"] {
                let expression = format!("{function}(NULL, {precision})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for arguments in ["", "price, 1, 2", "*", "price, t.*", "value => price, precision => 1", "name, 1", "active, 1", "name AND active, 1"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(price, 2)");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn regexp_instr_infers_integer_preserving_native_pattern_casts() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for source in ["name", "NULL", "missing"] {
            for pattern in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                let call = format!("REGEXP_INSTR({source}, {pattern})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer regex position"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn regexp_instr_rejects_invalid_sources_arguments_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for source in ["quantity", "price", "active", "day", "moment"] {
            assert!(check_expr(&format!("REGEXP_INSTR({source}, NULL)"), &schema).is_err(), "{source}");
        }
        for arguments in ["", "name", "name, name, quantity", "*, name", "name, t.*", "first => name, second => name", "name AND active, name", "name, name AND active"] {
            let expression = format!("REGEXP_INSTR({arguments})");
            assert!(check_expr(&expression, &schema).is_err(), "{expression}");
        }
        for expression in ["REGEXP_INSTR(name, name) AND active", "UPPER(REGEXP_INSTR(name, name))", "COALESCE(REGEXP_INSTR(name, name), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn split_part_helpers_infer_strings_preserving_dynamic_index_casts() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["SPLIT_PART", "REGEXP_SPLIT_PART"] {
            for (source, delimiter) in [("name", "name"), ("NULL", "name"), ("name", "NULL"), ("NULL", "NULL"), ("missing", "name"), ("name", "missing")] {
                for index in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing", "0", "-1"] {
                    let call = format!("{function}({source}, {delimiter}, {index})");
                    for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("String split part result"), ExprType::String, "{expression}");
                    }
                }
            }
        }
        assert_eq!(check_expr("REGEXP_SPLIT_PART(name, '', quantity)", &schema).expect("empty regex separator"), ExprType::String);
    }

    #[test]
    fn split_part_helpers_reject_invalid_sources_delimiters_arguments_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["SPLIT_PART", "REGEXP_SPLIT_PART"] {
            for operand in ["quantity", "price", "active", "day", "moment"] {
                for arguments in [format!("{operand}, NULL, 0"), format!("NULL, {operand}, 0")] {
                    assert!(check_expr(&format!("{function}({arguments})"), &schema).is_err(), "{function}({arguments})");
                }
            }
            for arguments in ["", "name", "name, name", "name, name, quantity, 1", "*, name, quantity", "name, t.*, quantity", "first => name, second => name, third => quantity", "name AND active, name, 1", "name, name AND active, 1", "name, name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, name, quantity)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        assert_eq!(check_expr("SPLIT_PART(NULL, '', 0)", &schema).expect("empty separator"), ExprType::String);
    }

    #[test]
    fn regex_replacements_infer_string_preserving_native_parameter_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_REPLACE", "REGEXP_REPLACE"] {
            for source in ["name", "NULL", "missing"] {
                for operand in ["name", "quantity", "price", "active", "day", "moment", "missing"] {
                    for arguments in [format!("{source}, {operand}, name"), format!("{source}, name, {operand}")] {
                        let call = format!("{function}({arguments})");
                        for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                            assert_eq!(check_expr(&expression, &schema).expect("String regex replacement"), ExprType::String, "{expression}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn regex_replacements_reject_invalid_sources_arguments_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_REPLACE", "REGEXP_REPLACE"] {
            for source in ["quantity", "price", "active", "day", "moment"] {
                assert!(check_expr(&format!("{function}({source}, NULL, NULL)"), &schema).is_err(), "{function}: {source}");
            }
            for arguments in ["", "name", "name, name", "name, name, name, quantity", "*, name, name", "name, t.*, name", "first => name, second => name, third => name", "name AND active, name, name", "name, name AND active, name", "name, name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, name, name)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn regex_extractors_infer_strings_with_native_pattern_casts_and_groups() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_EXTRACT", "REGEXP_EXTRACT", "REGEXP_SUBSTR"] {
            for source in ["name", "NULL", "missing"] {
                for pattern in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                    let call = format!("{function}({source}, {pattern})");
                    for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("String regex extraction"), ExprType::String, "{expression}");
                    }
                    assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("extracted text length"), ExprType::Integer);
                }
            }
            if function != "REGEXP_SUBSTR" {
                for group in ["0", "+1", "-0", "2", "99"] {
                    assert_eq!(check_expr(&format!("{function}(NULL, '(x)', {group})"), &schema).expect("native capture group literal"), ExprType::String);
                }
            }
        }
    }

    #[test]
    fn regex_extractors_reject_invalid_sources_arguments_groups_and_result_uses() {
        let schema = sample_schema();
        for function in ["REGEX_EXTRACT", "REGEXP_EXTRACT", "REGEXP_SUBSTR"] {
            for arguments in ["", "name", "name, name, 0, 1", "quantity, NULL", "active, NULL", "*, name", "name, t.*", "first => name, second => name", "name AND active, name", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            if function == "REGEXP_SUBSTR" {
                assert!(check_expr("REGEXP_SUBSTR(name, name, 0)", &schema).is_err());
            } else {
                for group in ["-1", "NULL", "quantity", "1.5", "'1'", "TRUE", "(1)", "9223372036854775808", "name AND active"] {
                    let expression = format!("{function}(NULL, '(x)', {group})");
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
            let call = format!("{function}(name, name)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn regex_predicates_infer_boolean_without_restricting_native_pattern_casts() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_MATCH", "REGEXP_MATCH", "REGEXP_LIKE", "RLIKE"] {
            for source in ["name", "NULL", "missing"] {
                for pattern in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                    let call = format!("{function}({source}, {pattern})");
                    for expression in [call.clone(), format!("{call} AND active"), format!("NOT {call}"), format!("COALESCE({call}, active)"), format!("CASE WHEN active THEN {call} ELSE active END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("Boolean regex predicate"), ExprType::Boolean, "{expression}");
                    }
                }
            }
        }
    }

    #[test]
    fn regex_predicates_reject_invalid_sources_arguments_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_MATCH", "REGEXP_MATCH", "REGEXP_LIKE", "RLIKE"] {
            for source in ["quantity", "price", "active", "day", "moment"] {
                assert!(check_expr(&format!("{function}({source}, NULL)"), &schema).is_err(), "{function}: {source}");
            }
            for arguments in ["", "name", "name, name, quantity", "*, name", "name, t.*", "first => name, second => name", "name AND active, name", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, name)");
            for expression in [format!("{call} + quantity"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn regex_count_aliases_infer_integer_for_nullable_and_dynamic_patterns() {
        let schema = sample_schema();
        for function in ["REGEX_COUNT", "REGEXP_COUNT"] {
            for arguments in ["name, name", "name, ''", "NULL, name", "name, NULL", "NULL, NULL", "missing, name", "name, missing"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, quantity)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer regex count"), ExprType::Integer, "{expression}");
                }
            }
        }
    }

    #[test]
    fn regex_count_aliases_reject_invalid_operands_arguments_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REGEX_COUNT", "REGEXP_COUNT"] {
            for operand in ["quantity", "price", "active", "day", "moment"] {
                for arguments in [format!("{operand}, NULL"), format!("NULL, {operand}")] {
                    assert!(check_expr(&format!("{function}({arguments})"), &schema).is_err(), "{function}({arguments})");
                }
            }
            for arguments in ["", "name", "name, name, quantity", "*, name", "name, t.*", "first => name, second => name", "name AND active, name", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, name)");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn substring_index_infers_string_with_literal_delimiter_and_signed_counts() {
        let schema = sample_schema();
        for source in ["name", "NULL", "missing"] {
            for delimiter in ["','", "''"] {
                for count in ["2", "+2", "-2", "0", "-(+0)", "9223372036854775807", "-9223372036854775808", "quantity", "-quantity", "quantity + 0", "NULL", "(2)"] {
                    let call = format!("SUBSTRING_INDEX({source}, {delimiter}, {count})");
                    for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("String substring index result"), ExprType::String, "{expression}");
                    }
                }
            }
        }
    }

    #[test]
    fn substring_index_rejects_invalid_sources_arguments_and_result_uses() {
        let schema = sample_schema();
        for arguments in ["", "name", "name, ','", "name, ',', 1, 2", "quantity, ',', 0", "active, '', 1", "name, name, 1", "name, NULL, 1", "name, (','), 1", "name, ',', 1.5", "name, ',', '2'", "name, ',', TRUE", "name, ',', 9223372036854775808", "name, ',', -9223372036854775809", "*, ',', 1", "first => name, second => ',', third => 1", "name AND active, ',', 1", "name, ',', name AND active"] {
            let expression = format!("SUBSTRING_INDEX({arguments})");
            assert!(check_expr(&expression, &schema).is_err(), "{expression}");
        }
        for expression in ["SUBSTRING_INDEX(name, ',', 1) + quantity", "SUBSTRING_INDEX(name, ',', 1) AND active", "COALESCE(SUBSTRING_INDEX(name, ',', 1), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn fuzzy_helpers_infer_native_result_types_without_restricting_fallbacks() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for (function, expected, fallback) in [("LEVENSHTEIN", ExprType::Integer, "quantity"), ("SIMILARITY_SCORE", ExprType::Float, "price"), ("FUZZY_MATCH", ExprType::Boolean, "active")] {
            for operand in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                for arguments in [format!("{operand}, name"), format!("name, {operand}")] {
                    let call = format!("{function}({arguments})");
                    for expression in [call.clone(), format!("COALESCE({call}, {fallback})"), format!("CASE WHEN active THEN {call} ELSE {fallback} END")] {
                        assert_eq!(check_expr(&expression, &schema).expect("native fuzzy result type"), expected, "{expression}");
                    }
                    let composed = if expected == ExprType::Boolean { format!("{call} AND active") } else { format!("{call} + quantity") };
                    assert_eq!(check_expr(&composed, &schema).expect("typed fuzzy composition"), expected, "{composed}");
                }
            }
        }
    }

    #[test]
    fn fuzzy_helpers_reject_wrong_arity_children_and_incompatible_result_uses() {
        let schema = sample_schema();
        for function in ["LEVENSHTEIN", "SIMILARITY_SCORE", "FUZZY_MATCH"] {
            for arguments in ["", "name", "name, name, quantity", "*, name", "name, *", "t.*, name", "first => name, second => name", "name AND active, name", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, name)");
            let incompatible = if function == "FUZZY_MATCH" { format!("{call} + quantity") } else { format!("{call} AND active") };
            for expression in [incompatible, format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn soundex_infers_string_without_restricting_native_null_fallback() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for operand in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
            let call = format!("SOUNDEX({operand})");
            for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                assert_eq!(check_expr(&expression, &schema).expect("String SOUNDEX result"), ExprType::String, "{expression}");
            }
            assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("Soundex code length"), ExprType::Integer);
        }
    }

    #[test]
    fn soundex_rejects_wrong_arity_children_and_invalid_result_uses() {
        let schema = sample_schema();
        for expression in ["SOUNDEX()", "SOUNDEX(name, quantity)", "SOUNDEX(NULL, quantity)", "SOUNDEX(name AND active)", "SOUNDEX(name + quantity)", "SOUNDEX(name) + quantity", "SOUNDEX(name) AND active", "COALESCE(SOUNDEX(name), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn space_infers_string_without_restricting_native_count_casts() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for operand in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing", "0", "-1", "-0.5"] {
            let call = format!("SPACE({operand})");
            for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                assert_eq!(check_expr(&expression, &schema).expect("String SPACE result"), ExprType::String, "{expression}");
            }
            assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("SPACE text length"), ExprType::Integer);
        }
    }

    #[test]
    fn space_rejects_wrong_arity_children_and_invalid_result_uses() {
        let schema = sample_schema();
        for expression in ["SPACE()", "SPACE(quantity, 1)", "SPACE(NULL, quantity)", "SPACE(name AND active)", "SPACE(name + quantity)", "SPACE(quantity) + quantity", "SPACE(quantity) AND active", "COALESCE(SPACE(quantity), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn character_constructors_infer_string_without_restricting_native_casts() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["CHR", "CHAR", "NCHAR"] {
            for operand in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String character result"), ExprType::String, "{expression}");
                }
                assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("character text length"), ExprType::Integer);
            }
        }
    }

    #[test]
    fn character_constructors_reject_invalid_arity_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["CHR", "CHAR", "NCHAR"] {
            for arguments in ["", "quantity, 1", "NULL, quantity", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(quantity)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn repeat_infers_string_and_preserves_native_signed_literal_forms() {
        let schema = sample_schema();
        for function in ["REPEAT", "REPLICATE"] {
            for arguments in ["name, 0", "name, 2", "name, +2", "name, + +2", "name, -0", "name, -(+0)", "NULL, 2", "missing, 2", "'', 9223372036854775807", "name, NULL", "name, quantity", "name, 1 + 1", "name, (2)", "name, missing"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String repeat result"), ExprType::String, "{expression}");
                }
                assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("repeated text length"), ExprType::Integer);
            }
        }
    }

    #[test]
    fn repeat_rejects_invalid_arity_sources_counts_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REPEAT", "REPLICATE"] {
            for arguments in ["", "name", "name, 2, 3", "quantity, 2", "active, 2", "day, 2", "moment, 2", "name, 1.5", "name, '2'", "name, TRUE", "name, price", "name, 9223372036854775808", "name AND active, 2", "name, name AND active", "*, 2", "name, *", "value => name, 2"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, 2)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn translate_infers_string_for_nullable_sources_and_literal_mappings() {
        let schema = sample_schema();
        for arguments in ["name, 'aé', 'X'", "NULL, 'a', 'x'", "missing, 'a', 'x'", "name, '', 'xyz'", "name, 'abc', ''", "name, 'aéaa', 'XØYZ'", "UPPER(name), 'A', 'a'", "name, name, 'x'", "name, 'a', name", "name, NULL, 'x'", "name, 'a', NULL", "name, UPPER('a'), 'x'", "name, 'a', UPPER('x')", "name, ('a'), 'x'"] {
            let call = format!("TRANSLATE({arguments})");
            for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                assert_eq!(check_expr(&expression, &schema).expect("String translation result"), ExprType::String, "{expression}");
            }
            assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("translated text length"), ExprType::Integer);
        }
    }

    #[test]
    fn translate_rejects_invalid_shapes_mapping_types_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for arguments in ["", "name, 'a'", "name, 'a', 'x', 'y'", "quantity, 'a', 'x'", "price, 'a', 'x'", "active, 'a', 'x'", "day, 'a', 'x'", "moment, 'a', 'x'", "name, quantity, 'x'", "name, 'a', active", "name AND active, 'a', 'x'", "name, name AND active, 'x'", "*, 'a', 'x'", "first => name, 'a', 'x'"] {
            let expression = format!("TRANSLATE({arguments})");
            assert!(check_expr(&expression, &schema).is_err(), "{expression}");
        }
        for expression in ["TRANSLATE(name, 'a', 'x') + quantity", "TRANSLATE(name, 'a', 'x') AND active", "COALESCE(TRANSLATE(name, 'a', 'x'), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn padding_infers_strings_with_native_width_casts_and_unicode_fills() {
        let schema = sample_schema();
        for function in ["LPAD", "RPAD"] {
            for arguments in ["name, 4", "name, '4'", "name, TRUE", "name, price", "name, missing", "NULL, NULL", "missing, quantity", "name, 4, '😊'", "name, 4, 'é'", "name, 4, ''", "name, 0, 'x'"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String padding result"), ExprType::String, "{expression}");
                }
                assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("padded text length"), ExprType::Integer);
            }
        }
    }

    #[test]
    fn padding_rejects_invalid_arity_sources_fills_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        for function in ["LPAD", "RPAD"] {
            for arguments in ["", "name", "name, 4, 'x', 'y'", "quantity, 4", "active, 4", "day, 4", "name, 4, name", "name, 4, UPPER('x')", "name, 4, ('x')", "name AND active, 4", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, 4)");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn unary_text_helpers_infer_string_or_integer_results_and_compositions() {
        let schema = sample_schema();
        for (function, expected) in [("REVERSE", ExprType::String), ("INITCAP", ExprType::String), ("ASCII", ExprType::Integer), ("UNICODE", ExprType::Integer)] {
            for operand in ["name", "NULL", "missing", "UPPER(name)"] {
                let call = format!("{function}({operand})");
                assert_eq!(check_expr(&call, &schema).expect("unary text result"), expected, "{call}");
                let fallback = if expected == ExprType::String { "name" } else { "quantity" };
                for expression in [format!("COALESCE({call}, {fallback})"), format!("CASE WHEN active THEN {call} ELSE {fallback} END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("typed text composition"), expected, "{expression}");
                }
                if expected == ExprType::String {
                    assert_eq!(check_expr(&format!("UPPER({call})"), &schema).expect("text casing"), ExprType::String);
                    assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("text length"), ExprType::Integer);
                } else {
                    assert_eq!(check_expr(&format!("{call} + quantity"), &schema).expect("integer code arithmetic"), ExprType::Integer);
                }
            }
        }
    }

    #[test]
    fn unary_text_helpers_reject_invalid_arity_sources_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["REVERSE", "INITCAP", "ASCII", "UNICODE"] {
            for arguments in ["", "name, name", "NULL, name", "quantity", "price", "active", "day", "moment", "name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name)");
            assert!(check_expr(&format!("{call} AND active"), &schema).is_err());
            if matches!(function, "REVERSE" | "INITCAP") {
                assert!(check_expr(&format!("{call} + quantity"), &schema).is_err());
                assert!(check_expr(&format!("COALESCE({call}, quantity)"), &schema).is_err());
            } else {
                assert!(check_expr(&format!("UPPER({call})"), &schema).is_err());
                assert!(check_expr(&format!("COALESCE({call}, name)"), &schema).is_err());
            }
        }
    }

    #[test]
    fn count_family_infers_integer_for_all_value_kinds_and_distinct_tuples() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["COUNT", "COUNT_BIG", "COUNT_DISTINCT", "APPROX_COUNT_DISTINCT"] {
            for operand in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing"] {
                let call = format!("{function}({operand})");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, age)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer count result"), ExprType::Integer, "{expression}");
                }
                assert_eq!(check_expr(&format!("{call} + price"), &schema).expect("floating count arithmetic"), ExprType::Float);
            }
            let arguments = if matches!(function, "COUNT" | "COUNT_BIG") { "DISTINCT quantity, name, NULL" } else { "quantity, name, NULL" };
            let expression = format!("{function}({arguments})");
            assert_eq!(check_expr(&expression, &schema).expect("complete tuple count"), ExprType::Integer, "{expression}");
        }
        for expression in ["COUNT(*)", "COUNT_BIG(*)", "COUNT(*) OVER ()", "COUNT(DISTINCT quantity, name) OVER (PARTITION BY active)", "COUNT_DISTINCT(quantity, name) OVER (PARTITION BY active)"] {
            assert_eq!(check_expr(expression, &schema).expect("count form"), ExprType::Integer, "{expression}");
        }
    }

    #[test]
    fn count_family_rejects_invalid_shapes_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["COUNT", "COUNT_BIG", "COUNT_DISTINCT", "APPROX_COUNT_DISTINCT"] {
            for arguments in ["", "t.*", "quantity, t.*", "value => quantity", "name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let ordinary = matches!(function, "COUNT" | "COUNT_BIG");
            let invalid: &[&str] = if ordinary { &["quantity, name", "*, quantity", "DISTINCT *", "DISTINCT *, quantity", "DISTINCT quantity, name AND active"] } else { &["*", "quantity, name AND active"] };
            for arguments in invalid {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(quantity)");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn string_aggregates_infer_string_results_and_support_text_compositions() {
        let schema = sample_schema();
        for function in ["STRING_AGG", "GROUP_CONCAT"] {
            for arguments in ["name, ','", "UPPER(name), ''", "NULL, '|'", "NULL, NULL", "missing, '|'", "quantity, NULL", "DISTINCT name, '|' ORDER BY name"] {
                let call = format!("{function}({arguments})");
                for expression in [call.clone(), format!("UPPER({call})"), format!("COALESCE({call}, name)"), format!("CASE WHEN active THEN {call} ELSE name END"), format!("{call} || name")] {
                    assert_eq!(check_expr(&expression, &schema).expect("String aggregate result"), ExprType::String, "{expression}");
                }
                assert_eq!(check_expr(&format!("LENGTH({call})"), &schema).expect("aggregate text length"), ExprType::Integer);
            }
        }
        assert_eq!(check_expr("GROUP_CONCAT(name)", &schema).expect("default separator"), ExprType::String);
        assert_eq!(check_expr("STRING_AGG(name, ',') OVER (PARTITION BY active)", &schema).expect("window result"), ExprType::String);
    }

    #[test]
    fn string_aggregates_reject_invalid_arity_separators_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["STRING_AGG", "GROUP_CONCAT"] {
            for arguments in ["", "name, ',', 'extra'", "name, name", "name, UPPER('|')", "name, 1", "name, TRUE", "name, CAST(NULL AS STRING)", "name AND active, ','", "name, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("{function}(name, ',')");
            for expression in [format!("{call} + quantity"), format!("{call} AND active"), format!("COALESCE({call}, quantity)"), format!("ABS({call})")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        assert!(check_expr("STRING_AGG(name)", &schema).is_err());
    }

    #[test]
    fn ntile_inference_preserves_integer_results_and_numeric_compositions() {
        let schema = sample_schema();
        for argument in ["1", "4", "+4", "+ +4", "9223372036854775807"] {
            for window in ["()", "(ORDER BY age)", "(PARTITION BY active ORDER BY age)"] {
                let call = format!("NTILE({argument}) OVER {window}");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, age)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("Integer NTILE result"), ExprType::Integer, "{expression}");
                }
                assert_eq!(check_expr(&format!("{call} + price"), &schema).expect("floating NTILE arithmetic"), ExprType::Float);
            }
        }
    }

    #[test]
    fn ntile_inference_rejects_wrong_arity_child_errors_and_invalid_result_uses() {
        let schema = sample_schema();
        for window in ["()", "(ORDER BY age)", "(PARTITION BY active ORDER BY age)"] {
            for arguments in ["", "4, 2", "NULL, 2", "4, missing", "name AND active", "0", "-0", "-1", "1.5", "'4'", "TRUE", "NULL", "quantity", "missing", "1 + 1", "(4)", "9223372036854775808", "*"] {
                let expression = format!("NTILE({arguments}) OVER {window}");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            let call = format!("NTILE(4) OVER {window}");
            for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn ranking_inference_preserves_integer_and_float_result_compositions() {
        let schema = sample_schema();
        for (function, expected) in [("ROW_NUMBER", ExprType::Integer), ("RANK", ExprType::Integer), ("DENSE_RANK", ExprType::Integer), ("PERCENT_RANK", ExprType::Float), ("CUME_DIST", ExprType::Float)] {
            for window in ["()", "(ORDER BY age)", "(PARTITION BY active ORDER BY age)"] {
                let call = format!("{function}() OVER {window}");
                for expression in [call.clone(), format!("{call} + quantity"), format!("COALESCE({call}, age)"), format!("CASE WHEN active THEN {call} ELSE quantity END")] {
                    assert_eq!(check_expr(&expression, &schema).expect("numeric ranking result"), expected, "{expression}");
                }
                assert_eq!(check_expr(&format!("{call} + price"), &schema).expect("floating ranking arithmetic"), ExprType::Float);
            }
        }
    }

    #[test]
    fn ranking_inference_rejects_arguments_and_invalid_result_uses() {
        let schema = sample_schema();
        for function in ["ROW_NUMBER", "RANK", "DENSE_RANK", "PERCENT_RANK", "CUME_DIST"] {
            for window in ["()", "(ORDER BY age)", "(PARTITION BY active ORDER BY age)"] {
                for arguments in ["age", "NULL", "missing", "age, quantity", "*", "name AND active"] {
                    let expression = format!("{function}({arguments}) OVER {window}");
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
                let call = format!("{function}() OVER {window}");
                for expression in [format!("{call} AND active"), format!("UPPER({call})"), format!("COALESCE({call}, name)")] {
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }

    #[test]
    fn paired_statistics_keep_float_results_and_checked_operand_expressions() {
        let schema = sample_schema();
        for function in ["CORR", "COVAR"] {
            for arguments in ["quantity, price", "price, quantity", "NULL, price", "quantity, NULL", "missing, price", "quantity, missing", "quantity + age, price * 2"] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("paired statistic result"), ExprType::Float, "{expression}");
            }
            for expression in [format!("{function}(quantity, price) + age"), format!("COALESCE({function}(quantity, price), quantity)"), format!("CASE WHEN active THEN {function}(quantity, price) ELSE age END")] {
                assert_eq!(check_expr(&expression, &schema).expect("Float paired statistic composition"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn paired_statistics_reject_invalid_arity_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["CORR", "COVAR"] {
            for arguments in ["", "quantity", "quantity, price, age", "NULL, price, age", "name AND active, price", "quantity, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(quantity, price) AND active"), format!("UPPER({function}(quantity, price))"), format!("COALESCE({function}(quantity, price), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn quantile_inference_keeps_float_results_and_native_parameter_expressions() {
        let schema = sample_schema();
        for function in ["PERCENTILE", "QUARTILE"] {
            for arguments in ["quantity, 0", "price, 0.5", "quantity, 1", "NULL, 0.5", "missing, 0.5", "quantity, price", "price, 0.25 + 0.25"] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("numeric quantile result"), ExprType::Float, "{expression}");
            }
            for expression in [format!("{function}(quantity, 0.5) + age"), format!("COALESCE({function}(price, 0.5), quantity)")] {
                assert_eq!(check_expr(&expression, &schema).expect("Float quantile composition"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn quantile_inference_rejects_wrong_arity_values_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["PERCENTILE", "QUARTILE"] {
            for arguments in ["", "quantity", "quantity, 0.5, 1", "NULL, 0.5, 1", "name, 0.5", "active, 0.5", "day, 0.5", "moment, 0.5", "name AND active, 0.5", "quantity, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(price, 0.5) AND active"), format!("UPPER({function}(quantity, 0.5))"), format!("COALESCE({function}(price, 0.5), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn unary_statistics_and_sample_aliases_infer_numeric_float_results() {
        let schema = sample_schema();
        for function in ["STDDEV", "STDDEV_SAMP", "STDDEV_POP", "VARIANCE", "VAR_SAMP", "VAR_POP", "MEDIAN"] {
            for operand in ["quantity", "price", "NULL", "missing"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("numeric statistic result"), ExprType::Float, "{expression}");
            }
            for expression in [format!("{function}(quantity) + age"), format!("COALESCE({function}(price), quantity)"), format!("CASE WHEN active THEN {function}(price) ELSE age END")] {
                assert_eq!(check_expr(&expression, &schema).expect("Float statistic composition"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn unary_statistics_reject_invalid_arity_operands_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["STDDEV", "STDDEV_SAMP", "STDDEV_POP", "VARIANCE", "VAR_SAMP", "VAR_POP", "MEDIAN"] {
            for arguments in ["", "quantity, price", "NULL, quantity", "name", "active", "day", "moment", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(price) AND active"), format!("UPPER({function}(quantity))"), format!("COALESCE({function}(price), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn null_metrics_preserve_result_types_for_every_modeled_operand_kind() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for (function, expected) in [("COUNT_NULL", ExprType::Integer), ("NULL_RATE", ExprType::Float)] {
            for operand in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("null metric accepts any operand type"), expected, "{expression}");
            }
        }
        for expression in ["COUNT_NULL(name) + quantity", "COALESCE(COUNT_NULL(active), age)"] {
            assert_eq!(check_expr(expression, &schema).expect("integer null count"), ExprType::Integer, "{expression}");
        }
        for expression in ["NULL_RATE(name) + quantity", "COALESCE(NULL_RATE(active), price)", "COUNT_NULL(name) + price"] {
            assert_eq!(check_expr(expression, &schema).expect("floating null metric composition"), ExprType::Float, "{expression}");
        }
    }

    #[test]
    fn null_metrics_reject_invalid_arity_malformed_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["COUNT_NULL", "NULL_RATE"] {
            for arguments in ["", "name, name", "NULL, quantity", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("UPPER({function}(price))"), format!("COALESCE({function}(active), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn duckdb_aggregate_aliases_infer_canonical_types() {
        let schema = sample_schema();
        assert_eq!(check_expr("MEAN(price)", &schema).expect("mean alias"), ExprType::Float);
        assert_eq!(check_expr("COUNTIF(active)", &schema).expect("countif alias"), ExprType::Integer);
        assert_eq!(check_expr("COUNT_STAR()", &schema).expect("count star"), ExprType::Integer);
        assert!(check_expr("COUNT_STAR(price)", &schema).is_err());
        assert_eq!(check_expr("ARBITRARY(name)", &schema).expect("arbitrary alias"), ExprType::String);
        assert_eq!(check_expr("ARGMAX(name, price)", &schema).expect("argmax alias"), ExprType::String);
        assert_eq!(check_expr("ARGMIN(price, quantity)", &schema).expect("argmin alias"), ExprType::Float);
        for expression in ["MEAN(name)", "COUNTIF(name)", "ARBITRARY()", "ARGMAX(name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn conditional_count_infers_integer_with_boolean_and_numeric_predicates() {
        let schema = sample_schema();
        for operand in ["active", "quantity", "price", "NULL", "missing", "quantity > 0", "IS_NOT_NULL(name)"] {
            let expression = format!("COUNT_IF({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("count predicate coercion"), ExprType::Integer, "{expression}");
        }
        for expression in ["COUNT_IF(active) + age", "COALESCE(COUNT_IF(NULL), quantity)", "CASE WHEN active THEN COUNT_IF(price) ELSE age END"] {
            assert_eq!(check_expr(expression, &schema).expect("integer count composition"), ExprType::Integer, "{expression}");
        }
        assert_eq!(check_expr("COUNT_IF(quantity) + price", &schema).expect("numeric promotion"), ExprType::Float);
    }

    #[test]
    fn conditional_count_rejects_invalid_arity_operands_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for expression in ["COUNT_IF()", "COUNT_IF(active, active)", "COUNT_IF(name)", "COUNT_IF(day)", "COUNT_IF(moment)", "COUNT_IF(name AND active)", "COUNT_IF(name + quantity)", "COUNT_IF(quantity) AND active", "UPPER(COUNT_IF(price))", "COALESCE(COUNT_IF(active), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn boolean_aggregates_infer_boolean_with_native_numeric_coercions() {
        let schema = sample_schema();
        for function in ["BOOL_AND", "BOOL_OR"] {
            for operand in ["active", "quantity", "price", "NULL", "missing", "quantity > 0", "IS_NOT_NULL(name)"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("native Boolean aggregate cast"), ExprType::Boolean, "{expression}");
            }
            for expression in [format!("{function}(quantity) AND TRUE"), format!("NOT {function}(price)"), format!("COALESCE({function}(NULL), FALSE)")] {
                assert_eq!(check_expr(&expression, &schema).expect("Boolean aggregate composition"), ExprType::Boolean, "{expression}");
            }
        }
    }

    #[test]
    fn boolean_aggregates_reject_invalid_arity_operands_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["BOOL_AND", "BOOL_OR"] {
            for arguments in ["", "active, active", "name", "day", "moment", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(active) + quantity"), format!("UPPER({function}(quantity))"), format!("COALESCE({function}(price), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn clock_functions_infer_temporal_aliases_and_composed_results() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for expression in ["TODAY()", "CURRENT_DATE", "CURRENT_DATE()", "COALESCE(TODAY(), day)"] {
            assert_eq!(check_expr(expression, &schema).expect("date clock result"), ExprType::Date, "{expression}");
        }
        for expression in ["NOW()", "CURRENT_TIMESTAMP", "LOCALTIMESTAMP", "CURRENT_TIMESTAMP(0)", "CURRENT_TIMESTAMP(9)", "LOCALTIMESTAMP(3)", "COALESCE(NOW(), day)", "CASE WHEN active THEN TODAY() ELSE moment END"] {
            assert_eq!(check_expr(expression, &schema).expect("datetime clock result"), ExprType::DateTime, "{expression}");
        }
    }

    #[test]
    fn clock_functions_reject_arguments_children_and_invalid_temporal_uses() {
        let schema = sample_schema();
        for function in ["NOW", "TODAY", "CURRENT_DATE"] {
            for arguments in ["1", "1, 2", "name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["TODAY() + quantity", "LOCALTIMESTAMP AND active", "UPPER(TODAY())", "CURRENT_TIMESTAMP(name AND active)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn timestamp_inference_rejects_nonliteral_out_of_range_and_extra_precision() {
        let schema = sample_schema();
        for function in ["CURRENT_TIMESTAMP", "LOCALTIMESTAMP"] {
            for precision in ["-1", "10", "3.0", "NULL", "'3'", "quantity", "CAST(3 AS INT)", "3, 9"] {
                let expression = format!("{function}({precision})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn null_functions_infer_boolean_for_all_operand_types_and_boolean_compositions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["IS_NULL", "IS_NOT_NULL"] {
            for operand in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("null check accepts every operand type"), ExprType::Boolean, "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("NOT {function}(quantity)"), format!("COALESCE({function}(NULL), active)")] {
                assert_eq!(check_expr(&expression, &schema).expect("Boolean composition"), ExprType::Boolean, "{expression}");
            }
        }
    }

    #[test]
    fn null_functions_reject_wrong_arity_malformed_children_and_invalid_result_uses() {
        let schema = sample_schema();
        for function in ["IS_NULL", "IS_NOT_NULL"] {
            for arguments in ["", "name, name", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) + quantity"), format!("UPPER({function}(price))"), format!("COALESCE({function}(active), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn value_format_predicates_infer_boolean_for_all_modeled_operand_types() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["IS_DATE", "IS_DATETIME", "IS_BOOLEAN", "IS_NUMERIC", "IS_EMAIL", "IS_PHONE", "IS_URL", "IS_UUID", "IS_ALPHA", "IS_ALPHANUMERIC"] {
            for argument in ["name", "quantity", "price", "active", "day", "moment", "NULL", "missing"] {
                let expression = format!("{function}({argument})");
                assert_eq!(check_expr(&expression, &schema).expect("value predicate accepts any operand type"), ExprType::Boolean, "{expression}");
            }
            let expression = format!("{function}(name) AND active");
            assert_eq!(check_expr(&expression, &schema).expect("Boolean composition"), ExprType::Boolean, "{expression}");
        }
    }

    #[test]
    fn value_format_predicates_reject_wrong_arity_and_invalid_children_or_uses() {
        let schema = sample_schema();
        for function in ["IS_DATE", "IS_DATETIME", "IS_BOOLEAN", "IS_NUMERIC", "IS_EMAIL", "IS_PHONE", "IS_URL", "IS_UUID", "IS_ALPHA", "IS_ALPHANUMERIC"] {
            for arguments in ["", "name, name", "name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) + quantity"), format!("UPPER({function}(name))")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn ternary_functions_accept_native_conditions_and_unify_branch_types() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["IF", "IIF"] {
            for condition in ["active", "quantity", "price", "NULL", "missing"] {
                let expression = format!("{function}({condition}, name, first_name)");
                assert_eq!(check_expr(&expression, &schema).expect("native condition cast"), ExprType::String, "{expression}");
            }
            for (branches, expected) in [("quantity, age", ExprType::Integer), ("quantity, price", ExprType::Float), ("name, first_name", ExprType::String), ("active, TRUE", ExprType::Boolean), ("day, event_time", ExprType::DateTime), ("NULL, name", ExprType::String), ("name, NULL", ExprType::String), ("NULL, NULL", ExprType::Null), ("missing, quantity", ExprType::Integer), ("quantity, missing", ExprType::Integer), ("missing, other_missing", ExprType::Unknown)] {
                let expression = format!("{function}(active, {branches})");
                assert_eq!(check_expr(&expression, &schema).expect("ternary branch types"), expected, "{expression}");
            }
        }
    }

    #[test]
    fn ternary_functions_reject_invalid_arity_and_condition_types() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["IF", "IIF"] {
            for arguments in ["", "active", "active, quantity", "active, quantity, age, 0", "name, quantity, age", "day, quantity, age", "event_time, quantity, age"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn ternary_functions_keep_all_child_branch_and_result_errors() {
        let schema = sample_schema();
        for function in ["IF", "IIF"] {
            for arguments in ["name AND active, quantity, age", "TRUE, name AND active, name", "TRUE, quantity, name + quantity", "NULL, quantity, name + quantity", "active, name, quantity", "active, active, quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(active, name, first_name) + quantity"), format!("{function}(active, quantity, age) AND active"), format!("UPPER({function}(active, quantity, age))")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn nullif_preserves_the_first_operand_type_without_comparison_promotion() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for (arguments, expected) in [("quantity, price", ExprType::Integer), ("price, quantity", ExprType::Float), ("name, first_name", ExprType::String), ("active, TRUE", ExprType::Boolean), ("day, event_time", ExprType::Date), ("event_time, day", ExprType::DateTime), ("quantity, NULL", ExprType::Integer), ("NULL, quantity", ExprType::Null), ("quantity, missing", ExprType::Integer), ("missing, quantity", ExprType::Unknown), ("NULL, NULL", ExprType::Null)] {
            let expression = format!("NULLIF({arguments})");
            assert_eq!(check_expr(&expression, &schema).expect("first operand type"), expected, "{expression}");
        }
        assert_eq!(check_expr("COALESCE(NULLIF(quantity, price), age)", &schema).expect("integer composition"), ExprType::Integer);
        assert_eq!(check_expr("UPPER(NULLIF(name, first_name))", &schema).expect("string composition"), ExprType::String);
        assert_eq!(check_expr("NOT NULLIF(active, FALSE)", &schema).expect("boolean composition"), ExprType::Boolean);
    }

    #[test]
    fn nullif_requires_two_comparable_operands() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        for expression in ["NULLIF()", "NULLIF(quantity)", "NULLIF(quantity, age, 0)", "NULLIF(name, quantity)", "NULLIF(quantity, active)", "NULLIF(active, quantity)", "NULLIF(day, name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn nullif_keeps_child_and_result_type_errors() {
        let schema = sample_schema();
        for expression in ["NULLIF(name AND active, name)", "NULLIF(quantity, name AND active)", "NULLIF(name, first_name) + quantity", "NULLIF(quantity, price) AND active", "UPPER(NULLIF(quantity, price))", "COALESCE(NULLIF(name, first_name), quantity)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn null_fallback_functions_share_conditional_type_unification() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["COALESCE", "IFNULL", "NVL"] {
            for (arguments, expected) in [("quantity, age", ExprType::Integer), ("quantity, price", ExprType::Float), ("name, first_name", ExprType::String), ("active, TRUE", ExprType::Boolean), ("day, event_time", ExprType::DateTime), ("event_time, day", ExprType::DateTime), ("NULL, day", ExprType::Date), ("NULL, name", ExprType::String), ("name, NULL", ExprType::String), ("NULL, NULL", ExprType::Null), ("missing, quantity", ExprType::Integer), ("quantity, missing", ExprType::Integer), ("missing, other_missing", ExprType::Unknown)] {
                let expression = format!("{function}({arguments})");
                assert_eq!(check_expr(&expression, &schema).expect("conditional result"), expected, "{expression}");
            }
        }
    }

    #[test]
    fn null_fallback_functions_enforce_distinct_arity_contracts() {
        let schema = sample_schema();
        assert!(check_expr("COALESCE()", &schema).is_err());
        assert_eq!(check_expr("COALESCE(quantity)", &schema).expect("single coalesce value"), ExprType::Integer);
        assert_eq!(check_expr("COALESCE(NULL, NULL, name)", &schema).expect("variadic coalesce"), ExprType::String);
        for function in ["IFNULL", "NVL"] {
            for arguments in ["", "quantity", "quantity, age, 0"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn null_fallback_functions_keep_branch_child_and_result_errors() {
        let schema = sample_schema();
        for function in ["COALESCE", "IFNULL", "NVL"] {
            for arguments in ["quantity, name", "name, quantity", "active, quantity", "NULL, name AND active", "name AND active, name"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name, first_name) + quantity"), format!("{function}(quantity, age) AND active"), format!("UPPER({function}(quantity, age))")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn value_aggregates_preserve_operand_types() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["MIN", "MAX", "MODE", "ANY_VALUE"] {
            for (operand, expected) in [("quantity", ExprType::Integer), ("price", ExprType::Float), ("name", ExprType::String), ("active", ExprType::Boolean), ("day", ExprType::Date), ("event_time", ExprType::DateTime), ("NULL", ExprType::Null), ("missing", ExprType::Unknown)] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("value aggregate"), expected, "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(ANY_VALUE(quantity), age)", &schema).expect("integer composition"), ExprType::Integer);
        assert_eq!(check_expr("UPPER(ANY_VALUE(name))", &schema).expect("string composition"), ExprType::String);
        assert_eq!(check_expr("NOT ANY_VALUE(active)", &schema).expect("boolean composition"), ExprType::Boolean);
    }

    #[test]
    fn value_aggregates_require_exactly_one_argument() {
        let schema = sample_schema();
        for function in ["MIN", "MAX", "MODE", "ANY_VALUE"] {
            for arguments in ["", "quantity, price"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn value_aggregates_keep_child_and_result_type_errors() {
        let schema = sample_schema();
        for function in ["MIN", "MAX", "MODE", "ANY_VALUE"] {
            for expression in [format!("{function}(name AND active)"), format!("{function}(name) + quantity"), format!("{function}(quantity) AND active"), format!("UPPER({function}(quantity))"), format!("COALESCE({function}(name), quantity)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn numeric_aggregates_preserve_sum_and_average_result_types() {
        let schema = sample_schema();
        for (operand, sum_type) in [("quantity", ExprType::Integer), ("price", ExprType::Float), ("NULL", ExprType::Float), ("missing", ExprType::Float)] {
            let expression = format!("SUM({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("sum result"), sum_type, "{expression}");
            let expression = format!("AVG({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("average result"), ExprType::Float, "{expression}");
        }
        for expression in ["SUM(DISTINCT quantity)", "COALESCE(SUM(quantity), age)", "SUM(quantity) + age", "SUM(quantity) / COUNT(*)", "CASE WHEN active THEN SUM(quantity) ELSE age END"] {
            assert_eq!(check_expr(expression, &schema).expect("integer aggregate composition"), ExprType::Integer, "{expression}");
        }
        for expression in ["SUM(quantity) + price", "COALESCE(SUM(quantity), price)", "AVG(quantity) + age"] {
            assert_eq!(check_expr(expression, &schema).expect("floating aggregate composition"), ExprType::Float, "{expression}");
        }
    }

    #[test]
    fn numeric_aggregates_require_exactly_one_argument() {
        let schema = sample_schema();
        for expression in ["SUM()", "SUM(quantity, price)", "AVG()", "AVG(quantity, price)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn numeric_aggregates_keep_operand_child_and_result_errors() {
        let schema = sample_schema();
        for expression in ["SUM(name)", "AVG(name)", "SUM(name AND active)", "AVG(name + quantity)", "SUM(quantity) AND active", "UPPER(SUM(quantity))", "COALESCE(SUM(quantity), name)", "UPPER(AVG(price))"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn logarithms_infer_float_for_native_primitive_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for operand in ["quantity", "price", "name", "active", "day", "event_time", "NULL", "missing"] {
            for function in ["LOG", "LN", "LOG10", "LOG2"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("unary logarithm coercion"), ExprType::Float, "{expression}");
            }
            for expression in [format!("LOG({operand}, 16)"), format!("LOG(2, {operand})")] {
                assert_eq!(check_expr(&expression, &schema).expect("binary logarithm coercion"), ExprType::Float, "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(LN(name), quantity)", &schema).expect("numeric composition"), ExprType::Float);
    }

    #[test]
    fn logarithms_require_native_argument_counts() {
        let schema = sample_schema();
        for expression in ["LOG()", "LOG(price, quantity, 2)", "LN()", "LN(price, 2)", "LOG10()", "LOG10(price, 2)", "LOG2()", "LOG2(price, 2)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn logarithms_keep_child_and_result_type_errors() {
        let schema = sample_schema();
        for expression in ["LOG(name AND active)", "LN(name + quantity)", "LOG(name AND active, quantity)", "LOG(quantity, name + quantity)", "LOG10(name AND active)", "LOG2(name + quantity)", "LN(name) AND active", "UPPER(LOG2(name))", "COALESCE(LOG10(name), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn root_and_power_infer_float_for_native_primitive_coercions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for operand in ["quantity", "price", "name", "active", "day", "event_time", "NULL", "missing"] {
            let expression = format!("SQRT({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("root coercion"), ExprType::Float, "{expression}");
            for function in ["POWER", "POW"] {
                for expression in [format!("{function}({operand}, 2)"), format!("{function}(2, {operand})")] {
                    assert_eq!(check_expr(&expression, &schema).expect("power coercion"), ExprType::Float, "{expression}");
                }
            }
        }
        assert_eq!(check_expr("COALESCE(SQRT(name), quantity)", &schema).expect("numeric composition"), ExprType::Float);
    }

    #[test]
    fn root_and_power_require_native_argument_counts() {
        let schema = sample_schema();
        for expression in ["SQRT()", "SQRT(price, 2)", "POWER()", "POWER(price)", "POWER(price, 2, 3)", "POW()", "POW(price)", "POW(price, 2, 3)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn root_and_power_keep_child_and_result_type_errors() {
        let schema = sample_schema();
        for expression in ["SQRT(name AND active)", "POWER(name + quantity, 2)", "POWER(2, name AND active)", "POW(name AND active, 2)", "POW(2, name + quantity)", "SQRT(name) AND active", "UPPER(POWER(name, quantity))", "COALESCE(POW(name, quantity), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn exponential_and_pi_infer_float_through_numeric_and_conditional_uses() {
        let schema = sample_schema();
        for expression in ["EXP(quantity)", "EXP(price)", "EXP(NULL)", "EXP(missing)", "PI()", "EXP(quantity) + age", "PI() + quantity", "COALESCE(EXP(price), quantity)", "COALESCE(PI(), price)", "CASE WHEN active THEN PI() ELSE quantity END"] {
            assert_eq!(check_expr(expression, &schema).expect("Float exponential or constant result"), ExprType::Float, "{expression}");
        }
    }

    #[test]
    fn exponential_and_pi_reject_invalid_arities_operands_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for expression in ["EXP()", "EXP(quantity, price)", "PI(quantity)", "PI(quantity, price)", "EXP(name)", "EXP(active)", "EXP(day)", "EXP(moment)", "EXP(name AND active)", "EXP(name + quantity)", "PI(name AND active)", "EXP(price) AND active", "PI() AND active", "UPPER(EXP(quantity))", "UPPER(PI())", "COALESCE(PI(), name)", "COALESCE(EXP(price), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn unary_float_math_infers_native_coercions_and_composed_results() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["CBRT", "DEGREES", "RADIANS", "SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "SINH", "COSH", "TANH", "COT", "SEC", "CSC"] {
            for operand in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing"] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("native Float64 coercion"), ExprType::Float, "{expression}");
            }
            for expression in [format!("{function}(name) + quantity"), format!("COALESCE({function}(quantity), price)"), format!("CASE WHEN active THEN {function}(price) ELSE quantity END")] {
                assert_eq!(check_expr(&expression, &schema).expect("Float result composition"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn unary_float_math_rejects_wrong_arity_children_and_result_uses() {
        let schema = sample_schema();
        for function in ["CBRT", "DEGREES", "RADIANS", "SIN", "COS", "TAN", "ASIN", "ACOS", "ATAN", "SINH", "COSH", "TANH", "COT", "SEC", "CSC"] {
            for arguments in ["", "quantity, price", "name AND active", "name + quantity"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(name) AND active"), format!("UPPER({function}(quantity))"), format!("COALESCE({function}(price), name)")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn sign_infers_integer_with_native_coercions_and_numeric_compositions() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for operand in ["quantity", "price", "name", "active", "day", "moment", "NULL", "missing"] {
            let expression = format!("SIGN({operand})");
            assert_eq!(check_expr(&expression, &schema).expect("native sign coercion"), ExprType::Integer, "{expression}");
        }
        for expression in ["SIGN(name) + quantity", "COALESCE(SIGN(NULL), age)", "CASE WHEN active THEN SIGN(price) ELSE quantity END"] {
            assert_eq!(check_expr(expression, &schema).expect("integer sign result"), ExprType::Integer, "{expression}");
        }
        assert_eq!(check_expr("SIGN(quantity) + price", &schema).expect("numeric promotion"), ExprType::Float);
    }

    #[test]
    fn sign_rejects_wrong_arity_malformed_children_and_invalid_result_uses() {
        let schema = sample_schema();
        for expression in ["SIGN()", "SIGN(quantity, price)", "SIGN(name + quantity)", "SIGN(name AND active)", "SIGN(price) AND active", "UPPER(SIGN(name))", "COALESCE(SIGN(name), name)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn truncation_preserves_numeric_types_and_propagates_composed_results() {
        let schema = sample_schema();
        for function in ["TRUNC", "TRUNCATE"] {
            for operand in ["price", "NULL", "missing"] {
                for expression in [format!("{function}({operand})"), format!("{function}({operand}, 2)")] {
                    assert_eq!(check_expr(&expression, &schema).expect("floating or unresolved truncation"), ExprType::Float, "{expression}");
                }
            }
            for expression in [format!("{function}(quantity)"), format!("{function}(quantity, 0)"), format!("{function}(quantity, 15)"), format!("COALESCE({function}(quantity), age)"), format!("{function}(quantity) + age"), format!("CASE WHEN active THEN {function}(quantity) ELSE age END")] {
                assert_eq!(check_expr(&expression, &schema).expect("integer truncation"), ExprType::Integer, "{expression}");
            }
            for expression in [format!("{function}(quantity) + price"), format!("COALESCE({function}(quantity), price)")] {
                assert_eq!(check_expr(&expression, &schema).expect("mixed numeric truncation"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn truncation_rejects_invalid_arity_operands_children_and_result_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("moment".to_string(), ExprType::DateTime);
        for function in ["TRUNC", "TRUNCATE"] {
            for arguments in ["", "quantity, 1, 2", "name", "active", "day", "moment", "name AND active, 1", "quantity, name AND active"] {
                let expression = format!("{function}({arguments})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
            for expression in [format!("{function}(quantity) AND active"), format!("UPPER({function}(quantity))")] {
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn round_returns_float() {
        let schema = sample_schema();
        for operand in ["price", "NULL", "missing"] {
            for expression in [format!("ROUND({operand})"), format!("ROUND({operand}, 2)")] {
                assert_eq!(check_expr(&expression, &schema).expect("floating or unresolved rounding"), ExprType::Float, "{expression}");
            }
        }
    }

    #[test]
    fn round_preserves_integer_types_through_numeric_and_conditional_compositions() {
        let schema = sample_schema();
        for expression in ["ROUND(quantity)", "ROUND(quantity, 0)", "ROUND(quantity, 15)", "COALESCE(ROUND(quantity), age)", "ROUND(quantity) + age", "CASE WHEN active THEN ROUND(quantity) ELSE age END"] {
            assert_eq!(check_expr(expression, &schema).expect("integer rounding"), ExprType::Integer, "{expression}");
        }
        for expression in ["ROUND(quantity) + price", "COALESCE(ROUND(quantity), price)"] {
            assert_eq!(check_expr(expression, &schema).expect("mixed numeric rounding"), ExprType::Float, "{expression}");
        }
    }

    #[test]
    fn round_rejects_invalid_arity_operands_and_surrounding_uses() {
        let mut schema = sample_schema();
        schema.insert("day".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for expression in ["ROUND()", "ROUND(quantity, 1, 2)", "ROUND(name)", "ROUND(active)", "ROUND(day)", "ROUND(event_time)", "ROUND(name AND active, 1)", "ROUND(quantity, name AND active)", "ROUND(quantity) AND active", "UPPER(ROUND(quantity))"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn rounding_inference_preserves_integers_and_matches_native_float_coercions() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for function in ["FLOOR", "CEIL", "CEILING"] {
            for (operand, expected) in [
                ("quantity", ExprType::Integer), ("price", ExprType::Float),
                ("name", ExprType::Float), ("active", ExprType::Float),
                ("NULL", ExprType::Float), ("missing", ExprType::Float),
                ("date_value", ExprType::Float), ("event_time", ExprType::Float),
            ] {
                let expression = format!("{function}({operand})");
                assert_eq!(check_expr(&expression, &schema).expect("native rounding input"), expected, "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(CEIL(quantity), NULL)", &schema).expect("integer rounding composition"), ExprType::Integer);
    }

    #[test]
    fn rounding_inference_rejects_invalid_operands_variants_and_compositions() {
        let schema = sample_schema();
        for function in ["FLOOR", "CEIL", "CEILING"] {
            for operand in ["name + quantity", "name AND active", "NOT quantity"] {
                let expression = format!("{function}({operand})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in ["FLOOR(price) AND active", "LENGTH(CEIL(price))", "FLOOR(quantity TO YEAR)", "CEIL(price TO MONTH)", "CEILING()", "CEILING(price, 2)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn floor_and_ceil_enforce_the_inference_depth_boundary() {
        type Ast = sqlparser::ast::Expr;
        let schema = sample_schema();
        for ceil in [false, true] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(sqlparser::ast::Ident::new("quantity"));
                for _ in 0..nesting {
                    expression = if ceil {
                        Ast::Ceil { expr: Box::new(expression), field: sqlparser::ast::DateTimeField::NoDateTime }
                    } else {
                        Ast::Floor { expr: Box::new(expression), field: sqlparser::ast::DateTimeField::NoDateTime }
                    };
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("rounding at depth boundary"), ExprType::Integer);
                } else {
                    assert!(result.is_err(), "ceil={ceil}; nesting={nesting}");
                }
            }
        }
    }

    // ── CASE ─────────────────────────────────────────────────────────────

    #[test]
    fn case_matching_branches() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CASE WHEN age < 18 THEN 'minor' ELSE 'adult' END", &s).unwrap(),
            ExprType::String
        );
    }

    #[test]
    fn case_result_types_remain_checked_in_both_case_forms() {
        let schema = sample_schema();
        for expression in [
            "CASE WHEN active THEN 'yes' ELSE 42 END",
            "CASE active WHEN TRUE THEN 'yes' ELSE 42 END",
        ] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn simple_case_rejects_incompatible_when_candidates() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for (operand, candidate) in [
            ("name", "quantity"), ("quantity", "name"),
            ("active", "quantity"), ("quantity", "active"),
            ("date_value", "name"), ("name", "event_time"),
            ("event_time", "active"), ("price", "active"),
        ] {
            let simple = format!("CASE {operand} WHEN {candidate} THEN 1 ELSE 0 END");
            let searched = format!("CASE WHEN {operand} = {candidate} THEN 1 ELSE 0 END");
            assert!(check_expr(&simple, &schema).is_err(), "{simple}");
            assert!(check_expr(&searched, &schema).is_err(), "{searched}");
        }
        for expression in [
            "CASE quantity WHEN 1 THEN 10 WHEN name THEN 20 ELSE 0 END",
            "CASE quantity WHEN NULL THEN 10 WHEN active THEN 20 ELSE 0 END",
        ] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn simple_case_preserves_compatible_and_permissive_comparisons() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for (operand, candidate) in [
            ("quantity", "price"), ("price", "quantity"),
            ("date_value", "event_time"), ("event_time", "date_value"),
            ("name", "name"), ("active", "active"),
            ("quantity", "NULL"), ("NULL", "quantity"),
            ("quantity", "missing"), ("missing", "quantity"),
            ("missing", "name"), ("NULL", "name"),
        ] {
            let expression = format!("CASE {operand} WHEN {candidate} THEN 1 ELSE 0 END");
            assert_eq!(check_expr(&expression, &schema).expect("compatible CASE comparison"), ExprType::Integer, "{expression}");
        }
        for condition in ["active", "NULL", "missing"] {
            let expression = format!("CASE WHEN {condition} THEN 1 ELSE 0 END");
            assert_eq!(check_expr(&expression, &schema).expect("compatible searched CASE"), ExprType::Integer, "{expression}");
        }
        for condition in ["name", "quantity"] {
            let expression = format!("CASE WHEN {condition} THEN 1 ELSE 0 END");
            assert!(check_expr(&expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn casts_cannot_hide_invalid_operand_expressions() {
        let schema = sample_schema();
        for kind in ["CAST", "TRY_CAST"] {
            for (operand, target) in [
                ("name + 1", "BIGINT"),
                ("name AND active", "BOOLEAN"),
                ("NOT quantity", "BOOLEAN"),
                ("LENGTH(quantity)", "VARCHAR(12)"),
            ] {
                let expression = format!("{kind}({operand} AS {target})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
    }

    #[test]
    fn casts_infer_target_types_without_rejecting_valid_conversions() {
        let schema = sample_schema();
        for kind in ["CAST", "TRY_CAST"] {
            for (operand, target, expected) in [
                ("name", "BIGINT", ExprType::Integer),
                ("quantity", "VARCHAR(12)", ExprType::String),
                ("NULL", "DATE", ExprType::Date),
                ("missing", "DOUBLE", ExprType::Float),
                ("active", "BOOLEAN", ExprType::Boolean),
                ("quantity", "TIMESTAMP", ExprType::DateTime),
            ] {
                let expression = format!("{kind}({operand} AS {target})");
                assert_eq!(check_expr(&expression, &schema).expect("valid cast operand"), expected, "{expression}");
            }
        }
        for expression in ["TRY_CAST(quantity AS BIGINT) + 1e-3", "CAST(TRY_CAST(name AS BIGINT) AS DOUBLE)"] {
            assert_eq!(check_expr(expression, &schema).expect("composite cast expression"), ExprType::Float, "{expression}");
        }
    }

    #[test]
    fn casts_reject_unsupported_format_clauses() {
        let schema = sample_schema();
        for kind in ["CAST", "TRY_CAST"] {
            for (operand, target, format) in [
                ("name", "DATE", "YYYY-MM-DD"), ("quantity", "VARCHAR", "XX"),
                ("NULL", "BIGINT", "99"), ("NULL", "DATE", ""),
                ("missing", "VARCHAR", "XX"),
            ] {
                let expression = format!("{kind}({operand} AS {target} FORMAT '{format}')");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        for expression in [
            "COALESCE(CAST(quantity AS VARCHAR FORMAT 'XX'), 'fallback')",
            "CAST(TRY_CAST(name AS DATE FORMAT 'YYYY-MM-DD') AS VARCHAR)",
        ] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn cast_nesting_obeys_the_type_check_depth_boundary() {
        let schema = sample_schema();
        for try_cast in [false, true] {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident::new("quantity"));
                for _ in 0..nesting {
                    expression = if try_cast {
                        sqlparser::ast::Expr::TryCast { expr: Box::new(expression), data_type: sqlparser::ast::DataType::BigInt(None), format: None }
                    } else {
                        sqlparser::ast::Expr::Cast { expr: Box::new(expression), data_type: sqlparser::ast::DataType::BigInt(None), format: None }
                    };
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("cast at depth boundary"), ExprType::Integer);
                } else {
                    assert!(result.is_err(), "cast nesting {nesting}; try_cast={try_cast}");
                }
            }
        }
    }

    #[test]
    fn pattern_predicates_reject_known_nonstring_pattern_types() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for operator in ["LIKE", "ILIKE", "SIMILAR TO", "NOT LIKE", "NOT ILIKE", "NOT SIMILAR TO", "MATCHES"] {
            for input in ["name", "NULL", "missing"] {
                for pattern in ["quantity", "price", "active", "date_value", "event_time"] {
                    let expression = format!("{input} {operator} {pattern}");
                    assert!(check_expr(&expression, &schema).is_err(), "{expression}");
                }
            }
        }
    }

    #[test]
    fn pattern_predicates_preserve_nullable_and_unknown_string_types() {
        let mut schema = sample_schema();
        schema.insert("pattern_value".to_string(), ExprType::String);
        for operator in ["LIKE", "ILIKE", "SIMILAR TO", "NOT LIKE", "NOT ILIKE", "NOT SIMILAR TO", "MATCHES"] {
            for input in ["name", "NULL", "missing"] {
                for pattern in ["pattern_value", "NULL", "missing_pattern"] {
                    let expression = format!("{input} {operator} {pattern}");
                    assert_eq!(check_expr(&expression, &schema).expect("compatible pattern types"), ExprType::Boolean, "{expression}");
                }
            }
        }
    }

    // ── COALESCE ─────────────────────────────────────────────────────────

    #[test]
    fn coalesce_compatible() {
        let s = sample_schema();
        assert_eq!(
            check_expr("COALESCE(first_name, last_name)", &s).unwrap(),
            ExprType::String
        );
    }

    #[test]
    fn coalesce_incompatible() {
        let s = sample_schema();
        let err = check_expr("COALESCE(name, age)", &s).unwrap_err();
        assert!(err.message.contains("Incompatible"), "error: {err}");
    }

    // ── IS NULL ──────────────────────────────────────────────────────────

    #[test]
    fn is_null_any_type() {
        let s = sample_schema();
        assert_eq!(check_expr("name IS NULL", &s).unwrap(), ExprType::Boolean);
        assert_eq!(
            check_expr("price IS NOT NULL", &s).unwrap(),
            ExprType::Boolean
        );
    }

    #[test]
    fn truth_predicates_infer_boolean_and_validate_operand_expressions() {
        let schema = sample_schema();
        for predicate in ["IS TRUE", "IS NOT TRUE", "IS FALSE", "IS NOT FALSE", "IS UNKNOWN", "IS NOT UNKNOWN"] {
            for operand in ["active", "NULL", "missing"] {
                let expression = format!("{operand} {predicate}");
                assert_eq!(check_expr(&expression, &schema).expect("truth predicate"), ExprType::Boolean, "{expression}");
            }
            for operand in ["name AND active", "NOT quantity"] {
                let expression = format!("({operand}) {predicate}");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(active IS UNKNOWN, NULL)", &schema).expect("truth result unification"), ExprType::Boolean);
        for expression in ["(active IS NOT TRUE) + quantity", "LENGTH(active IS NOT FALSE)", "CAST((name AND active) IS NOT TRUE AS BOOLEAN)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn truth_predicates_obey_the_type_check_depth_boundary() {
        type Ast = sqlparser::ast::Expr;
        let constructors: [fn(Box<Ast>) -> Ast; 6] = [Ast::IsTrue, Ast::IsNotTrue, Ast::IsFalse, Ast::IsNotFalse, Ast::IsUnknown, Ast::IsNotUnknown];
        let schema = sample_schema();
        for construct in constructors {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(sqlparser::ast::Ident::new("active"));
                for _ in 0..nesting {
                    expression = construct(Box::new(expression));
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("truth predicate at depth boundary"), ExprType::Boolean);
                } else {
                    assert!(result.is_err(), "truth predicate nesting {nesting}");
                }
            }
        }
    }

    #[test]
    fn null_safe_comparisons_infer_boolean_and_validate_both_operands() {
        let mut schema = sample_schema();
        schema.insert("date_value".to_string(), ExprType::Date);
        schema.insert("event_time".to_string(), ExprType::DateTime);
        for operator in ["IS DISTINCT FROM", "IS NOT DISTINCT FROM"] {
            for (left, right) in [
                ("name", "first_name"), ("quantity", "price"), ("date_value", "event_time"),
                ("active", "active"), ("NULL", "quantity"), ("quantity", "NULL"), ("NULL", "NULL"),
                ("missing", "name"), ("name", "missing"),
            ] {
                let expression = format!("({left}) {operator} ({right})");
                assert_eq!(check_expr(&expression, &schema).expect("compatible null-safe comparison"), ExprType::Boolean, "{expression}");
            }
            for (left, right) in [
                ("name", "quantity"), ("active", "quantity"), ("date_value", "name"),
                ("name AND active", "first_name"), ("name", "NOT quantity"),
            ] {
                let expression = format!("({left}) {operator} ({right})");
                assert!(check_expr(&expression, &schema).is_err(), "{expression}");
            }
        }
        assert_eq!(check_expr("COALESCE(name IS DISTINCT FROM first_name, NULL)", &schema).expect("null-safe comparison result"), ExprType::Boolean);
        for expression in ["(name IS DISTINCT FROM first_name) + quantity", "LENGTH(name IS NOT DISTINCT FROM first_name)", "CAST((name AND active) IS NOT DISTINCT FROM first_name AS BOOLEAN)"] {
            assert!(check_expr(expression, &schema).is_err(), "{expression}");
        }
    }

    #[test]
    fn null_safe_comparisons_obey_the_type_check_depth_boundary() {
        type Ast = sqlparser::ast::Expr;
        let constructors: [fn(Box<Ast>, Box<Ast>) -> Ast; 2] = [Ast::IsDistinctFrom, Ast::IsNotDistinctFrom];
        let schema = sample_schema();
        for construct in constructors {
            for nesting in [MAX_DEPTH, MAX_DEPTH.saturating_add(1)] {
                let mut expression = Ast::Identifier(sqlparser::ast::Ident::new("quantity"));
                for _ in 0..nesting {
                    expression = construct(Box::new(expression), Box::new(Ast::Value(sqlparser::ast::Value::Null)));
                }
                let result = check(&expression, &schema);
                if nesting == MAX_DEPTH {
                    assert_eq!(result.expect("null-safe comparison at depth boundary"), ExprType::Boolean);
                } else {
                    assert!(result.is_err(), "null-safe comparison nesting {nesting}");
                }
            }
        }
    }

    // ── Unknown tolerance ────────────────────────────────────────────────

    #[test]
    fn unknown_column_no_error() {
        let s = sample_schema();
        // nonexistent column → Unknown, arithmetic with Unknown → Unknown
        assert_eq!(
            check_expr("nonexistent * 2", &s).unwrap(),
            ExprType::Unknown
        );
    }

    #[test]
    fn unknown_function_no_error() {
        let s = sample_schema();
        assert_eq!(
            check_expr("CUSTOM_FUNC(name)", &s).unwrap(),
            ExprType::Unknown
        );
    }

    // ── Error messages ───────────────────────────────────────────────────

    #[test]
    fn error_includes_column_name() {
        let s = sample_schema();
        let err = check_expr("name * 2", &s).unwrap_err();
        assert!(err.message.contains("name"), "should mention column name");
    }

    /// The first call a hint recommends (`F(column ...)`), with `column` replaced
    /// by the offending column.
    fn recommended_call(hint: &str, column: &str) -> String {
        let open = hint.find("(column").expect("hint recommends a call on `column`");
        let name_start = hint[..open]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |index| index + 1);
        let close = open + hint[open..].find(')').expect("recommended call is closed");
        hint[name_start..=close].replace("column", column)
    }

    /// A hint is only useful if following it fixes the expression: the
    /// recommended conversion must type-check and be one the translator runs.
    #[test]
    fn recommended_conversion_fixes_the_expression() {
        let s = sample_schema();
        let engine = crate::engine::create_engine();
        for (failing, column) in [
            ("name + 10", "name"),
            // `'id: ' || age` is valid: native `||` converts numbers to text.
            ("active + 1", "active"),
        ] {
            let err = check_expr(failing, &s).unwrap_err();
            let hint = err.suggestion.expect("a conversion hint");
            let fixed = failing.replacen(column, &recommended_call(&hint, column), 1);

            assert!(
                check_expr(&fixed, &s).is_ok(),
                "{failing:?} -> {fixed:?} should type-check (hint: {hint:?})"
            );
            assert!(
                engine.parse_to_polars(&fixed).is_ok(),
                "{failing:?} -> {fixed:?} should translate (hint: {hint:?})"
            );
        }
    }

    // ── schema_from_polars ───────────────────────────────────────────────

    #[test]
    fn polars_schema_conversion() {
        use polars::prelude::*;
        let df = df! {
            "a" => &[1i64],
            "b" => &[1.0f64],
            "c" => &["x"],
        }
        .unwrap();
        let schema = schema_from_polars(df.schema().as_ref());
        assert_eq!(schema.get("a"), Some(&ExprType::Integer));
        assert_eq!(schema.get("b"), Some(&ExprType::Float));
        assert_eq!(schema.get("c"), Some(&ExprType::String));
    }

    #[test]
    fn polars_wide_integer_types_remain_integer_facts() {
        assert_eq!(
            polars_dtype_to_expr_type(&polars::prelude::DataType::Int128),
            ExprType::Integer
        );
        assert_eq!(
            polars_dtype_to_expr_type(&polars::prelude::DataType::UInt128),
            ExprType::Integer
        );
    }

    #[test]
    fn string_list_functions_validate_two_string_expressions_and_infer_lists() {
        let schema = sample_schema();
        for function in ["SPLIT","REGEX_SPLIT","REGEXP_SPLIT","REGEX_EXTRACT_ALL","REGEXP_EXTRACT_ALL"] {
            for arguments in ["name,','","NULL,name","name,NULL","NULL,NULL","name,''","missing,name"] {
                assert_eq!(check_expr(&format!("{function}({arguments})"),&schema).expect("split result type"),ExprType::Unknown);
            }
            for arguments in ["","name","name,',',2","quantity,NULL","NULL,quantity","active,name","name,TRUE","*,name","name,*","value => name,','","name AND active,','"] {
                assert!(check_expr(&format!("{function}({arguments})"),&schema).is_err(),"{function}: {arguments}");
            }
        }
    }
