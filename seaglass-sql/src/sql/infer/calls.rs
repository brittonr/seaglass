fn check_function(
    func: &sqlparser::ast::Function,
    schema: &Schema,
    depth: u32,
) -> Result<ExprType, TypeError> {
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));

    let raw_name = func.name.to_string();
    debug_assert!(!raw_name.is_empty());
    match crate::function_rewrites::rewrite_function(func) {
        Ok(Some(rewritten)) => return check_with_depth(&rewritten, schema, depth),
        Ok(None) => {}
        Err(error) => return Err(TypeError { message: error.to_string(), suggestion: None }),
    }

    let raw_name = raw_name.to_uppercase();
    let name = super::function_aliases::canonical_function_name(&raw_name).to_string();
    // A lambda argument (`x -> body`) names a parameter, not a column; the translator checks it.
    if crate::sql_lambda::is_lambda_call(func) {
        return Ok(ExprType::Unknown);
    }
    let arg_types = check_function_args(func, schema, depth)?;

    match name.as_str() {
        // String functions → String
        "UPPER" | "UCASE" | "LOWER" | "LCASE" | "REVERSE" | "INITCAP" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::String)
        }
        "PRINTF" | "FORMAT" => Ok(ExprType::String),
        "ENCODE" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Unknown)
        }
        "DECODE" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            Ok(ExprType::String)
        }
        "VERSION" => {
            if !arg_types.is_empty() {
                return Err(TypeError {
                    message: format!("{name} expects no arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::String)
        }
        "IN_SEARCH_PATH" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects a catalog and schema name"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Boolean)
        }
        "CURRENT_SCHEMAS" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects one Boolean argument"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Unknown)
        }
        "CURRENT_DATABASE" | "CURRENT_SCHEMA" => {
            if !arg_types.is_empty() {
                return Err(TypeError {
                    message: format!("{name} expects no arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::String)
        }
        "ARROW_CAST" => Ok(ExprType::Unknown),
        "UNHEX" | "FROM_HEX" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Unknown)
        }
        "TO_BASE64" | "BASE64" => Ok(ExprType::String),
        "FROM_BASE64" | "FROM_BINARY" => Ok(ExprType::Unknown),
        "CHR" | "CHAR" | "NCHAR" | "SPACE" | "SOUNDEX" | "MD5" | "SHA1" | "SHA256" | "REGEXP_ESCAPE" | "TO_BASE" | "PARSE_FILENAME" | "BAR" | "FORMATREADABLESIZE" | "FORMATREADABLEDECIMALSIZE" | "LEFT_GRAPHEME" | "RIGHT_GRAPHEME" | "TYPEOF"
        | "URL_ENCODE" | "URL_DECODE" | "NFC_NORMALIZE" | "STRIP_ACCENTS" | "FORMAT_BYTES" | "FORMAT_READABLE_SIZE" | "HEX" | "TO_HEX" | "BIN" | "TO_BINARY" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            // Native helpers own operand conversion and unsupported-value behavior.
            Ok(ExprType::String)
        }
        "TRIM" => {
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::String)
        }
        "BTRIM" | "LTRIM" | "RTRIM" => {
            if !(1..=2).contains(&arg_types.len()) {
                return Err(TypeError {
                    message: format!("{name} expects one or two arguments"),
                    suggestion: None,
                });
            }
            for index in 0..arg_types.len() {
                check_string_arg(&name, &arg_types, index)?;
            }
            Ok(ExprType::String)
        }
        "CONCAT" | "CONCAT_WS" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            let with_separator = name == "CONCAT_WS";
            if !with_separator && arg_types.len() < 2 {
                return Err(TypeError {
                    message: "CONCAT expects at least two arguments".to_string(),
                    suggestion: None,
                });
            }
            if with_separator && !matches!(func.args.first(), Some(FunctionArg::Unnamed(
                FunctionArgExpr::Expr(Expr::Value(Value::SingleQuotedString(_) | Value::Null))
            ))) {
                return Err(TypeError {
                    message: "CONCAT_WS expects a string literal or NULL separator".to_string(),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            // Native concatenation casts primitive value operands to text.
            Ok(ExprType::String)
        }
        "LPAD" | "RPAD" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            if !(2..=3).contains(&arg_types.len()) {
                return Err(TypeError {
                    message: format!("{name} expects two or three arguments"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            let valid_fill = matches!(
                func.args.get(2),
                None | Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(
                    Expr::Value(Value::SingleQuotedString(_) | Value::Null)
                )))
            );
            if !valid_fill {
                return Err(TypeError {
                    message: format!("{name} fill must be a string literal"),
                    suggestion: None,
                });
            }
            Ok(ExprType::String)
        }
        "TRANSLATE" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: "TRANSLATE expects exactly three arguments".to_string(),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError { message: "TRANSLATE arguments must be unnamed expressions".to_string(), suggestion: None });
            }
            for index in 0..3 { check_string_arg(&name, &arg_types, index)?; }
            Ok(ExprType::String)
        }
        "SUBSTRING_INDEX" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: "SUBSTRING_INDEX expects exactly three arguments".to_string(),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: "SUBSTRING_INDEX arguments must be unnamed expressions".to_string(),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            if !matches!(func.args.get(1), Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(Value::SingleQuotedString(_)))))) {
                return Err(TypeError {
                    message: "SUBSTRING_INDEX delimiter must be a string literal".to_string(),
                    suggestion: None,
                });
            }
            if !matches!(arg_types[2], ExprType::Integer | ExprType::Unknown | ExprType::Null) {
                return Err(TypeError { message: "SUBSTRING_INDEX count must be an integer or NULL".to_string(), suggestion: None });
            }
            if let Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))) = func.args.get(2) {
                let numeric_literal = matches!(expr, Expr::Value(Value::Number(_, _)))
                    || matches!(expr, Expr::UnaryOp { expr, .. } if matches!(expr.as_ref(), Expr::Value(Value::Number(_, _))));
                if numeric_literal && crate::adapters::literal_signed_i64(expr).is_none() {
                    return Err(TypeError { message: "SUBSTRING_INDEX count must fit a signed 64-bit integer".to_string(), suggestion: None });
                }
            }
            Ok(ExprType::String)
        }
        "REPEAT" | "REPLICATE" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            if !matches!(arg_types[0], ExprType::String | ExprType::Unknown | ExprType::Null) {
                return Err(TypeError {
                    message: format!("{name} expects a String or List argument, but got {}", arg_types[0]),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError { message: format!("{name} arguments must be unnamed expressions"), suggestion: None });
            }
            if !matches!(arg_types[1], ExprType::Integer | ExprType::Unknown | ExprType::Null) {
                return Err(TypeError { message: format!("{name} count must be an integer or NULL"), suggestion: None });
            }
            if let Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))) = func.args.get(1) {
                if matches!(expr, sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(value, _)) if value.parse::<i64>().is_err()) {
                    return Err(TypeError { message: format!("{name} count must be a non-negative signed 64-bit integer"), suggestion: None });
                }
            }
            Ok(ExprType::String)
        }
        "LEFT" | "RIGHT" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            // Counts retain native Int64 casting rather than numeric-only checks.
            Ok(ExprType::String)
        }
        "SUBSTRING" | "SUBSTR" | "SUBSTRING_GRAPHEME" => {
            if !(2..=3).contains(&arg_types.len()) {
                return Err(TypeError {
                    message: format!("{name} expects two or three arguments"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            check_substring_bound(&name, &arg_types[1], false)?;
            if let Some(length_type) = arg_types.get(2) {
                check_substring_bound(&name, length_type, true)?;
            }
            Ok(ExprType::String)
        }
        "REPLACE" => {
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: format!("{name} expects three arguments"),
                    suggestion: None,
                });
            }
            for index in 0..arg_types.len() {
                check_string_arg(&name, &arg_types, index)?;
            }
            Ok(ExprType::String)
        }

        "STARTS_WITH" | "ENDS_WITH" | "CONTAINS" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            // Native predicates convert primitive pattern values to text.
            Ok(ExprType::Boolean)
        }

        "LIKE_ESCAPE" | "ILIKE_ESCAPE" => {
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: format!("{name} expects exactly three arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Boolean)
        }
        "LEVENSHTEIN" | "EDITDIST3" | "SIMILARITY_SCORE" | "FUZZY_MATCH" | "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY"
        | "DAMERAU_LEVENSHTEIN" | "HAMMING" | "JACCARD" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            // Native helpers return NULL/false for non-text operands.
            Ok(match name.as_str() {
                "LEVENSHTEIN" | "DAMERAU_LEVENSHTEIN" | "HAMMING" => ExprType::Integer,
                "SIMILARITY_SCORE" | "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY" | "JACCARD" => ExprType::Float,
                _ => ExprType::Boolean,
            })
        }

        "ARRAY_CROSS_PRODUCT" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two list arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Unknown)
        }
        "LIST_DOT_PRODUCT" | "LIST_NEGATIVE_DOT_PRODUCT" | "LIST_DISTANCE"
        | "LIST_COSINE_SIMILARITY" | "LIST_COSINE_DISTANCE" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two list arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Float)
        }
        "LIST_LEN" | "ARRAY_LENGTH" | "ARRAY_SIZE" | "CARDINALITY"
        | "LIST_DROP_NULLS" | "ARRAY_COMPACT" | "LIST_ARG_MIN" | "LIST_ARG_MAX"
        | "LIST_NULL_COUNT" | "ARRAY_NULL_COUNT" | "LIST_REVERSE" | "ARRAY_REVERSE"
        | "LIST_UNIQUE" | "ARRAY_DISTINCT" | "LIST_DISTINCT" | "LIST_CAT" | "ARRAY_CAT" | "LIST_GRADE_UP" | "ARRAY_GRADE_UP" | "GRADE_UP" | "ARRAY_VALUE" | "UNPIVOT_LIST" | "ARRAY_RESIZE" | "LIST_RESIZE" | "LIST_CONCAT" | "RANGE" | "GENERATE_SERIES" | "LIST_APPEND" | "LIST_SELECT" | "ARRAY_SELECT" | "LIST_WHERE" | "ARRAY_WHERE" | "LIST_FIRST" | "ARRAY_FIRST"
        | "LIST_LAST" | "ARRAY_LAST" | "ARRAY_FLATTEN" | "ARRAY_TO_LIST"
        | "LIST_MIN" | "ARRAY_MIN" | "LIST_MAX" | "ARRAY_MAX"
        | "LIST_MEAN" | "LIST_AVG" | "ARRAY_AVG" | "LIST_MEDIAN" | "ARRAY_MEDIAN"
        | "LIST_STD" | "ARRAY_STD" | "LIST_STDDEV_SAMP" | "ARRAY_STDDEV_SAMP" | "LIST_STDDEV_POP" | "ARRAY_STDDEV_POP"
        | "LIST_VAR" | "ARRAY_VAR" | "LIST_VAR_SAMP" | "ARRAY_VAR_SAMP" | "LIST_VAR_POP" | "ARRAY_VAR_POP"
        | "LIST_SUM" | "ARRAY_SUM" | "LIST_PRODUCT" | "LIST_STRING_AGG" | "ARRAY_STRING_AGG"
        | "LIST_BOOL_AND" | "LIST_BOOL_OR" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            if !matches!(func.args.first(), Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} argument must be an unnamed expression"),
                    suggestion: None,
                });
            }
            // List-producing expressions use Unknown until the model gains a List type.
            if !matches!(arg_types[0], ExprType::Unknown | ExprType::Null) {
                let expected = if name == "ARRAY_TO_LIST" { "Array" } else { "List" };
                return Err(TypeError {
                    message: format!("{name} expects an {expected} argument, but got {}", arg_types[0]),
                    suggestion: None,
                });
            }
            Ok(match name.as_str() {
                "LIST_DROP_NULLS" | "ARRAY_COMPACT" | "LIST_REVERSE" | "ARRAY_REVERSE"
                | "LIST_UNIQUE" | "ARRAY_DISTINCT" | "LIST_DISTINCT" | "LIST_CAT" | "ARRAY_CAT" | "LIST_GRADE_UP" | "ARRAY_GRADE_UP" | "LIST_FIRST" | "ARRAY_FIRST"
                | "LIST_LAST" | "ARRAY_LAST" | "ARRAY_FLATTEN" | "ARRAY_TO_LIST"
                | "LIST_MIN" | "ARRAY_MIN" | "LIST_MAX" | "ARRAY_MAX"
                | "LIST_MEAN" | "ARRAY_AVG" | "LIST_MEDIAN" | "ARRAY_MEDIAN"
                | "LIST_STD" | "ARRAY_STD" | "LIST_STDDEV_SAMP" | "ARRAY_STDDEV_SAMP" | "LIST_STDDEV_POP" | "ARRAY_STDDEV_POP"
                | "LIST_VAR" | "ARRAY_VAR" | "LIST_VAR_SAMP" | "ARRAY_VAR_SAMP" | "LIST_VAR_POP" | "ARRAY_VAR_POP"
                | "LIST_SUM" | "ARRAY_SUM" | "LIST_PRODUCT" => ExprType::Unknown,
                "LIST_STRING_AGG" | "ARRAY_STRING_AGG" => ExprType::String,
                "LIST_BOOL_AND" | "LIST_BOOL_OR" => ExprType::Boolean,
                _ => ExprType::Integer,
            })
        }

        "LIST_CONTAINS" | "ARRAY_CONTAINS" | "LIST_COUNT" | "ARRAY_COUNT"
        | "LIST_POSITION" | "ARRAY_POSITION"
        | "LIST_GET" | "ARRAY_GET" | "LIST_SHIFT" | "ARRAY_SHIFT" | "ARRAY_REMOVE"
        | "LIST_FILL_NULL" | "ARRAY_FILL_NULL" | "LIST_TO_ARRAY" | "LIST_GATHER" | "ARRAY_GATHER"
        | "LIST_DIFF" | "ARRAY_DIFF" | "LIST_UNION" | "ARRAY_UNION"
        | "LIST_INTERSECT" | "ARRAY_INTERSECT" | "LIST_DIFFERENCE" | "ARRAY_EXCEPT"
        | "LIST_SYMMETRIC_DIFFERENCE" | "LIST_HEAD" | "LIST_TAIL" | "ARRAY_APPEND" | "ARRAY_PREPEND" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            if !matches!(arg_types[0], ExprType::Unknown | ExprType::Null) {
                return Err(TypeError {
                    message: format!("{name} expects a List first argument, but got {}", arg_types[0]),
                    suggestion: None,
                });
            }
            if matches!(name.as_str(), "LIST_GATHER" | "ARRAY_GATHER" | "LIST_UNION" | "ARRAY_UNION"
                | "LIST_INTERSECT" | "ARRAY_INTERSECT" | "LIST_DIFFERENCE" | "ARRAY_EXCEPT"
                | "LIST_SYMMETRIC_DIFFERENCE")
                && !matches!(arg_types[1], ExprType::Unknown | ExprType::Null)
            {
                return Err(TypeError {
                    message: format!("{name} expects a List second argument, but got {}", arg_types[1]),
                    suggestion: None,
                });
            }
            // Execution validates second-argument conversion, cardinality and compatibility.
            Ok(match name.as_str() {
                "LIST_COUNT" | "ARRAY_COUNT" | "LIST_POSITION" | "ARRAY_POSITION" => ExprType::Integer,
                "LIST_GET" | "ARRAY_GET" | "LIST_SHIFT" | "ARRAY_SHIFT" | "ARRAY_REMOVE"
                | "LIST_FILL_NULL" | "ARRAY_FILL_NULL" | "LIST_TO_ARRAY"
                | "LIST_GATHER" | "ARRAY_GATHER" | "LIST_DIFF" | "ARRAY_DIFF"
                | "LIST_UNION" | "ARRAY_UNION" | "LIST_INTERSECT" | "ARRAY_INTERSECT"
                | "LIST_DIFFERENCE" | "ARRAY_EXCEPT" | "LIST_SYMMETRIC_DIFFERENCE"
                | "LIST_HEAD" | "LIST_TAIL" | "ARRAY_APPEND" | "ARRAY_PREPEND" => ExprType::Unknown,
                _ => ExprType::Boolean,
            })
        }

        "ARRAY_CONCAT" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() < 2 {
                return Err(TypeError { message: format!("{name} expects at least two arguments"), suggestion: None });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError { message: format!("{name} arguments must be unnamed expressions"), suggestion: None });
            }
            if let Some(dtype) = arg_types.iter().find(|dtype| !matches!(dtype, ExprType::Unknown | ExprType::Null)) {
                return Err(TypeError { message: format!("{name} expects List arguments, but got {dtype}"), suggestion: None });
            }
            Ok(ExprType::Unknown)
        }

        "LIST_SLICE" | "ARRAY_SLICE" | "LIST_REPLACE" | "ARRAY_REPLACE" | "ARRAY_INSERT" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 3 {
                return Err(TypeError { message: format!("{name} expects exactly three arguments"), suggestion: None });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError { message: format!("{name} arguments must be unnamed expressions"), suggestion: None });
            }
            if !matches!(arg_types[0], ExprType::Unknown | ExprType::Null) {
                return Err(TypeError { message: format!("{name} expects a List first argument, but got {}", arg_types[0]), suggestion: None });
            }
            // Bound conversions, replacement casts and value checks remain execution-owned.
            Ok(ExprType::Unknown)
        }

        "LIST_JOIN" | "ARRAY_JOIN" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() < 2 || arg_types.len() > 3 {
                return Err(TypeError {
                    message: format!("{name} expects two or three arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            if !matches!(arg_types[0], ExprType::Unknown | ExprType::Null) {
                return Err(TypeError {
                    message: format!("{name} expects a List first argument, but got {}", arg_types[0]),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 1)?;
            // Element and replacement casts remain execution-owned.
            Ok(ExprType::String)
        }

        "CONSTANT_OR_NULL" => {
            if arg_types.len() < 2 {
                return Err(TypeError { message: "CONSTANT_OR_NULL expects at least two arguments".to_string(), suggestion: None });
            }
            Ok(arg_types[0].clone())
        }
        "ERROR" => {
            if arg_types.len() != 1 {
                return Err(TypeError { message: "ERROR expects exactly one argument".to_string(), suggestion: None });
            }
            Ok(ExprType::Null)
        }
        "EQUI_WIDTH_BINS" => {
            if arg_types.len() != 4 {
                return Err(TypeError { message: "EQUI_WIDTH_BINS expects exactly four arguments".to_string(), suggestion: None });
            }
            Ok(ExprType::Unknown)
        }
        "LIST_AGGR" | "LIST_AGGREGATE" | "ARRAY_AGGR" | "ARRAY_AGGREGATE" | "AGGREGATE" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Unknown)
        }
        "LIST_SORT" | "ARRAY_SORT" | "LIST_REVERSE_SORT" | "ARRAY_REVERSE_SORT" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            let reverse = name.contains("REVERSE");
            let max_arguments = if reverse { 2 } else { 3 };
            if arg_types.is_empty() || arg_types.len() > max_arguments {
                return Err(TypeError {
                    message: format!("{name} expects one to {max_arguments} arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            if !matches!(arg_types[0], ExprType::Unknown | ExprType::Null) {
                return Err(TypeError {
                    message: format!("{name} expects a List first argument, but got {}", arg_types[0]),
                    suggestion: None,
                });
            }
            let literal = |index: usize| match func.args.get(index) {
                Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(value)))) => Some(value.clone()),
                _ => None,
            };
            if reverse {
                if arg_types.len() == 2 && !matches!(literal(1), Some(Value::SingleQuotedString(_))) {
                    return Err(TypeError {
                        message: format!("{name} second argument must be 'NULLS FIRST' or 'NULLS LAST'"),
                        suggestion: None,
                    });
                }
            } else {
                if arg_types.len() >= 2 {
                    let valid_order = match literal(1) {
                        Some(Value::Boolean(_)) => true,
                        Some(Value::SingleQuotedString(text)) => matches!(
                            text.to_ascii_uppercase().as_str(),
                            "ASC" | "ASCENDING" | "DESC" | "DESCENDING" | "DEFAULT" | "ORDER_DEFAULT"
                        ),
                        _ => false,
                    };
                    if !valid_order {
                        return Err(TypeError {
                            message: format!("{name} second argument must be ASC, DESC, or a TRUE/FALSE literal"),
                            suggestion: None,
                        });
                    }
                }
                if arg_types.len() == 3 && !matches!(literal(2), Some(Value::SingleQuotedString(_))) {
                    return Err(TypeError {
                        message: format!("{name} third argument must be 'NULLS FIRST' or 'NULLS LAST'"),
                        suggestion: None,
                    });
                }
            }
            // Sorting preserves a list, which the model still classifies as Unknown.
            Ok(ExprType::Unknown)
        }

        "SPLIT" | "STRING_SPLIT" | "STR_SPLIT" | "REGEX_SPLIT" | "REGEXP_SPLIT" | "REGEX_EXTRACT_ALL" | "REGEXP_EXTRACT_ALL" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 2 {
                return Err(TypeError { message: format!("{name} expects exactly two arguments"), suggestion: None });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError { message: format!("{name} arguments must be unnamed expressions"), suggestion: None });
            }
            check_string_arg(&name, &arg_types, 0)?;
            check_string_arg(&name, &arg_types, 1)?;
            Ok(ExprType::Unknown)
        }

        "SPLIT_PART" | "REGEXP_SPLIT_PART" | "REGEX_SPLIT_PART" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: format!("{name} expects exactly three arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            check_string_arg(&name, &arg_types, 1)?;
            // Dynamic indices retain native Int64 casts and nonpositive/out-of-range NULLs.
            Ok(ExprType::String)
        }

        "REGEX_REPLACE" | "REGEXP_REPLACE" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if !matches!(arg_types.len(), 3 | 4) {
                return Err(TypeError {
                    message: format!("{name} expects three arguments and an optional flags string"),
                    suggestion: None,
                });
            }
            // A fourth argument is a flags literal ('g', 'gi', ...), checked by the translator.
            if arg_types.len() == 4
                && !matches!(
                    func.args.get(3),
                    Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(sqlparser::ast::Expr::Value(
                        sqlparser::ast::Value::SingleQuotedString(_)
                    ))))
                )
            {
                return Err(TypeError {
                    message: format!("{name} flags must be a string literal such as 'g' or 'gi'"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            // Pattern/replacement string coercions and regex validation remain execution-owned.
            Ok(ExprType::String)
        }

        "REGEX_EXTRACT" | "REGEXP_EXTRACT" | "REGEXP_SUBSTR" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            let valid_arity = if name == "REGEXP_SUBSTR" { arg_types.len() == 2 } else { (2..=3).contains(&arg_types.len()) };
            if !valid_arity {
                return Err(TypeError {
                    message: format!("{name} expects {}", if name == "REGEXP_SUBSTR" { "exactly two arguments" } else { "two or three arguments" }),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            if arg_types.len() == 3 {
                let group = match func.args.get(2) {
                    Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))) => crate::adapters::literal_signed_i64(expr).and_then(|value| usize::try_from(value).ok()),
                    _ => None,
                };
                if group.is_none() {
                    return Err(TypeError {
                        message: format!("{name} capture group must be a literal non-negative integer representable as usize"),
                        suggestion: None,
                    });
                }
            }
            // Native extraction converts primitive pattern values to text.
            Ok(ExprType::String)
        }

        "REGEX_COUNT" | "REGEXP_COUNT" | "REGEXP_INSTR" | "REGEX_MATCH" | "REGEXP_MATCH" | "REGEXP_MATCHES" | "REGEXP_LIKE" | "RLIKE" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            if matches!(name.as_str(), "REGEX_COUNT" | "REGEXP_COUNT") {
                check_string_arg(&name, &arg_types, 1)?;
                Ok(ExprType::Integer)
            } else if name == "REGEXP_INSTR" {
                // Native regex position search also converts primitive pattern values to text.
                Ok(ExprType::Integer)
            } else {
                // Native regex predicates convert primitive pattern values to text.
                Ok(ExprType::Boolean)
            }
        }

        // String → Integer
        "INSTR" | "STRPOS" | "LOCATE" | "CHARINDEX" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects two arguments"),
                    suggestion: None,
                });
            }
            let haystack_index = if matches!(name.as_str(), "INSTR" | "STRPOS") { 0 } else { 1 };
            check_string_arg(&name, &arg_types, haystack_index)?;
            Ok(ExprType::Integer)
        }
        "LENGTH" | "LEN" | "CHAR_LENGTH" | "CHARACTER_LENGTH"
        | "OCTET_LENGTH" | "BYTE_LENGTH" | "BIT_LENGTH" | "ASCII" | "UNICODE" | "MD5_NUMBER" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            check_string_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Integer)
        }

        // Math functions → Numeric
        "ABS" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: "ABS expects exactly one argument".to_string(),
                    suggestion: None,
                });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(first_numeric_type(&arg_types))
        }
        "FLOOR" | "CEIL" | "CEILING" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument, but got {}", arg_types.len()),
                    suggestion: None,
                });
            }
            Ok(first_numeric_type(&arg_types))
        }
        "ROUND" | "TRUNC" | "TRUNCATE" => {
            if !(1..=2).contains(&arg_types.len()) {
                return Err(TypeError {
                    message: format!("{name} expects one or two arguments"),
                    suggestion: None,
                });
            }
            if func.args.iter().any(|arg| !matches!(arg, sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(_)))) {
                return Err(TypeError {
                    message: format!("{name} arguments must be unnamed expressions"),
                    suggestion: None,
                });
            }
            let precision = match func.args.get(1) {
                Some(sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(expr))) => crate::adapters::eval_round_precision(expr)
                    .or_else(|| crate::adapters::eval_negative_round_places(expr).map(|_| 0)),
                None => Some(0),
                _ => None,
            };
            if precision.is_none() {
                return Err(TypeError {
                    message: format!("{name} precision must be a literal integer between -18 and 15"),
                    suggestion: None,
                });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(first_numeric_type(&arg_types))
        }
        "SIGN" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: "SIGN expects exactly one argument".to_string(),
                    suggestion: None,
                });
            }
            Ok(ExprType::Integer)
        }
        "EXP" | "PI" => {
            let expected = if name == "EXP" { 1 } else { 0 };
            if arg_types.len() != expected {
                return Err(TypeError {
                    message: format!("{name}: expected argument count {expected}"),
                    suggestion: None,
                });
            }
            if name == "EXP" {
                check_numeric_arg(&name, &arg_types, 0)?;
            }
            Ok(ExprType::Float)
        }
        "ATAN2" | "FMOD" | "NEXTAFTER" => Ok(ExprType::Float),
        "GCD" | "LCM" | "GREATEST_COMMON_DIVISOR" | "LEAST_COMMON_MULTIPLE" | "FACTORIAL" | "BIT_COUNT" | "HASH" | "XOR" | "ERA" | "PARSE_FORMATTED_BYTES" | "ARRAY_UNIQUE" | "LIST_INDEXOF" | "ARRAY_INDEXOF" | "WIDTH_BUCKET" => {
            Ok(ExprType::Integer)
        }
        "DIVIDE" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: "DIVIDE expects exactly two arguments".to_string(),
                    suggestion: None,
                });
            }
            Ok(if arg_types.iter().all(|argument| matches!(argument, ExprType::Integer)) {
                ExprType::Integer
            } else {
                ExprType::Float
            })
        }
        "GAMMA" | "LGAMMA" | "ROUND_EVEN" => Ok(ExprType::Float),
        "ISNAN" | "ISINF" | "ISFINITE" | "SIGNBIT" => Ok(ExprType::Boolean),
        "SQRT" | "CBRT" | "DEGREES" | "RADIANS" | "SIN" | "COS" | "TAN"
        | "ASIN" | "ACOS" | "ATAN" | "SINH" | "COSH" | "TANH" | "ASINH" | "ACOSH" | "ATANH" | "EVEN" | "COT"
        | "SEC" | "CSC" | "POWER" | "POW" => {
            let expected = if matches!(name.as_str(), "POWER" | "POW") { 2 } else { 1 };
            if arg_types.len() != expected {
                return Err(TypeError {
                    message: format!("{name}: expected argument count {expected}"),
                    suggestion: None,
                });
            }
            // Native lowering converts every primitive operand to Float64.
            Ok(ExprType::Float)
        }
        "LOG" | "LN" | "LOG10" | "LOG2" => {
            if arg_types.len() != 1 && !(name == "LOG" && arg_types.len() == 2) {
                let expected = if name == "LOG" { "1 or 2" } else { "1" };
                return Err(TypeError {
                    message: format!("{name}: expected argument count {expected}"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Float)
        }

        // Row-wise window results.
        "NTILE" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: "NTILE expects exactly one argument".to_string(),
                    suggestion: None,
                });
            }
            let buckets = match func.args.first() {
                Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))) => crate::adapters::literal_signed_i64(expr),
                _ => None,
            };
            if buckets.is_none_or(|value| value <= 0) {
                return Err(TypeError {
                    message: "NTILE bucket count must be a positive signed 64-bit integer literal".to_string(),
                    suggestion: None,
                });
            }
            Ok(ExprType::Integer)
        }
        "ROW_NUMBER" | "RANK" | "DENSE_RANK" | "PERCENT_RANK" | "CUME_DIST" => {
            if !arg_types.is_empty() {
                return Err(TypeError {
                    message: format!("{name} expects no arguments"),
                    suggestion: None,
                });
            }
            Ok(if matches!(name.as_str(), "PERCENT_RANK" | "CUME_DIST") {
                ExprType::Float
            } else {
                ExprType::Integer
            })
        }

        // Aggregate functions
        "COUNT" | "COUNT_BIG" | "COUNT_DISTINCT" | "APPROX_COUNT_DISTINCT" => {
            use sqlparser::ast::{FunctionArg, FunctionArgExpr};
            let ordinary = matches!(name.as_str(), "COUNT" | "COUNT_BIG");
            if arg_types.is_empty() || (ordinary && !func.distinct && arg_types.len() != 1) {
                let expected = if ordinary && !func.distinct { "exactly one argument" } else { "at least one argument" };
                return Err(TypeError {
                    message: format!("{name} expects {expected}"),
                    suggestion: None,
                });
            }
            for arg in &func.args {
                match arg {
                    FunctionArg::Unnamed(FunctionArgExpr::Expr(_)) => {},
                    FunctionArg::Unnamed(FunctionArgExpr::Wildcard)
                        if ordinary && !func.distinct && arg_types.len() == 1 => {},
                    _ => return Err(TypeError {
                        message: format!("{name} requires positional expressions; only ordinary COUNT(*) and COUNT_BIG(*) accept a wildcard"),
                        suggestion: None,
                    }),
                }
            }
            Ok(ExprType::Integer)
        }
        "CORR" | "COVAR" | "COVAR_POP" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Float)
        }
        "COUNT_STAR" => {
            if !arg_types.is_empty() {
                return Err(TypeError {
                    message: format!("{name} expects no arguments"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Integer)
        }
        "COUNT_NULL" | "NULL_RATE" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            Ok(if name == "COUNT_NULL" { ExprType::Integer } else { ExprType::Float })
        }
        "BOOL_AND" | "EVERY" | "BOOL_OR" | "COUNT_IF" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            let operand = &arg_types[0];
            if !is_boolean_cast_compatible(operand) {
                return Err(TypeError {
                    message: format!("{name} expects a Boolean-compatible argument, but got {operand}"),
                    suggestion: None,
                });
            }
            Ok(if name == "COUNT_IF" { ExprType::Integer } else { ExprType::Boolean })
        }
        "SUM" | "AVG" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(if name == "SUM" { first_numeric_type(&arg_types) } else { ExprType::Float })
        }
        "MAX_BY" | "MIN_BY" | "ARG_MAX" | "ARG_MIN" | "ARG_MAX_NULL" | "ARG_MIN_NULL" | "ARG_MAX_NULLS_LAST" | "ARG_MIN_NULLS_LAST" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects a value and an ordering key"),
                    suggestion: None,
                });
            }
            Ok(arg_types[0].clone())
        }
        "MIN" | "MAX" | "MODE" | "ANY_VALUE" | "FIRST" | "LAST" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            Ok(arg_types[0].clone())
        }
        "REGR_SLOPE" | "REGR_INTERCEPT" | "REGR_COUNT" | "REGR_R2" | "REGR_AVGX" | "REGR_AVGY" | "REGR_SXX" | "REGR_SYY" | "REGR_SXY" => {
            if arg_types.len() != 2 {
                return Err(TypeError { message: format!("{name} expects exactly two arguments (y, x)"), suggestion: None });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            check_numeric_arg(&name, &arg_types, 1)?;
            Ok(if name == "REGR_COUNT" { ExprType::Integer } else { ExprType::Float })
        }
        "ENTROPY" => {
            if arg_types.len() != 1 {
                return Err(TypeError { message: "ENTROPY expects exactly one argument".to_string(), suggestion: None });
            }
            Ok(ExprType::Float)
        }
        "BIT_AND" | "BIT_OR" | "BIT_XOR" => {
            if arg_types.len() != 1 {
                return Err(TypeError { message: format!("{name} expects exactly one argument"), suggestion: None });
            }
            if !matches!(arg_types[0], ExprType::Integer | ExprType::Null | ExprType::Unknown) {
                return Err(TypeError { message: format!("{name} requires an integer argument"), suggestion: None });
            }
            Ok(ExprType::Integer)
        }
        "STDDEV" | "STDDEV_SAMP" | "STDDEV_POP" | "VARIANCE" | "VAR_SAMP"
        | "VAR_POP" | "SEM" | "MAD" | "FSUM" | "FAVG" | "MEDIAN" | "PRODUCT" | "SKEWNESS" | "KURTOSIS" | "KURTOSIS_POP" | "QUANTILE" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }
        "PERCENTILE_DISC" => {
            if !(2..=3).contains(&arg_types.len()) {
                return Err(TypeError {
                    message: format!("{name} expects a value and a fraction"),
                    suggestion: None,
                });
            }
            Ok(arg_types[0].clone())
        }
        "PERCENTILE" | "PERCENTILE_CONT" | "QUARTILE" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: format!("{name} expects exactly two arguments"),
                    suggestion: None,
                });
            }
            check_numeric_arg(&name, &arg_types, 0)?;
            Ok(ExprType::Float)
        }
        "STRING_AGG" | "GROUP_CONCAT" | "LISTAGG" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            let minimum = if name == "STRING_AGG" { 2 } else { 1 };
            if !(minimum..=2).contains(&arg_types.len()) {
                let expected = if minimum == 2 { "exactly two arguments" } else { "one or two arguments" };
                return Err(TypeError {
                    message: format!("{name} expects {expected}"),
                    suggestion: None,
                });
            }
            if arg_types.len() == 2 && !matches!(func.args.get(1), Some(FunctionArg::Unnamed(
                FunctionArgExpr::Expr(Expr::Value(Value::SingleQuotedString(_) | Value::Null))
            ))) {
                return Err(TypeError {
                    message: format!("{name} expects a string literal or NULL separator"),
                    suggestion: None,
                });
            }
            Ok(ExprType::String)
        }

        // Conditional
        "NVL2" => {
            if arg_types.len() != 3 {
                return Err(TypeError { message: "NVL2 expects exactly three arguments".to_string(), suggestion: None });
            }
            Ok(if arg_types[1] == ExprType::Null { arg_types[2].clone() } else { arg_types[1].clone() })
        }
        "COALESCE" | "IFNULL" | "NVL" => {
            if arg_types.is_empty() || (name != "COALESCE" && arg_types.len() != 2) {
                let expected = if name == "COALESCE" { "at least one argument" } else { "exactly two arguments" };
                return Err(TypeError {
                    message: format!("{name} expects {expected}"),
                    suggestion: None,
                });
            }
            let mut result = arg_types[0].clone();
            for t in &arg_types[1..] {
                result = unify_types(&result, t)?;
            }
            Ok(result)
        }
        "NULLIF" => {
            if arg_types.len() != 2 {
                return Err(TypeError {
                    message: "NULLIF expects exactly two arguments".to_string(),
                    suggestion: None,
                });
            }
            let left = &arg_types[0];
            let right = &arg_types[1];
            if !left.is_compatible_with(right) {
                return Err(TypeError {
                    message: format!("NULLIF operands are not comparable: {left} vs {right}"),
                    suggestion: None,
                });
            }
            // The comparison may coerce its operands; the result still uses the left value.
            Ok(left.clone())
        }
        "IF" | "IFF" | "IIF" => {
            if arg_types.len() != 3 {
                return Err(TypeError {
                    message: format!("{name} expects exactly three arguments"),
                    suggestion: None,
                });
            }
            let condition = &arg_types[0];
            if !is_boolean_cast_compatible(condition) {
                return Err(TypeError {
                    message: format!("{name} requires a Boolean-compatible condition, but got {condition}"),
                    suggestion: None,
                });
            }
            unify_types(&arg_types[1], &arg_types[2])
        }

        // Value-format and NULL checks → Boolean, whatever the argument type
        "IS_DATE" | "IS_DATETIME" | "IS_BOOLEAN" | "IS_NUMERIC" | "IS_EMAIL"
        | "IS_PHONE" | "IS_URL" | "IS_UUID" | "IS_ALPHA" | "IS_ALPHANUMERIC"
        | "IS_NULL" | "IS_NOT_NULL" => {
            if arg_types.len() != 1 {
                return Err(TypeError {
                    message: format!("{name} expects exactly one argument"),
                    suggestion: None,
                });
            }
            Ok(ExprType::Boolean)
        }

        // Date functions
        "NOW" | "CURRENT_DATE" | "TODAY" => {
            if !arg_types.is_empty() {
                return Err(TypeError {
                    message: format!("{name} expects no arguments"),
                    suggestion: None,
                });
            }
            Ok(if name == "NOW" { ExprType::DateTime } else { ExprType::Date })
        }
        "CURRENT_TIMESTAMP" | "LOCALTIMESTAMP" => {
            use sqlparser::ast::{Expr, FunctionArg, FunctionArgExpr, Value};
            if func.args.len() > 1 {
                return Err(TypeError {
                    message: format!("{name} expects at most one precision argument"),
                    suggestion: None,
                });
            }
            let valid_precision = match func.args.first() {
                None => true,
                Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Value(Value::Number(text, _))))) => {
                    text.parse::<u32>().is_ok_and(|precision| precision <= 9)
                }
                _ => false,
            };
            if !valid_precision {
                return Err(TypeError {
                    message: format!("{name} precision must be a literal integer between 0 and 9"),
                    suggestion: None,
                });
            }
            Ok(ExprType::DateTime)
        }

        // Unknown function: return Unknown to avoid false positives
        _ => Ok(ExprType::Unknown),
    }
}

fn check_function_args(
    func: &sqlparser::ast::Function,
    schema: &Schema,
    depth: u32,
) -> Result<Vec<ExprType>, TypeError> {
    debug_assert!(depth <= MAX_DEPTH.saturating_add(1));
    debug_assert!(!func.name.to_string().is_empty());

    let mut types = Vec::with_capacity(func.args.len());
    for arg in &func.args {
        match arg {
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Expr(e)) => {
                types.push(check_with_depth(e, schema, depth)?);
            }
            sqlparser::ast::FunctionArg::Named {
                arg: sqlparser::ast::FunctionArgExpr::Expr(e),
                ..
            } => {
                types.push(check_with_depth(e, schema, depth)?);
            }
            sqlparser::ast::FunctionArg::Unnamed(sqlparser::ast::FunctionArgExpr::Wildcard) => {
                types.push(ExprType::Unknown);
            }
            _ => {
                types.push(ExprType::Unknown);
            }
        }
    }
    Ok(types)
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Check that function arg at `idx` is a string type.
fn check_string_arg(func_name: &str, args: &[ExprType], idx: usize) -> Result<(), TypeError> {
    if let Some(t) = args.get(idx) {
        if *t != ExprType::Unknown && *t != ExprType::Null && *t != ExprType::String {
            return Err(TypeError {
                message: format!("{func_name} expects a String argument, but got {t}"),
                suggestion: suggest_cast(t, "String"),
            });
        }
    }
    Ok(())
}

fn is_boolean_cast_compatible(value: &ExprType) -> bool {
    matches!(value, ExprType::Boolean | ExprType::Integer | ExprType::Float | ExprType::Null | ExprType::Unknown)
}

/// Check that function arg at `idx` is a numeric type.
fn check_numeric_arg(func_name: &str, args: &[ExprType], idx: usize) -> Result<(), TypeError> {
    if let Some(t) = args.get(idx) {
        if *t != ExprType::Unknown && *t != ExprType::Null && !t.is_numeric() {
            return Err(TypeError {
                message: format!("{func_name} expects a numeric argument, but got {t}"),
                suggestion: suggest_cast(t, "numeric"),
            });
        }
    }
    Ok(())
}

fn check_substring_bound(name: &str, bound: &ExprType, length: bool) -> Result<(), TypeError> {
    let allowed = match bound {
        ExprType::Integer | ExprType::Float | ExprType::Null | ExprType::Unknown => true,
        ExprType::Boolean => !length,
        ExprType::Date | ExprType::DateTime => length,
        ExprType::String => false,
    };
    if !allowed {
        let role = if length { "length" } else { "start" };
        return Err(TypeError {
            message: format!("{name} does not support {bound} as its {role} argument"),
            suggestion: None,
        });
    }
    Ok(())
}

/// Unify types for conditional result branches.
fn unify_types(a: &ExprType, b: &ExprType) -> Result<ExprType, TypeError> {
    debug_assert!(a.is_compatible_with(a));
    debug_assert!(b.is_compatible_with(b));

    if *a == ExprType::Unknown || *b == ExprType::Unknown {
        // Return the known one if possible
        return Ok(if *a == ExprType::Unknown {
            b.clone()
        } else {
            a.clone()
        });
    }
    if *a == ExprType::Null {
        return Ok(b.clone());
    }
    if *b == ExprType::Null {
        return Ok(a.clone());
    }
    if a == b {
        return Ok(a.clone());
    }
    if a.is_numeric() && b.is_numeric() {
        return Ok(promote_numeric(a, b));
    }
    if a.is_temporal() && b.is_temporal() {
        return Ok(ExprType::DateTime); // widen to DateTime
    }
    Err(TypeError {
        message: format!("Incompatible conditional result types: {a} vs {b}"),
        suggestion: None,
    })
}

/// Numeric promotion: if either side is Float, result is Float.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "derived enum equality is not const on the pinned toolchain"
    )
)]
fn promote_numeric(a: &ExprType, b: &ExprType) -> ExprType {
    if *a == ExprType::Float || *b == ExprType::Float {
        ExprType::Float
    } else {
        ExprType::Integer
    }
}

/// Return the first numeric type from args, defaulting to Float.
fn first_numeric_type(args: &[ExprType]) -> ExprType {
    args.first()
        .filter(|t| t.is_numeric())
        .cloned()
        .unwrap_or(ExprType::Float)
}

/// Human-readable name for an expression (for error messages).
fn expr_display_name(expr: &sqlparser::ast::Expr) -> std::string::String {
    match expr {
        sqlparser::ast::Expr::Identifier(ident) => ident.value.clone(),
        sqlparser::ast::Expr::CompoundIdentifier(parts) => parts
            .iter()
            .map(|p| p.value.as_str())
            .collect::<Vec<_>>()
            .join("."),
        _ => format!("{expr}"),
    }
}

/// Suggest a cast function based on source type and target category.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "cast suggestions allocate owned strings through non-const APIs"
    )
)]
fn suggest_cast(source: &ExprType, target: &str) -> Option<std::string::String> {
    match (source, target) {
        (ExprType::String, "numeric") => {
            Some("Use CAST(column AS INT) or CAST(column AS FLOAT) to convert".to_string())
        }
        (ExprType::Integer | ExprType::Float, "String") => {
            Some("Use CAST(column AS STRING) to convert".to_string())
        }
        (ExprType::Boolean, "numeric") => Some("Use CAST(column AS INT) to convert".to_string()),
        _ => None,
    }
}
