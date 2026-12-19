trait ValidationFunctionEvaluation {
    fn evaluate_function(
        func: &sqlparser::ast::Function,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue>;
}

impl ValidationFunctionEvaluation for ValidationEvaluator {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new domain value variants must fail compilation until each validation function classifies them"
        )
    )]
    fn evaluate_function(
        func: &sqlparser::ast::Function,
        row_data: &HashMap<String, AdapterValue>,
        context: Option<&ValidationContext>,
        depth: u32,
    ) -> Result<AdapterValue> {
        debug_assert!(!func.name.0.is_empty(), "function name should not be empty");
        if let Some(rewritten) = crate::function_rewrites::rewrite_function(func)? {
            return Self::evaluate_with_context_at_depth(&rewritten, row_data, context, depth);
        }
        debug_assert!(
            func.args.len() <= 50,
            "function should not have excessive arguments"
        );

        let func_name = func.name.to_string().to_uppercase();
        let func_name = match func_name.as_str() {
            "BYTE_LENGTH" => "OCTET_LENGTH",
            "CHARACTER_LENGTH" => "LENGTH",
            "CEILING" => "CEIL",
            "GREATEST_COMMON_DIVISOR" => "GCD",
            "LEAST_COMMON_MULTIPLE" => "LCM",
            "ISOWEEK" => "WEEK",
            "APPLY" => "LIST_TRANSFORM",
            "FILTER" => "LIST_FILTER",
            "REDUCE" => "LIST_REDUCE",
            _ => func_name.as_str(),
        }
        .to_string();

        if Self::is_aggregate_function(&func_name) && func.over.is_none() {
            let key = ValidationContext::aggregate_key(func);
            match context {
                Some(ctx) => ctx.get_aggregate(&key).cloned().ok_or_else(|| {
                    ExpressionError::FeatureNotSupported(format!(
                        "Aggregate '{key}' not found in validation context. \
                         Pre-compute aggregates using ValidationContext::set_aggregate()"
                    ))
                }),
                None => Err(ExpressionError::FeatureNotSupported(format!(
                    "Aggregate expressions require a ValidationContext. \
                     Use evaluate_with_context() with pre-computed aggregate for '{key}'"
                ))),
            }
        } else if func.over.is_some() {
            let key = ValidationContext::window_key(func);
            match context {
                Some(ctx) => {
                    let row_index = ctx.current_row();
                    ctx.get_window_value(&key, row_index).cloned().ok_or_else(|| {
                        ExpressionError::FeatureNotSupported(format!(
                            "Window function '{key}' value not found for row {row_index} in context. \
                             Pre-compute window values using ValidationContext::set_window_value()"
                        ))
                    })
                }
                None => Err(ExpressionError::FeatureNotSupported(format!(
                    "Window functions require a ValidationContext. \
                     Use evaluate_with_context() with pre-computed window values for '{key}'"
                ))),
            }
        } else {
            match func_name.as_str() {
                "SPLIT" | "STRING_SPLIT" | "STR_SPLIT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let delimiter = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match text {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => {
                            return match delimiter {
                                AdapterValue::String(_) | AdapterValue::Null => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(
                                    "SPLIT delimiter must be text or NULL".to_string(),
                                )),
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SPLIT source must be text or NULL".to_string(),
                            ))
                        }
                    };
                    let parts = match delimiter {
                        AdapterValue::Null => vec![AdapterValue::String(text)],
                        AdapterValue::String(delimiter) if delimiter.is_empty() => {
                            if text.is_empty() {
                                vec![AdapterValue::String(String::new())]
                            } else {
                                text.chars()
                                    .map(|character| AdapterValue::String(character.to_string()))
                                    .collect()
                            }
                        }
                        AdapterValue::String(delimiter) => text
                            .split(&delimiter)
                            .map(|part| AdapterValue::String(part.to_string()))
                            .collect(),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SPLIT delimiter must be text or NULL".to_string(),
                            ));
                        }
                    };
                    Ok(AdapterValue::List(parts))
                }

                "ARRAY_CROSS_PRODUCT" | "LIST_CROSS_PRODUCT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::List(left), AdapterValue::List(right)) = (left, right)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    let left = left
                        .iter()
                        .map(|value| list_metric_number(value, "left"))
                        .collect::<Result<Vec<_>>>()?;
                    let right = right
                        .iter()
                        .map(|value| list_metric_number(value, "right"))
                        .collect::<Result<Vec<_>>>()?;
                    if left.len() != 3 || right.len() != 3 {
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name}: both lists must have length 3, got '{}' and '{}'",
                            left.len(),
                            right.len()
                        )));
                    }
                    Ok(AdapterValue::List(vec![
                        AdapterValue::Float(left[1] * right[2] - left[2] * right[1]),
                        AdapterValue::Float(left[2] * right[0] - left[0] * right[2]),
                        AdapterValue::Float(left[0] * right[1] - left[1] * right[0]),
                    ]))
                }

                "LIST_DOT_PRODUCT"
                | "ARRAY_DOT_PRODUCT"
                | "LIST_INNER_PRODUCT"
                | "ARRAY_INNER_PRODUCT"
                | "LIST_NEGATIVE_DOT_PRODUCT"
                | "ARRAY_NEGATIVE_DOT_PRODUCT"
                | "LIST_NEGATIVE_INNER_PRODUCT"
                | "ARRAY_NEGATIVE_INNER_PRODUCT"
                | "LIST_DISTANCE"
                | "ARRAY_DISTANCE"
                | "LIST_COSINE_SIMILARITY"
                | "ARRAY_COSINE_SIMILARITY"
                | "LIST_COSINE_DISTANCE"
                | "ARRAY_COSINE_DISTANCE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (left, right) = match (left, right) {
                        (AdapterValue::List(left), AdapterValue::List(right)) => (left, right),
                        (AdapterValue::Null, _) | (_, AdapterValue::Null) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires list arguments"
                            )))
                        }
                    };
                    let left = left
                        .iter()
                        .map(|value| list_metric_number(value, "left"))
                        .collect::<Result<Vec<_>>>()?;
                    let right = right
                        .iter()
                        .map(|value| list_metric_number(value, "right"))
                        .collect::<Result<Vec<_>>>()?;
                    if left.len() != right.len() {
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name}: list dimensions must be equal, got left length '{}' and right length '{}'",
                            left.len(),
                            right.len()
                        )));
                    }
                    let dot = || {
                        left.iter()
                            .zip(&right)
                            .map(|(left, right)| left * right)
                            .sum::<f64>()
                    };
                    let value = match func_name.as_str() {
                        "LIST_DOT_PRODUCT"
                        | "ARRAY_DOT_PRODUCT"
                        | "LIST_INNER_PRODUCT"
                        | "ARRAY_INNER_PRODUCT" => dot(),
                        "LIST_NEGATIVE_DOT_PRODUCT"
                        | "ARRAY_NEGATIVE_DOT_PRODUCT"
                        | "LIST_NEGATIVE_INNER_PRODUCT"
                        | "ARRAY_NEGATIVE_INNER_PRODUCT" => -dot(),
                        "LIST_DISTANCE" | "ARRAY_DISTANCE" => left
                            .iter()
                            .zip(&right)
                            .map(|(left, right)| (left - right).powi(2))
                            .sum::<f64>()
                            .sqrt(),
                        _ => {
                            let left_norm = left.iter().map(|value| value * value).sum::<f64>();
                            let right_norm = right.iter().map(|value| value * value).sum::<f64>();
                            let similarity = if left_norm == 0.0 || right_norm == 0.0 {
                                -1.0
                            } else {
                                dot() / (left_norm * right_norm).sqrt()
                            };
                            if matches!(
                                func_name.as_str(),
                                "LIST_COSINE_DISTANCE" | "ARRAY_COSINE_DISTANCE"
                            ) {
                                1.0 - similarity
                            } else {
                                similarity
                            }
                        }
                    };
                    Ok(AdapterValue::Float(if value == 0.0 { 0.0 } else { value }))
                }

                "FLATTEN" | "ARRAY_FLATTEN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list of lists"
                            )))
                        }
                    };
                    let skip_null_sublists = func_name == "FLATTEN";
                    let mut output = Vec::new();
                    for value in values {
                        match value {
                            AdapterValue::List(inner) if output.is_empty() => output = inner,
                            AdapterValue::List(inner) => output.extend(inner),
                            AdapterValue::Null if skip_null_sublists => {}
                            AdapterValue::Null => output.push(AdapterValue::Null),
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires a list of lists"
                                )));
                            }
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_EXTRACT" | "LIST_ELEMENT" | "ARRAY_EXTRACT" | "LIST_GET" | "ARRAY_GET" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let index = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list"
                            )))
                        }
                    };
                    let index = match index {
                        AdapterValue::Integer(index) => Some(index),
                        AdapterValue::String(index) => index.parse::<i64>().ok(),
                        AdapterValue::Null => None,
                        value @ (AdapterValue::Float(_)
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)) => {
                            match cast_adapter_value(
                                value,
                                &sqlparser::ast::DataType::BigInt(None),
                            )? {
                                AdapterValue::Integer(index) => Some(index),
                                _ => None,
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "list index must be an integer".to_string(),
                            ));
                        }
                    };
                    let Some(index) = index
                        .and_then(|index| usize::try_from(index).ok())
                        .filter(|index| *index > 0)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    Ok(values
                        .into_iter()
                        .nth(index - 1)
                        .unwrap_or(AdapterValue::Null))
                }

                "ARRAY_POP_BACK" | "ARRAY_POP_FRONT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list"
                            )))
                        }
                    };
                    if func_name == "ARRAY_POP_BACK" {
                        values.pop();
                    } else if !values.is_empty() {
                        values.remove(0);
                    }
                    Ok(AdapterValue::List(values))
                }

                "ARRAY_INSERT" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let position = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let position = match &position {
                        AdapterValue::Integer(position) => Some(*position),
                        AdapterValue::Float(position) if position.is_finite() => {
                            Some(*position as i64)
                        }
                        AdapterValue::String(position) => position.trim().parse::<i64>().ok(),
                        AdapterValue::Null => None,
                        AdapterValue::Float(_) => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "ARRAY_INSERT position must be an integer".to_string(),
                            ));
                        }
                    };
                    let (mut values, position) = match (values, position) {
                        (AdapterValue::List(values), Some(position)) => (values, position),
                        (AdapterValue::Null, _) | (_, None) => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "ARRAY_INSERT requires a list".to_string(),
                            ))
                        }
                    };
                    let position = usize::try_from(position)
                        .ok()
                        .filter(|position| *position > 0)
                        .ok_or_else(|| {
                            ExpressionError::UnsupportedOperation(
                                "ARRAY_INSERT position must be a positive 1-based index"
                                    .to_string(),
                            )
                        })?;
                    let needs_text_coercion = matches!(&value, AdapterValue::String(_));
                    let all_integer = needs_text_coercion
                        && values
                            .iter()
                            .any(|value| matches!(value, AdapterValue::Integer(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Integer(_) | AdapterValue::Null)
                        });
                    let all_float = needs_text_coercion
                        && !all_integer
                        && values
                            .iter()
                            .any(|value| matches!(value, AdapterValue::Float(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Float(_) | AdapterValue::Null)
                        });
                    let value = match value {
                        AdapterValue::String(text) if all_integer => text
                            .trim()
                            .parse::<i64>()
                            .map_or(AdapterValue::String(text), AdapterValue::Integer),
                        AdapterValue::String(text) if all_float => text
                            .trim()
                            .parse::<f64>()
                            .map_or(AdapterValue::String(text), AdapterValue::Float),
                        other => other,
                    };
                    let has_float = matches!(&value, AdapterValue::Float(_))
                        || values
                            .iter()
                            .any(|value| matches!(value, AdapterValue::Float(_)));
                    let index = (position - 1).min(values.len());
                    values.insert(index, value);
                    if has_float {
                        for value in &mut values {
                            if let AdapterValue::Integer(number) = value {
                                *value = AdapterValue::Float(*number as f64);
                            }
                        }
                    }
                    Ok(AdapterValue::List(values))
                }

                "ARRAY_REMOVE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let needle = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "ARRAY_REMOVE requires a list".to_string(),
                            ))
                        }
                    };
                    if needle == AdapterValue::Null {
                        return Ok(AdapterValue::List(values));
                    }
                    let mut retained = 0;
                    for index in 0..values.len() {
                        let value = &values[index];
                        let equal = match (value, &needle) {
                            (AdapterValue::Float(left), AdapterValue::Float(right))
                                if left.is_nan() && right.is_nan() =>
                            {
                                true
                            }
                            _ => ValidationEvaluator::values_equal(value, &needle)?,
                        };
                        if !equal {
                            if retained != index {
                                values.swap(retained, index);
                            }
                            retained += 1;
                        }
                    }
                    values.truncate(retained);
                    Ok(AdapterValue::List(values))
                }

                "REGEXP_INSTR" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match (text, pattern) {
                        (AdapterValue::Null, _) | (_, AdapterValue::Null) => Ok(AdapterValue::Null),
                        (AdapterValue::String(text), AdapterValue::String(pattern)) => {
                            let regex = cache::cached_regex(&pattern).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "invalid REGEXP_INSTR pattern: {error}"
                                ))
                            })?;
                            Ok(AdapterValue::Integer(match regex.find(&text) {
                                Some(found) => text[..found.start()].chars().count() as i64 + 1,
                                None => 0,
                            }))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "REGEXP_INSTR requires text arguments".to_string(),
                        )),
                    }
                }

                "REGEXP_SPLIT_PART" | "REGEX_SPLIT_PART" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let field = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match text {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => {
                            return match pattern {
                                AdapterValue::String(_) | AdapterValue::Null => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} pattern must be text or NULL"
                                ))),
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} source must be text or NULL"
                            )))
                        }
                    };
                    let regex = match pattern {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(pattern) if pattern.is_empty() => None,
                        AdapterValue::String(pattern) => {
                            Some(cache::cached_regex(&pattern).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "invalid REGEXP_SPLIT_PART pattern: {error}"
                                ))
                            })?)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "REGEXP_SPLIT_PART pattern must be text or NULL".to_string(),
                            ));
                        }
                    };
                    let field = match field {
                        AdapterValue::Integer(field) => Some(field),
                        AdapterValue::String(field) => field.parse::<i64>().ok(),
                        AdapterValue::Null => None,
                        value @ (AdapterValue::Float(_)
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)) => {
                            match cast_adapter_value(
                                value,
                                &sqlparser::ast::DataType::BigInt(None),
                            )? {
                                AdapterValue::Integer(field) => Some(field),
                                _ => None,
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "REGEXP_SPLIT_PART field must be an integer".to_string(),
                            ));
                        }
                    };
                    let Some(field) = field.filter(|field| *field != 0) else {
                        return Ok(AdapterValue::Null);
                    };
                    let part = if let Some(regex) = regex {
                        if field == -1 {
                            return Ok(regex
                                .split(&text)
                                .last()
                                .map_or(AdapterValue::Null, |part| {
                                    AdapterValue::String(part.to_string())
                                }));
                        }
                        let position = if field > 0 {
                            usize::try_from(field - 1).ok()
                        } else {
                            usize::try_from(field.unsigned_abs())
                                .ok()
                                .and_then(|offset| regex.split(&text).count().checked_sub(offset))
                        };
                        position
                            .and_then(|position| regex.split(&text).nth(position))
                            .map(str::to_string)
                    } else if field > 0 {
                        usize::try_from(field - 1)
                            .ok()
                            .and_then(|position| text.chars().nth(position))
                            .map(|character| character.to_string())
                    } else {
                        usize::try_from(field.unsigned_abs() - 1)
                            .ok()
                            .and_then(|position| text.chars().rev().nth(position))
                            .map(|character| character.to_string())
                    };
                    Ok(part.map_or(AdapterValue::Null, AdapterValue::String))
                }

                "REGEXP_COUNT" | "REGEX_COUNT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match text {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => {
                            return match pattern {
                                AdapterValue::String(_) | AdapterValue::Null => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} pattern must be text or NULL"
                                ))),
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} source must be text or NULL"
                            )))
                        }
                    };
                    let count = match pattern {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(pattern) if pattern.is_empty() => {
                            text.chars().count() + 1
                        }
                        AdapterValue::String(pattern) => {
                            let regex = cache::cached_regex(&pattern).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "invalid REGEXP_COUNT pattern: {error}"
                                ))
                            })?;
                            regex.find_iter(&text).count()
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "REGEXP_COUNT pattern must be text or NULL".to_string(),
                            ));
                        }
                    };
                    Ok(AdapterValue::Integer(
                        i64::try_from(count).unwrap_or(i64::MAX),
                    ))
                }

                "REGEXP_EXTRACT_ALL" | "REGEX_EXTRACT_ALL" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match text {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => {
                            return match pattern {
                                AdapterValue::String(_) | AdapterValue::Null => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} pattern must be text or NULL"
                                ))),
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} source must be text or NULL"
                            )))
                        }
                    };
                    let parts = match pattern {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(pattern) if pattern.is_empty() => {
                            vec![AdapterValue::String(String::new()); text.chars().count() + 1]
                        }
                        AdapterValue::String(pattern) => {
                            let regex = cache::cached_regex(&pattern).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "invalid REGEXP_EXTRACT_ALL pattern: {error}"
                                ))
                            })?;
                            regex
                                .find_iter(&text)
                                .map(|part| AdapterValue::String(part.as_str().to_string()))
                                .collect()
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "REGEXP_EXTRACT_ALL pattern must be text or NULL".to_string(),
                            ));
                        }
                    };
                    Ok(AdapterValue::List(parts))
                }

                "REGEXP_SPLIT" | "REGEX_SPLIT" | "STR_SPLIT_REGEX" | "REGEXP_SPLIT_TO_ARRAY" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match text {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => {
                            return match pattern {
                                AdapterValue::String(_) | AdapterValue::Null => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} pattern must be text or NULL"
                                ))),
                            }
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} source must be text or NULL"
                            )))
                        }
                    };
                    let parts = match pattern {
                        AdapterValue::Null => vec![AdapterValue::String(text)],
                        AdapterValue::String(pattern) if pattern.is_empty() => {
                            if text.is_empty() {
                                vec![AdapterValue::String(String::new())]
                            } else {
                                text.chars()
                                    .map(|character| AdapterValue::String(character.to_string()))
                                    .collect()
                            }
                        }
                        AdapterValue::String(pattern) => {
                            let regex = cache::cached_regex(&pattern).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "invalid REGEXP_SPLIT pattern: {error}"
                                ))
                            })?;
                            regex
                                .split(&text)
                                .map(|part| AdapterValue::String(part.to_string()))
                                .collect()
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "REGEXP_SPLIT pattern must be text or NULL".to_string(),
                            ));
                        }
                    };
                    Ok(AdapterValue::List(parts))
                }

                "LIST_CONTAINS" | "ARRAY_CONTAINS" | "LIST_HAS" | "ARRAY_HAS" | "LIST_POSITION"
                | "ARRAY_POSITION" | "LIST_INDEXOF" | "ARRAY_INDEXOF" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let needle = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list"
                            )))
                        }
                    };
                    let mut position = None;
                    for (index, value) in values.iter().enumerate() {
                        let equal = match (value, &needle) {
                            (AdapterValue::Float(left), AdapterValue::Float(right))
                                if left.is_nan() && right.is_nan() =>
                            {
                                true
                            }
                            _ => Self::values_equal(value, &needle)?,
                        };
                        if equal {
                            position = Some(index);
                            break;
                        }
                    }
                    if matches!(
                        func_name.as_str(),
                        "LIST_POSITION" | "ARRAY_POSITION" | "LIST_INDEXOF" | "ARRAY_INDEXOF"
                    ) {
                        Ok(position.map_or(AdapterValue::Null, |index| {
                            AdapterValue::Integer(i64::try_from(index + 1).unwrap_or(i64::MAX))
                        }))
                    } else if needle == AdapterValue::Null {
                        Ok(AdapterValue::Null)
                    } else {
                        Ok(AdapterValue::Boolean(position.is_some()))
                    }
                }

                "LIST_UNIQUE" | "ARRAY_UNIQUE" | "LIST_DISTINCT" | "ARRAY_DISTINCT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            let keep_nulls = func_name == "ARRAY_DISTINCT";
                            let mut unique_len = 0;
                            for index in 0..values.len() {
                                let value = &values[index];
                                if *value == AdapterValue::Null && !keep_nulls {
                                    continue;
                                }
                                let mut duplicate = false;
                                for other in &values[..unique_len] {
                                    if list_values_equal(value, other)? {
                                        duplicate = true;
                                        break;
                                    }
                                }
                                if !duplicate {
                                    if unique_len != index {
                                        values.swap(unique_len, index);
                                    }
                                    unique_len += 1;
                                }
                            }
                            if func_name == "LIST_DISTINCT" || func_name == "ARRAY_DISTINCT" {
                                values.truncate(unique_len);
                                Ok(AdapterValue::List(values))
                            } else {
                                Ok(AdapterValue::Integer(
                                    i64::try_from(unique_len).unwrap_or(i64::MAX),
                                ))
                            }
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_SORT" | "ARRAY_SORT" | "LIST_REVERSE_SORT" | "ARRAY_REVERSE_SORT" => {
                    if func.args.is_empty() || func.args.len() > 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut descending = matches!(
                        func_name.as_str(),
                        "LIST_REVERSE_SORT" | "ARRAY_REVERSE_SORT"
                    );
                    let mut nulls_first = false;
                    for index in 1..func.args.len() {
                        let flag = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        match flag {
                            AdapterValue::Boolean(flag) => descending = flag,
                            AdapterValue::String(flag) => match flag.trim() {
                                flag if flag.eq_ignore_ascii_case("ASC")
                                    || flag.eq_ignore_ascii_case("ASCENDING")
                                    || flag.eq_ignore_ascii_case("DEFAULT") =>
                                {
                                    descending = false;
                                }
                                flag if flag.eq_ignore_ascii_case("DESC")
                                    || flag.eq_ignore_ascii_case("DESCENDING") =>
                                {
                                    descending = true;
                                }
                                flag if flag.eq_ignore_ascii_case("NULLS FIRST") => {
                                    nulls_first = true;
                                }
                                flag if flag.eq_ignore_ascii_case("NULLS LAST") => {
                                    nulls_first = false;
                                }
                                other => {
                                    return Err(ExpressionError::UnsupportedOperation(format!(
                                        "{func_name} flag '{}' is not supported",
                                        other.to_ascii_uppercase()
                                    )))
                                }
                            },
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} flags must be text or Boolean"
                                )))
                            }
                        }
                    }
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            let mut has_float = false;
                            let sortable = values.iter().all(|value| {
                                has_float |= matches!(value, AdapterValue::Float(_));
                                matches!(
                                    value,
                                    AdapterValue::Null
                                        | AdapterValue::Integer(_)
                                        | AdapterValue::Float(_)
                                        | AdapterValue::String(_)
                                        | AdapterValue::Boolean(_)
                                        | AdapterValue::Date(_)
                                        | AdapterValue::DateTime(_)
                                        | AdapterValue::Time(_)
                                        | AdapterValue::List(_)
                                )
                            });
                            if !sortable {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{func_name} does not support these list element types"
                                )));
                            }
                            values.sort_by(|left, right| {
                                match (left == &AdapterValue::Null, right == &AdapterValue::Null) {
                                    (true, true) => return std::cmp::Ordering::Equal,
                                    (true, false) => {
                                        return if nulls_first {
                                            std::cmp::Ordering::Less
                                        } else {
                                            std::cmp::Ordering::Greater
                                        }
                                    }
                                    (false, true) => {
                                        return if nulls_first {
                                            std::cmp::Ordering::Greater
                                        } else {
                                            std::cmp::Ordering::Less
                                        }
                                    }
                                    (false, false) => {}
                                }
                                let order = match (left, right) {
                                    (AdapterValue::Float(left), AdapterValue::Float(right)) => {
                                        list_float_order(left, right)
                                    }
                                    (AdapterValue::Integer(left), AdapterValue::Float(right)) => {
                                        list_float_order(&(*left as f64), right)
                                    }
                                    (AdapterValue::Float(left), AdapterValue::Integer(right)) => {
                                        list_float_order(left, &(*right as f64))
                                    }
                                    _ => adapter_value_order(left, right),
                                };
                                if descending {
                                    order.reverse()
                                } else {
                                    order
                                }
                            });
                            if has_float {
                                for value in &mut values {
                                    if let AdapterValue::Integer(number) = value {
                                        *value = AdapterValue::Float(*number as f64);
                                    }
                                }
                            }
                            Ok(AdapterValue::List(values))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_RESIZE" | "ARRAY_RESIZE" => {
                    if !(2..=3).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let size = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pad = if func.args.len() == 3 {
                        Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?
                    } else {
                        AdapterValue::Null
                    };
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    let size = if size == AdapterValue::Null {
                        0
                    } else {
                        dateadd_count(&size).ok_or_else(|| {
                            ExpressionError::TypeMismatch(format!(
                                "{func_name} size must be an integer"
                            ))
                        })?
                    };
                    let size = usize::try_from(size).map_err(|_| {
                        ExpressionError::TypeMismatch(format!(
                            "{func_name} size must not be negative"
                        ))
                    })?;
                    let all_integer = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Integer(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Integer(_) | AdapterValue::Null)
                        });
                    let all_float = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Float(_) | AdapterValue::Null)
                        });
                    let pad = match pad {
                        AdapterValue::String(text) if all_integer => {
                            AdapterValue::Integer(text.trim().parse::<i64>().map_err(|_| {
                                ExpressionError::TypeMismatch(format!(
                                    "{func_name} pad must be numeric"
                                ))
                            })?)
                        }
                        AdapterValue::String(text) if all_float => {
                            AdapterValue::Float(text.trim().parse::<f64>().map_err(|_| {
                                ExpressionError::TypeMismatch(format!(
                                    "{func_name} pad must be numeric"
                                ))
                            })?)
                        }
                        other => other,
                    };
                    let mut output = values;
                    output.truncate(size);
                    output.try_reserve_exact(size - output.len()).map_err(|_| {
                        ExpressionError::EvaluationError(format!("{func_name} result is too large"))
                    })?;
                    output.resize(size, pad);
                    if output
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)))
                    {
                        for value in &mut output {
                            if let AdapterValue::Integer(number) = value {
                                *value = AdapterValue::Float(*number as f64);
                            }
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_SHIFT" | "ARRAY_SHIFT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let offset = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(mut values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    if offset == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let offset = dateadd_count(&offset).ok_or_else(|| {
                        ExpressionError::TypeMismatch(format!(
                            "{func_name} offset must be an integer"
                        ))
                    })?;
                    let shift = usize::try_from(offset.unsigned_abs())
                        .unwrap_or(usize::MAX)
                        .min(values.len());
                    if offset > 0 {
                        values.rotate_right(shift);
                        values[..shift].fill(AdapterValue::Null);
                    } else {
                        values.rotate_left(shift);
                        let retained = values.len() - shift;
                        values[retained..].fill(AdapterValue::Null);
                    }
                    Ok(AdapterValue::List(values))
                }

                "LIST_GATHER" | "ARRAY_GATHER" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let indices = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (values, indices) = match (values, indices) {
                        (AdapterValue::List(values), AdapterValue::List(indices)) => {
                            (values, indices)
                        }
                        (AdapterValue::Null, AdapterValue::List(_) | AdapterValue::Null)
                        | (AdapterValue::List(_), AdapterValue::Null) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires list arguments"
                            )))
                        }
                    };
                    let length = i64::try_from(values.len()).unwrap_or(i64::MAX);
                    let mut output = Vec::with_capacity(indices.len());
                    for index in indices {
                        let Some(index) = dateadd_count(&index) else {
                            output.push(AdapterValue::Null);
                            continue;
                        };
                        let index = if index < 0 {
                            length.checked_add(index)
                        } else {
                            Some(index)
                        };
                        let value = index
                            .and_then(|index| usize::try_from(index).ok())
                            .and_then(|index| values.get(index).cloned());
                        output.push(value.unwrap_or(AdapterValue::Null));
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_WHERE" | "ARRAY_WHERE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mask = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (values, mask) = match (values, mask) {
                        (AdapterValue::List(values), AdapterValue::List(mask)) => (values, mask),
                        (AdapterValue::Null, AdapterValue::List(_) | AdapterValue::Null)
                        | (AdapterValue::List(_), AdapterValue::Null) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires list arguments"
                            )))
                        }
                    };
                    let mut output = Vec::new();
                    for (value, keep) in values.into_iter().zip(mask) {
                        match keep {
                            AdapterValue::Boolean(true) => output.push(value),
                            AdapterValue::Boolean(false) => {}
                            AdapterValue::Null => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} mask elements must not be NULL"
                                )));
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} mask must contain booleans"
                                )))
                            }
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_SELECT" | "ARRAY_SELECT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let indices = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (values, indices) = match (values, indices) {
                        (AdapterValue::List(values), AdapterValue::List(indices)) => {
                            (values, indices)
                        }
                        (AdapterValue::Null, AdapterValue::List(_) | AdapterValue::Null)
                        | (AdapterValue::List(_), AdapterValue::Null) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires list arguments"
                            )))
                        }
                    };
                    let mut output = Vec::with_capacity(indices.len());
                    for index in indices {
                        let Some(index) = dateadd_count(&index)
                            .and_then(|index| usize::try_from(index).ok())
                            .filter(|index| *index > 0)
                        else {
                            output.push(AdapterValue::Null);
                            continue;
                        };
                        output.push(values.get(index - 1).cloned().unwrap_or(AdapterValue::Null));
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_GATHER_EVERY" | "ARRAY_GATHER_EVERY" => {
                    if !(2..=3).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let step = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let offset = if func.args.len() == 3 {
                        Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?
                    } else {
                        AdapterValue::Integer(0)
                    };
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    if step == AdapterValue::Null || offset == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let step = dateadd_count(&step)
                        .and_then(|step| usize::try_from(step).ok())
                        .filter(|step| *step > 0)
                        .ok_or_else(|| {
                            ExpressionError::UnsupportedOperation(format!(
                                "{func_name} step must be a positive integer"
                            ))
                        })?;
                    let offset = dateadd_count(&offset)
                        .and_then(|offset| usize::try_from(offset).ok())
                        .ok_or_else(|| {
                            ExpressionError::UnsupportedOperation(format!(
                                "{func_name} offset must be a non-negative integer"
                            ))
                        })?;
                    Ok(AdapterValue::List(
                        values.into_iter().skip(offset).step_by(step).collect(),
                    ))
                }

                "LIST_REPLACE" | "ARRAY_REPLACE" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let old = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let new = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match values {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            let has_float = values
                                .iter()
                                .any(|value| matches!(value, AdapterValue::Float(_)));
                            let all_integer = !has_float
                                && values.iter().all(|value| {
                                    matches!(value, AdapterValue::Integer(_) | AdapterValue::Null)
                                });
                            let old = if has_float {
                                match old {
                                    AdapterValue::String(text) => text
                                        .trim()
                                        .parse::<f64>()
                                        .map_or(AdapterValue::String(text), AdapterValue::Float),
                                    other => other,
                                }
                            } else if all_integer {
                                match old {
                                    AdapterValue::String(text) => text
                                        .trim()
                                        .parse::<i64>()
                                        .map_or(AdapterValue::String(text), AdapterValue::Integer),
                                    other => other,
                                }
                            } else {
                                old
                            };
                            let replacement = if has_float {
                                match new {
                                    AdapterValue::Integer(number) => {
                                        AdapterValue::Float(number as f64)
                                    }
                                    AdapterValue::String(text) => text
                                        .trim()
                                        .parse::<f64>()
                                        .map_or(AdapterValue::String(text), AdapterValue::Float),
                                    other => other,
                                }
                            } else if all_integer {
                                match new {
                                    AdapterValue::Float(number) => {
                                        AdapterValue::Integer(number as i64)
                                    }
                                    AdapterValue::String(text) => text
                                        .trim()
                                        .parse::<i64>()
                                        .map_or(AdapterValue::String(text), AdapterValue::Integer),
                                    other => other,
                                }
                            } else {
                                new
                            };
                            for value in &mut values {
                                if list_values_equal(value, &old)? {
                                    *value = replacement.clone();
                                }
                            }
                            Ok(AdapterValue::List(values))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_FILL_NULL" | "ARRAY_FILL_NULL" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let fill = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match values {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            let needs_text_coercion = matches!(&fill, AdapterValue::String(_));
                            let all_integer = needs_text_coercion
                                && values
                                    .iter()
                                    .any(|value| matches!(value, AdapterValue::Integer(_)))
                                && values.iter().all(|value| {
                                    matches!(value, AdapterValue::Integer(_) | AdapterValue::Null)
                                });
                            let all_float = needs_text_coercion
                                && !all_integer
                                && values
                                    .iter()
                                    .any(|value| matches!(value, AdapterValue::Float(_)))
                                && values.iter().all(|value| {
                                    matches!(value, AdapterValue::Float(_) | AdapterValue::Null)
                                });
                            let fill = match fill {
                                AdapterValue::String(text) if all_integer => text
                                    .trim()
                                    .parse::<i64>()
                                    .map_or(AdapterValue::String(text), AdapterValue::Integer),
                                AdapterValue::String(text) if all_float => text
                                    .trim()
                                    .parse::<f64>()
                                    .map_or(AdapterValue::String(text), AdapterValue::Float),
                                other => other,
                            };
                            let mut has_float = false;
                            for value in &mut values {
                                if *value == AdapterValue::Null {
                                    *value = fill.clone();
                                }
                                has_float |= matches!(value, AdapterValue::Float(_));
                            }
                            if has_float {
                                for value in &mut values {
                                    if let AdapterValue::Integer(number) = value {
                                        *value = AdapterValue::Float(*number as f64);
                                    }
                                }
                            }
                            Ok(AdapterValue::List(values))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_ZIP" | "ARRAY_ZIP" => {
                    if func.args.is_empty() {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: 0,
                        });
                    }
                    let values = (0..func.args.len())
                        .map(|index| {
                            Self::evaluate_with_context_at_depth(
                                function_argument(func, index, &func_name)?,
                                row_data,
                                context,
                                depth,
                            )
                        })
                        .collect::<Result<Vec<_>>>()?;
                    let mut lists = Vec::with_capacity(values.len());
                    for value in values {
                        match value {
                            AdapterValue::Null => lists.push(Vec::new().into_iter()),
                            AdapterValue::List(values) => lists.push(values.into_iter()),
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires list arguments"
                                )))
                            }
                        }
                    }
                    if lists
                        .iter()
                        .flat_map(|list| list.as_slice())
                        .any(|value| matches!(value, AdapterValue::List(_)))
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} does not support nested list elements"
                        )));
                    }
                    let rows = lists.iter().map(|list| list.len()).max().unwrap_or(0);
                    let mut output = Vec::with_capacity(rows);
                    for _ in 0..rows {
                        let fields = lists
                            .iter_mut()
                            .map(|list| list.next().unwrap_or(AdapterValue::Null))
                            .collect();
                        output.push(AdapterValue::Struct(fields));
                    }
                    Ok(AdapterValue::List(output))
                }

                "ARRAY_REPEAT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let times = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let times = match times {
                        AdapterValue::Integer(times) => times,
                        AdapterValue::Unsigned(times) => {
                            i64::from(u32::try_from(times).map_err(|_| {
                                ExpressionError::UnsupportedOperation(
                                    "ARRAY_REPEAT count exceeds the unsigned 32-bit range"
                                        .to_string(),
                                )
                            })?)
                        }
                        AdapterValue::Unsigned128(times) => {
                            i64::from(u32::try_from(times).map_err(|_| {
                                ExpressionError::UnsupportedOperation(
                                    "ARRAY_REPEAT count exceeds the unsigned 32-bit range"
                                        .to_string(),
                                )
                            })?)
                        }
                        AdapterValue::Float(times) if times < 0.0 => {
                            return Err(ExpressionError::UnsupportedOperation(
                                "ARRAY_REPEAT count must be zero or greater".to_string(),
                            ));
                        }
                        AdapterValue::Float(times) if times.is_finite() => times as i64,
                        AdapterValue::Boolean(times) => i64::from(times),
                        AdapterValue::String(times) => match times.trim().parse::<i64>() {
                            Ok(times) => times,
                            Err(_) => return Ok(AdapterValue::Null),
                        },
                        AdapterValue::Null | AdapterValue::Float(_) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "ARRAY_REPEAT count must be an integer".to_string(),
                            ))
                        }
                    };
                    if times < 0 {
                        return Err(ExpressionError::UnsupportedOperation(
                            "ARRAY_REPEAT count must be zero or greater".to_string(),
                        ));
                    }
                    let times = bounded_repeat_count("ARRAY_REPEAT", 1, times)?;
                    Ok(AdapterValue::List(vec![value; times]))
                }

                "LIST_TO_ARRAY" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let list = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let width = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let width = match width {
                        AdapterValue::Integer(width) => width,
                        AdapterValue::Float(width) if width.is_finite() => width as i64,
                        AdapterValue::String(width) => {
                            width.trim().parse::<i64>().map_err(|_| {
                                ExpressionError::TypeMismatch(
                                    "LIST_TO_ARRAY width must be an integer".to_string(),
                                )
                            })?
                        }
                        AdapterValue::Boolean(width) => i64::from(width),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "LIST_TO_ARRAY width must be an integer".to_string(),
                            ))
                        }
                    };
                    if width <= 0 {
                        return Err(ExpressionError::UnsupportedOperation(
                            "LIST_TO_ARRAY width must be greater than zero".to_string(),
                        ));
                    }
                    match list {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) if values.len() as i64 == width => {
                            Ok(AdapterValue::List(values))
                        }
                        AdapterValue::List(_) => Err(ExpressionError::EvaluationError(format!(
                            "not all elements have the specified width {width}"
                        ))),
                        _ => Err(ExpressionError::TypeMismatch(
                            "LIST_TO_ARRAY requires a list".to_string(),
                        )),
                    }
                }

                "ARRAY_TO_LIST" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null | AdapterValue::List(_) => Ok(value),
                        _ => Err(ExpressionError::TypeMismatch(
                            "ARRAY_TO_LIST requires an array".to_string(),
                        )),
                    }
                }

                "FROM_BINARY" | "UNBIN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::String(text) => {
                            let mut bytes = Vec::with_capacity(text.len().div_ceil(8));
                            for chunk in text.as_bytes().rchunks(8).rev() {
                                let byte =
                                    chunk.iter().try_fold(0_u8, |value, digit| match digit {
                                        b'0' => Ok(value << 1),
                                        b'1' => Ok((value << 1) | 1),
                                        _ => Err(ExpressionError::EvaluationError(format!(
                                        "FROM_BINARY cannot decode '{text}': not a binary digit"
                                    ))),
                                    })?;
                                bytes.push(byte);
                            }
                            let decoded = String::from_utf8(bytes).map_err(|_| {
                                ExpressionError::EvaluationError("invalid utf8".to_string())
                            })?;
                            Ok(AdapterValue::String(decoded))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "FROM_BINARY requires a binary string".to_string(),
                        )),
                    }
                }

                "TIMEZONE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let zone = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let AdapterValue::String(zone) = zone else {
                        return Err(ExpressionError::UnsupportedOperation(
                            "TIMEZONE argument 1 must be a literal string".to_string(),
                        ));
                    };
                    if !zone.eq_ignore_ascii_case("UTC") {
                        return Err(ExpressionError::UnsupportedOperation(format!(
                            "TIMEZONE only supports UTC in this engine, got '{zone}'"
                        )));
                    }
                    match value {
                        AdapterValue::Null | AdapterValue::Date(_) | AdapterValue::DateTime(_) => {
                            Ok(value)
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "TIMEZONE requires a date or datetime".to_string(),
                        )),
                    }
                }

                "LIST_APPEND" | "LIST_PREPEND" | "ARRAY_APPEND" | "ARRAY_PREPEND" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let prepend = matches!(func_name.as_str(), "ARRAY_PREPEND" | "LIST_PREPEND");
                    let list = Self::evaluate_with_context_at_depth(
                        function_argument(func, if prepend { 1 } else { 0 }, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let element = Self::evaluate_with_context_at_depth(
                        function_argument(func, if prepend { 0 } else { 1 }, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut values = match list {
                        AdapterValue::Null => Vec::new(),
                        AdapterValue::List(values) => values,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list"
                            )))
                        }
                    };
                    let nested_target = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::List(_)));
                    let scalar_target = values
                        .iter()
                        .any(|value| !matches!(value, AdapterValue::Null | AdapterValue::List(_)));
                    if matches!(element, AdapterValue::List(_)) && scalar_target {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} cannot append a list to a scalar-element list"
                        )));
                    }
                    if nested_target
                        && !matches!(element, AdapterValue::Null | AdapterValue::List(_))
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} cannot append a scalar to a list of lists"
                        )));
                    }
                    let all_integer = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Integer(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Integer(_) | AdapterValue::Null)
                        });
                    let all_float = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)))
                        && values.iter().all(|value| {
                            matches!(value, AdapterValue::Float(_) | AdapterValue::Null)
                        });
                    let element = match element {
                        AdapterValue::String(text) if all_integer => text
                            .trim()
                            .parse::<i64>()
                            .map_or(AdapterValue::String(text), AdapterValue::Integer),
                        AdapterValue::String(text) if all_float => text
                            .trim()
                            .parse::<f64>()
                            .map_or(AdapterValue::String(text), AdapterValue::Float),
                        other => other,
                    };
                    if prepend {
                        values.insert(0, element);
                    } else {
                        values.push(element);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)))
                    {
                        for value in &mut values {
                            if let AdapterValue::Integer(number) = value {
                                *value = AdapterValue::Float(*number as f64);
                            }
                        }
                    }
                    Ok(AdapterValue::List(values))
                }

                "LIST_CONCAT" | "LIST_CAT" | "ARRAY_CONCAT" | "ARRAY_CAT" => {
                    let values = (0..func.args.len())
                        .map(|index| {
                            Self::evaluate_with_context_at_depth(
                                function_argument(func, index, &func_name)?,
                                row_data,
                                context,
                                depth,
                            )
                        })
                        .collect::<Result<Vec<_>>>()?;
                    let mut output = Vec::new();
                    let mut saw_list = false;
                    for value in values {
                        match value {
                            AdapterValue::Null => {}
                            AdapterValue::List(values) => {
                                saw_list = true;
                                output.extend(values);
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires list arguments"
                                )))
                            }
                        }
                    }
                    if !saw_list {
                        return Ok(AdapterValue::Null);
                    }
                    if output
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)))
                    {
                        for value in &mut output {
                            if let AdapterValue::Integer(number) = value {
                                *value = AdapterValue::Float(*number as f64);
                            }
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_SLICE" | "ARRAY_SLICE" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let start = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let end = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    if start == AdapterValue::Null || end == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let start = dateadd_count(&start).ok_or_else(|| {
                        ExpressionError::TypeMismatch(format!(
                            "{func_name} start must be an integer"
                        ))
                    })?;
                    let end = dateadd_count(&end).ok_or_else(|| {
                        ExpressionError::TypeMismatch(format!("{func_name} end must be an integer"))
                    })?;
                    let length = i64::try_from(values.len()).unwrap_or(i64::MAX);
                    let start = match start.cmp(&0) {
                        std::cmp::Ordering::Greater => start - 1,
                        std::cmp::Ordering::Less => length + start,
                        std::cmp::Ordering::Equal => 0,
                    }
                    .clamp(0, length);
                    let end = match end.cmp(&0) {
                        std::cmp::Ordering::Greater => end,
                        std::cmp::Ordering::Less => length + end + 1,
                        std::cmp::Ordering::Equal => 0,
                    }
                    .clamp(0, length);
                    let count = usize::try_from((end - start).max(0)).unwrap_or(0);
                    let start = usize::try_from(start).unwrap_or(0);
                    Ok(AdapterValue::List(
                        values.into_iter().skip(start).take(count).collect(),
                    ))
                }

                "LIST_JOIN" | "ARRAY_JOIN" | "ARRAY_TO_STRING" => {
                    if !(2..=3).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let separator = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let replacement = if func.args.len() == 3 {
                        Some(Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?)
                    } else {
                        None
                    };
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    let separator = if separator == AdapterValue::Null {
                        if func_name == "ARRAY_TO_STRING" {
                            ",".to_string()
                        } else if values.is_empty() {
                            String::new()
                        } else {
                            return Ok(AdapterValue::Null);
                        }
                    } else {
                        let AdapterValue::String(separator) = separator else {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} separator must be text"
                            )));
                        };
                        separator
                    };
                    let replacement = match replacement {
                        None if func_name == "LIST_JOIN" && values.iter().any(|value| matches!(value, AdapterValue::Null)) => return Ok(AdapterValue::Null),
                        None | Some(AdapterValue::Null) => None,
                        Some(AdapterValue::String(text)) => Some(text),
                        Some(AdapterValue::Integer(value)) => Some(value.to_string()),
                        Some(AdapterValue::Unsigned(value)) => Some(value.to_string()),
                        Some(AdapterValue::Unsigned128(value)) => Some(value.to_string()),
                        Some(AdapterValue::Boolean(value)) => Some(value.to_string()),
                        Some(AdapterValue::Float(value)) => Some(native_float_text(value)),
                        Some(AdapterValue::Time(text)) => {
                            let time = parse_validation_time(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} could not parse time '{text}'"
                                ))
                            })?;
                            Some(time.format("%H:%M:%S").to_string())
                        }
                        Some(other) => Some(native_temporal_text(&other).ok_or_else(|| {
                            ExpressionError::TypeMismatch(format!("{func_name} null replacement must be text, a number, Boolean or temporal"))
                        })??),
                    };
                    let mut output = String::new();
                    let mut first = true;
                    let numeric_float = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)));
                    for value in values {
                        if value == AdapterValue::Null && replacement.is_none() {
                            continue;
                        }
                        if !first {
                            output.push_str(&separator);
                        }
                        first = false;
                        match value {
                            AdapterValue::Null => {
                                output.push_str(replacement.as_deref().unwrap_or_default());
                            }
                            AdapterValue::String(text) => output.push_str(&text),
                            AdapterValue::Integer(value) if numeric_float => {
                                output.push_str(&native_float_text(value as f64));
                            }
                            AdapterValue::Integer(value) => output.push_str(&value.to_string()),
                            AdapterValue::Unsigned(value) if numeric_float => {
                                output.push_str(&native_float_text(value as f64));
                            }
                            AdapterValue::Unsigned128(value) if numeric_float => {
                                output.push_str(&native_float_text(value as f64));
                            }
                            AdapterValue::Unsigned(value) => output.push_str(&value.to_string()),
                            AdapterValue::Unsigned128(value) => output.push_str(&value.to_string()),
                            AdapterValue::Float(value) => {
                                output.push_str(&native_float_text(value));
                            }
                            AdapterValue::Boolean(value) => {
                                output.push_str(if value { "true" } else { "false" });
                            }
                            AdapterValue::Date(text) | AdapterValue::DateTime(text) => {
                                output.push_str(&text);
                            }
                            AdapterValue::Time(text) => {
                                let time = parse_validation_time(&text).ok_or_else(|| {
                                    ExpressionError::EvaluationError(format!(
                                        "{func_name} could not parse time '{text}'"
                                    ))
                                })?;
                                output.push_str(&time.format("%H:%M:%S").to_string());
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} cannot join nested lists"
                                )))
                            }
                        }
                    }
                    Ok(AdapterValue::String(output))
                }

                "LIST_DROP_NULLS" | "ARRAY_COMPACT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) => Ok(AdapterValue::List(
                            values
                                .into_iter()
                                .filter(|value| *value != AdapterValue::Null)
                                .collect(),
                        )),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_GRADE_UP" | "ARRAY_GRADE_UP" | "GRADE_UP" => {
                    if func.args.is_empty() || func.args.len() > 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut descending = false;
                    let mut nulls_first = false;
                    for index in 1..func.args.len() {
                        let flag = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        let AdapterValue::String(flag) = flag else {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} flags must be text"
                            )));
                        };
                        match flag.trim().to_ascii_uppercase().as_str() {
                            "ASC" | "ASCENDING" | "DEFAULT" => descending = false,
                            "DESC" | "DESCENDING" => descending = true,
                            "NULLS FIRST" => nulls_first = true,
                            "NULLS LAST" => nulls_first = false,
                            other => {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{func_name} flag '{other}' is not supported"
                                )))
                            }
                        }
                    }
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) => {
                            let mut indexed = values.iter().enumerate().collect::<Vec<_>>();
                            indexed.sort_by(|(_, left), (_, right)| {
                                match (left == &&AdapterValue::Null, right == &&AdapterValue::Null)
                                {
                                    (true, true) => return std::cmp::Ordering::Equal,
                                    (true, false) => {
                                        return if nulls_first {
                                            std::cmp::Ordering::Less
                                        } else {
                                            std::cmp::Ordering::Greater
                                        }
                                    }
                                    (false, true) => {
                                        return if nulls_first {
                                            std::cmp::Ordering::Greater
                                        } else {
                                            std::cmp::Ordering::Less
                                        }
                                    }
                                    (false, false) => {}
                                }
                                let order = adapter_value_order(left, right);
                                if descending {
                                    order.reverse()
                                } else {
                                    order
                                }
                            });
                            Ok(AdapterValue::List(
                                indexed
                                    .into_iter()
                                    .map(|(index, _)| {
                                        AdapterValue::Integer(
                                            i64::try_from(index + 1).unwrap_or(i64::MAX),
                                        )
                                    })
                                    .collect(),
                            ))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_UNION" | "ARRAY_UNION" | "LIST_SYMMETRIC_DIFFERENCE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if left == AdapterValue::Null || right == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let (AdapterValue::List(left), AdapterValue::List(right)) = (left, right)
                    else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires list arguments"
                        )));
                    };
                    if left
                        .iter()
                        .chain(right.iter())
                        .any(|value| matches!(value, AdapterValue::List(_)))
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} does not support nested lists"
                        )));
                    }
                    let mut output = Vec::new();
                    if func_name == "LIST_SYMMETRIC_DIFFERENCE" {
                        for value in left.iter().filter(|value| **value != AdapterValue::Null) {
                            let mut in_right = false;
                            for other in &right {
                                if list_values_equal(value, other)? {
                                    in_right = true;
                                    break;
                                }
                            }
                            if in_right {
                                continue;
                            }
                            let mut in_output = false;
                            for other in &output {
                                if list_values_equal(value, other)? {
                                    in_output = true;
                                    break;
                                }
                            }
                            if !in_output {
                                output.push(value.clone());
                            }
                        }
                        for value in right
                            .into_iter()
                            .filter(|value| *value != AdapterValue::Null)
                        {
                            let mut in_left = false;
                            for other in &left {
                                if list_values_equal(&value, other)? {
                                    in_left = true;
                                    break;
                                }
                            }
                            if in_left {
                                continue;
                            }
                            let mut in_output = false;
                            for other in &output {
                                if list_values_equal(&value, other)? {
                                    in_output = true;
                                    break;
                                }
                            }
                            if !in_output {
                                output.push(value);
                            }
                        }
                    } else {
                        for value in left.into_iter().chain(right) {
                            let mut duplicate = false;
                            for other in &output {
                                if list_values_equal(&value, other)? {
                                    duplicate = true;
                                    break;
                                }
                            }
                            if !duplicate {
                                output.push(value);
                            }
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_DIFF" | "ARRAY_DIFF" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let lag = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let mut values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list"
                            )))
                        }
                    };
                    let lag = match lag {
                        AdapterValue::Integer(lag) => Some(lag),
                        AdapterValue::Float(lag) if lag.is_finite() => Some(lag as i64),
                        AdapterValue::String(lag) => lag.trim().parse::<i64>().ok(),
                        AdapterValue::Boolean(lag) => Some(i64::from(lag)),
                        AdapterValue::Null | AdapterValue::Float(_) => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "LIST_DIFF lag must be an integer".to_string(),
                            ))
                        }
                    };
                    let Some(lag) = lag else {
                        return Ok(AdapterValue::Null);
                    };
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        values.fill(AdapterValue::Null);
                        return Ok(AdapterValue::List(values));
                    }
                    let mut output = Vec::with_capacity(values.len());
                    for (index, value) in values.iter().enumerate() {
                        let source = i64::try_from(index)
                            .ok()
                            .and_then(|index| index.checked_sub(lag))
                            .and_then(|index| usize::try_from(index).ok());
                        let Some(source) = source.and_then(|source| values.get(source)) else {
                            output.push(AdapterValue::Null);
                            continue;
                        };
                        let difference = match (value, source) {
                            (AdapterValue::Integer(left), AdapterValue::Integer(right)) => {
                                left.checked_sub(*right).map(AdapterValue::Integer)
                            }
                            (AdapterValue::Integer(left), AdapterValue::Float(right)) => {
                                Some(AdapterValue::Float(*left as f64 - right))
                            }
                            (AdapterValue::Float(left), AdapterValue::Integer(right)) => {
                                Some(AdapterValue::Float(left - *right as f64))
                            }
                            (AdapterValue::Float(left), AdapterValue::Float(right)) => {
                                Some(AdapterValue::Float(left - right))
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "LIST_DIFF requires numeric list values".to_string(),
                                ))
                            }
                        };
                        output.push(difference.unwrap_or(AdapterValue::Null));
                    }
                    Ok(AdapterValue::List(output))
                }

                "LIST_DIFFERENCE" | "ARRAY_EXCEPT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if left == AdapterValue::Null || right == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let (AdapterValue::List(mut left), AdapterValue::List(right)) = (left, right)
                    else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires list arguments"
                        )));
                    };
                    if left
                        .iter()
                        .chain(right.iter())
                        .any(|value| matches!(value, AdapterValue::List(_)))
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} does not support nested lists"
                        )));
                    }
                    let mut retained = 0;
                    for index in 0..left.len() {
                        let value = &left[index];
                        if *value == AdapterValue::Null {
                            continue;
                        }
                        let mut removed = false;
                        for other in &right {
                            if list_values_equal(value, other)? {
                                removed = true;
                                break;
                            }
                        }
                        if removed {
                            continue;
                        }
                        let mut duplicate = false;
                        for other in &left[..retained] {
                            if list_values_equal(value, other)? {
                                duplicate = true;
                                break;
                            }
                        }
                        if !duplicate {
                            if retained != index {
                                left.swap(retained, index);
                            }
                            retained += 1;
                        }
                    }
                    left.truncate(retained);
                    Ok(AdapterValue::List(left))
                }

                "LIST_HAS_ANY" | "ARRAY_HAS_ANY" | "LIST_HAS_ALL" | "ARRAY_HAS_ALL" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let haystack = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let needles = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (haystack, needles) = match (haystack, needles) {
                        (AdapterValue::List(haystack), AdapterValue::List(needles)) => {
                            (haystack, needles)
                        }
                        (AdapterValue::Null, AdapterValue::List(_) | AdapterValue::Null)
                        | (AdapterValue::List(_), AdapterValue::Null) => {
                            return Ok(AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires list arguments"
                            )))
                        }
                    };
                    let needles = needles
                        .into_iter()
                        .filter(|value| *value != AdapterValue::Null);
                    let require_all =
                        matches!(func_name.as_str(), "LIST_HAS_ALL" | "ARRAY_HAS_ALL");
                    let mut result = require_all;
                    for needle in needles {
                        let mut found = false;
                        for value in &haystack {
                            if list_values_equal(value, &needle)? {
                                found = true;
                                break;
                            }
                        }
                        if require_all {
                            if !found {
                                result = false;
                                break;
                            }
                        } else if found {
                            result = true;
                            break;
                        }
                    }
                    Ok(AdapterValue::Boolean(result))
                }

                "LIST_INTERSECT" | "ARRAY_INTERSECT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if left == AdapterValue::Null || right == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let (AdapterValue::List(mut left), AdapterValue::List(right)) = (left, right)
                    else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires list arguments"
                        )));
                    };
                    if left
                        .iter()
                        .chain(right.iter())
                        .any(|value| matches!(value, AdapterValue::List(_)))
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} does not support nested lists"
                        )));
                    }
                    let mut retained = 0;
                    for index in 0..left.len() {
                        let value = &left[index];
                        if *value == AdapterValue::Null {
                            continue;
                        }
                        let mut present = false;
                        for other in &right {
                            if list_values_equal(value, other)? {
                                present = true;
                                break;
                            }
                        }
                        if !present {
                            continue;
                        }
                        let mut duplicate = false;
                        for other in &left[..retained] {
                            if list_values_equal(value, other)? {
                                duplicate = true;
                                break;
                            }
                        }
                        if !duplicate {
                            if retained != index {
                                left.swap(retained, index);
                            }
                            retained += 1;
                        }
                    }
                    left.truncate(retained);
                    left.sort_by(adapter_value_order);
                    Ok(AdapterValue::List(left))
                }

                "LIST_ARG_MIN" | "ARRAY_ARG_MIN" | "LIST_ARG_MAX" | "ARRAY_ARG_MAX"
                | "LIST_NULL_COUNT" | "ARRAY_NULL_COUNT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) => {
                            if matches!(func_name.as_str(), "LIST_NULL_COUNT" | "ARRAY_NULL_COUNT")
                            {
                                let count = values
                                    .iter()
                                    .filter(|value| *value == &AdapterValue::Null)
                                    .count();
                                return Ok(AdapterValue::Integer(
                                    i64::try_from(count).unwrap_or(i64::MAX),
                                ));
                            }
                            let want_min =
                                matches!(func_name.as_str(), "LIST_ARG_MIN" | "ARRAY_ARG_MIN");
                            let mut best: Option<(usize, &AdapterValue)> = None;
                            for (index, value) in values.iter().enumerate() {
                                if *value == AdapterValue::Null {
                                    continue;
                                }
                                let replace = match best {
                                    None => true,
                                    Some((_, current)) => {
                                        list_extreme_prefers_right(current, value, want_min)
                                    }
                                };
                                if replace {
                                    best = Some((index, value));
                                }
                            }
                            Ok(best.map_or(AdapterValue::Null, |(index, _)| {
                                AdapterValue::Integer(i64::try_from(index + 1).unwrap_or(i64::MAX))
                            }))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_FIRST" | "ARRAY_FIRST" | "LIST_LAST" | "ARRAY_LAST" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            let first = matches!(func_name.as_str(), "LIST_FIRST" | "ARRAY_FIRST");
                            let value = if first {
                                values.first_mut()
                            } else {
                                values.last_mut()
                            }
                            .map(|value| std::mem::replace(value, AdapterValue::Null))
                            .unwrap_or(AdapterValue::Null);
                            Ok(promote_list_selection(&values, value))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_AGGREGATE" | "LIST_AGGR" | "ARRAY_AGGREGATE" | "ARRAY_AGGR" | "AGGREGATE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let aggregate = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let AdapterValue::String(aggregate) = aggregate else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} aggregate name must be text"
                        )));
                    };
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => {
                            return list_aggregate(&[], &aggregate).map(|_| AdapterValue::Null)
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list argument"
                            )))
                        }
                    };
                    list_aggregate(&values, &aggregate)
                }

                "LIST_STRING_AGG" | "ARRAY_STRING_AGG" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a list argument"
                            )))
                        }
                    };
                    let numeric_float = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Float(_)));
                    let mut values = values
                        .iter()
                        .filter(|value| !matches!(value, AdapterValue::Null))
                        .peekable();
                    if values.peek().is_none() {
                        return Ok(AdapterValue::Null);
                    }
                    let mut output = String::new();
                    for (index, value) in values.enumerate() {
                        if index > 0 {
                            output.push(',');
                        }
                        let part = match value {
                            AdapterValue::String(text) => {
                                output.push_str(text);
                                continue;
                            }
                            AdapterValue::Integer(value) if numeric_float => {
                                native_float_text(*value as f64)
                            }
                            AdapterValue::Integer(value) => value.to_string(),
                            AdapterValue::Boolean(value) => value.to_string(),
                            AdapterValue::Float(value) => native_float_text(*value),
                            AdapterValue::Time(text) => {
                                let time = parse_validation_time(text).ok_or_else(|| {
                                    ExpressionError::EvaluationError(format!(
                                        "{func_name} could not parse time '{text}'"
                                    ))
                                })?;
                                time.format("%H:%M:%S").to_string()
                            }
                            other => native_temporal_text(other).ok_or_else(|| {
                                ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires text-convertible values"
                                ))
                            })??,
                        };
                        output.push_str(&part);
                    }
                    Ok(AdapterValue::String(output))
                }

                "LIST_PRODUCT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let values = match values {
                        AdapterValue::List(values) => values,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "LIST_PRODUCT requires a list argument".to_string(),
                            ))
                        }
                    };
                    let mut product = 1.0_f64;
                    let mut found = false;
                    for value in values {
                        match value {
                            AdapterValue::Null => {}
                            AdapterValue::Integer(value) => {
                                product *= value as f64;
                                found = true;
                            }
                            AdapterValue::Unsigned(value) => {
                                product *= value as f64;
                                found = true;
                            }
                            AdapterValue::Unsigned128(value) => {
                                product *= value as f64;
                                found = true;
                            }
                            AdapterValue::Float(value) => {
                                product *= value;
                                found = true;
                            }
                            AdapterValue::Boolean(value) => {
                                product *= f64::from(u8::from(value));
                                found = true;
                            }
                            AdapterValue::String(text) => {
                                let value = text.trim().parse::<f64>().map_err(|_| {
                                    ExpressionError::TypeMismatch(
                                        "LIST_PRODUCT requires numeric list values".to_string(),
                                    )
                                })?;
                                product *= value;
                                found = true;
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "LIST_PRODUCT requires numeric list values".to_string(),
                                ))
                            }
                        }
                    }
                    Ok(if found {
                        AdapterValue::Float(product)
                    } else {
                        AdapterValue::Null
                    })
                }

                "LIST_SUM" | "ARRAY_SUM" | "LIST_MEAN" | "LIST_AVG" | "ARRAY_AVG" | "LIST_MIN"
                | "ARRAY_MIN" | "LIST_MAX" | "ARRAY_MAX" | "LIST_MEDIAN" | "ARRAY_MEDIAN"
                | "LIST_STD" | "ARRAY_STD" | "LIST_STDDEV_SAMP" | "ARRAY_STDDEV_SAMP"
                | "LIST_STDDEV_POP" | "ARRAY_STDDEV_POP" | "LIST_VAR" | "ARRAY_VAR"
                | "LIST_VAR_SAMP" | "ARRAY_VAR_SAMP" | "LIST_VAR_POP" | "ARRAY_VAR_POP" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            if matches!(
                                func_name.as_str(),
                                "LIST_MIN" | "ARRAY_MIN" | "LIST_MAX" | "ARRAY_MAX"
                            ) {
                                if values
                                    .iter()
                                    .any(|value| matches!(value, AdapterValue::List(_)))
                                {
                                    return Err(ExpressionError::TypeMismatch(format!(
                                        "{func_name} does not support list values"
                                    )));
                                }
                                let min = matches!(func_name.as_str(), "LIST_MIN" | "ARRAY_MIN");
                                let selected = values
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, value)| *value != &AdapterValue::Null)
                                    .reduce(|left, right| {
                                        if list_extreme_prefers_right(left.1, right.1, min) {
                                            right
                                        } else {
                                            left
                                        }
                                    })
                                    .map(|(index, _)| index);
                                let selected = selected
                                    .map(|index| {
                                        std::mem::replace(&mut values[index], AdapterValue::Null)
                                    })
                                    .unwrap_or(AdapterValue::Null);
                                return Ok(promote_list_selection(&values, selected));
                            }
                            let numeric = values
                                .iter()
                                .filter(|value| *value != &AdapterValue::Null)
                                .collect::<Vec<_>>();
                            if numeric.iter().any(|value| {
                                !matches!(value, AdapterValue::Integer(_) | AdapterValue::Float(_))
                            }) {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires numeric list values"
                                )));
                            }
                            if matches!(func_name.as_str(), "LIST_SUM" | "ARRAY_SUM")
                                && numeric
                                    .iter()
                                    .all(|value| matches!(value, AdapterValue::Integer(_)))
                            {
                                let mut sum = 0_i128;
                                for value in numeric.iter().filter_map(|value| match value {
                                    AdapterValue::Integer(value) => Some(*value),
                                    _ => None,
                                }) {
                                    sum = sum.checked_add(i128::from(value)).ok_or_else(|| {
                                        ExpressionError::EvaluationError(
                                            "LIST_SUM overflowed the 64-bit integer range"
                                                .to_string(),
                                        )
                                    })?;
                                }
                                return i64::try_from(sum).map(AdapterValue::Integer).map_err(
                                    |_| {
                                        ExpressionError::EvaluationError(
                                            "LIST_SUM overflowed the 64-bit integer range"
                                                .to_string(),
                                        )
                                    },
                                );
                            }
                            if numeric.is_empty() {
                                return Ok(AdapterValue::Null);
                            }
                            if matches!(func_name.as_str(), "LIST_MEDIAN" | "ARRAY_MEDIAN") {
                                let mut numbers = numeric
                                    .iter()
                                    .map(|value| match value {
                                        AdapterValue::Integer(value) => *value as f64,
                                        AdapterValue::Float(value) => *value,
                                        _ => 0.0,
                                    })
                                    .collect::<Vec<_>>();
                                return Ok(list_median(&mut numbers)
                                    .map_or(AdapterValue::Null, AdapterValue::Float));
                            }
                            let sum: f64 = numeric
                                .iter()
                                .map(|value| match value {
                                    AdapterValue::Integer(value) => *value as f64,
                                    AdapterValue::Float(value) => *value,
                                    _ => 0.0,
                                })
                                .sum();
                            if matches!(func_name.as_str(), "LIST_SUM" | "ARRAY_SUM") {
                                return Ok(AdapterValue::Float(sum));
                            }
                            if matches!(
                                func_name.as_str(),
                                "LIST_STD"
                                    | "ARRAY_STD"
                                    | "LIST_STDDEV_SAMP"
                                    | "ARRAY_STDDEV_SAMP"
                                    | "LIST_STDDEV_POP"
                                    | "ARRAY_STDDEV_POP"
                                    | "LIST_VAR"
                                    | "ARRAY_VAR"
                                    | "LIST_VAR_SAMP"
                                    | "ARRAY_VAR_SAMP"
                                    | "LIST_VAR_POP"
                                    | "ARRAY_VAR_POP"
                            ) {
                                let population = matches!(
                                    func_name.as_str(),
                                    "LIST_STDDEV_POP"
                                        | "ARRAY_STDDEV_POP"
                                        | "LIST_VAR_POP"
                                        | "ARRAY_VAR_POP"
                                );
                                if numeric.len() < if population { 1 } else { 2 } {
                                    return Ok(AdapterValue::Null);
                                }
                                let mean = sum / numeric.len() as f64;
                                let divisor = if population {
                                    numeric.len()
                                } else {
                                    numeric.len() - 1
                                } as f64;
                                let variance = numeric
                                    .iter()
                                    .map(|value| {
                                        let value = match value {
                                            AdapterValue::Integer(value) => *value as f64,
                                            AdapterValue::Float(value) => *value,
                                            _ => 0.0,
                                        };
                                        (value - mean).powi(2)
                                    })
                                    .sum::<f64>()
                                    / divisor;
                                let std = matches!(
                                    func_name.as_str(),
                                    "LIST_STD"
                                        | "ARRAY_STD"
                                        | "LIST_STDDEV_SAMP"
                                        | "ARRAY_STDDEV_SAMP"
                                        | "LIST_STDDEV_POP"
                                        | "ARRAY_STDDEV_POP"
                                );
                                return Ok(AdapterValue::Float(if std {
                                    variance.sqrt()
                                } else {
                                    variance
                                }));
                            }
                            Ok(AdapterValue::Float(sum / numeric.len() as f64))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_COUNT" | "ARRAY_COUNT" => {
                    if !(1..=2).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let needle = if func.args.len() == 2 {
                        Some(Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?)
                    } else {
                        None
                    };
                    match values {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) => {
                            let count = match needle {
                                Some(needle) => {
                                    let mut count = 0;
                                    for value in &values {
                                        if ValidationEvaluator::values_equal(value, &needle)? {
                                            count += 1;
                                        }
                                    }
                                    count
                                }
                                None => values
                                    .iter()
                                    .filter(|value| *value != &AdapterValue::Null)
                                    .count(),
                            };
                            Ok(AdapterValue::Integer(
                                i64::try_from(count).unwrap_or(i64::MAX),
                            ))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_HEAD" | "LIST_TAIL" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let values = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if values == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let AdapterValue::List(values) = values else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list"
                        )));
                    };
                    if count == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let count = dateadd_count(&count).ok_or_else(|| {
                        ExpressionError::TypeMismatch(format!(
                            "{func_name} count must be an integer"
                        ))
                    })?;
                    if count < 0 {
                        let dropped = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
                        return Ok(AdapterValue::List(if func_name == "LIST_HEAD" {
                            values
                        } else {
                            values.into_iter().skip(dropped).collect()
                        }));
                    }
                    let count = usize::try_from(count).map_err(|_| {
                        ExpressionError::UnsupportedOperation(format!(
                            "{func_name} count must be non-negative"
                        ))
                    })?;
                    let values = if func_name == "LIST_HEAD" {
                        values.into_iter().take(count).collect()
                    } else {
                        let start = values.len().saturating_sub(count);
                        values.into_iter().skip(start).collect()
                    };
                    Ok(AdapterValue::List(values))
                }

                "LIST_REVERSE" | "ARRAY_REVERSE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(mut values) => {
                            values.reverse();
                            Ok(AdapterValue::List(values))
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_LEN" | "ARRAY_LENGTH" | "ARRAY_SIZE" | "CARDINALITY" | "LIST_ANY_VALUE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match (func_name.as_str(), value) {
                        (_, AdapterValue::Null) => Ok(AdapterValue::Null),
                        ("LIST_ANY_VALUE", AdapterValue::List(mut values)) => {
                            let selected = values
                                .iter()
                                .position(|value| *value != AdapterValue::Null)
                                .map_or(AdapterValue::Null, |index| values.swap_remove(index));
                            Ok(promote_list_selection(&values, selected))
                        }
                        (_, AdapterValue::List(values)) => Ok(AdapterValue::Integer(
                            i64::try_from(values.len()).unwrap_or(i64::MAX),
                        )),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LIST_BOOL_AND" | "LIST_BOOL_OR" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(values) => {
                            let mut seen = false;
                            let mut result = func_name == "LIST_BOOL_AND";
                            for value in values {
                                match value {
                                    AdapterValue::Null => {}
                                    AdapterValue::Boolean(flag) => {
                                        seen = true;
                                        if func_name == "LIST_BOOL_AND" {
                                            result &= flag;
                                        } else {
                                            result |= flag;
                                        }
                                    }
                                    _ => {
                                        return Err(ExpressionError::TypeMismatch(format!(
                                            "{func_name} requires a boolean list argument"
                                        )));
                                    }
                                }
                            }
                            Ok(if seen {
                                AdapterValue::Boolean(result)
                            } else {
                                AdapterValue::Null
                            })
                        }
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a list argument"
                        ))),
                    }
                }

                "LENGTH" | "LEN" | "CHAR_LENGTH" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "LENGTH requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => {
                            Ok(AdapterValue::Integer(s.chars().count() as i64))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::List(l) => Ok(AdapterValue::Integer(l.len() as i64)),
                        AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_) => Err(ExpressionError::TypeMismatch(
                            "LENGTH requires string or list argument".to_string(),
                        )),
                    }
                }

                "UPPER" | "UCASE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "UPPER requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => Ok(AdapterValue::String(s.to_uppercase())),
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                            "UPPER requires string argument".to_string(),
                        )),
                    }
                }

                "LOWER" | "LCASE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "LOWER requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    match arg {
                        AdapterValue::String(s) => Ok(AdapterValue::String(s.to_lowercase())),
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                            "LOWER requires string argument".to_string(),
                        )),
                    }
                }

                "TRIM" | "LTRIM" | "RTRIM" => {
                    let max_args = if func_name == "TRIM" { 1 } else { 2 };
                    if func.args.is_empty() || func.args.len() > max_args {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: max_args,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let characters = if func.args.len() > 1 {
                        match Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )? {
                            AdapterValue::String(characters) => Some(characters),
                            AdapterValue::Null => return Ok(AdapterValue::Null),
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} characters must be a string"
                                )))
                            }
                        }
                    } else {
                        None
                    };
                    match value {
                        AdapterValue::String(value) => {
                            let matches = |character: char| match &characters {
                                Some(characters) => characters.contains(character),
                                None => character == ' ',
                            };
                            let trimmed = match func_name.as_str() {
                                "TRIM" => value.trim_matches(matches),
                                "LTRIM" => value.trim_start_matches(matches),
                                "RTRIM" => value.trim_end_matches(matches),
                                _ => unreachable!("branch handles only trim functions"),
                            };
                            Ok(AdapterValue::String(trimmed.to_string()))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Boolean(_)
                        | AdapterValue::Integer(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires string argument"
                        ))),
                    }
                }

                "MD5_NUMBER" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match &value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text.clone(),
                        AdapterValue::Integer(number) => number.to_string(),
                        AdapterValue::Unsigned(number) => number.to_string(),
                        AdapterValue::Unsigned128(number) => number.to_string(),
                        AdapterValue::Float(number) => native_float_text(*number),
                        AdapterValue::Boolean(flag) => flag.to_string(),
                        AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_) => native_temporal_text(&value)
                            .transpose()?
                            .unwrap_or_default(),
                        AdapterValue::Struct(_) | AdapterValue::List(_) => {
                            return Err(ExpressionError::TypeMismatch(
                                "MD5_NUMBER requires text or a scalar value".to_string(),
                            ))
                        }
                    };
                    Ok(AdapterValue::Unsigned128(crate::adapters::md5_number(
                        &text,
                    )))
                }

                "XOR" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if matches!(left, AdapterValue::Null) || matches!(right, AdapterValue::Null) {
                        return Ok(AdapterValue::Null);
                    }
                    let integer_text = |value: &AdapterValue| match value {
                        AdapterValue::Integer(number) => Some(*number),
                        AdapterValue::String(text) => parse_integer_text(text),
                        AdapterValue::Boolean(value) => Some(i64::from(*value)),
                        _ => None,
                    };
                    if (matches!(left, AdapterValue::String(_))
                        || matches!(right, AdapterValue::String(_)))
                        && !matches!(
                            left,
                            AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                        )
                        && !matches!(
                            right,
                            AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                        )
                    {
                        return match (integer_text(&left), integer_text(&right)) {
                            (Some(left), Some(right)) => Ok(AdapterValue::Integer(left ^ right)),
                            _ => Err(ExpressionError::TypeMismatch(
                                "XOR requires integer operands".to_string(),
                            )),
                        };
                    }
                    if matches!(
                        left,
                        AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                    ) || matches!(
                        right,
                        AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                    ) {
                        let wide = matches!(left, AdapterValue::Unsigned128(_))
                            || matches!(right, AdapterValue::Unsigned128(_));
                        let (Some(left), Some(right)) =
                            (adapter_unsigned(&left)?, adapter_unsigned(&right)?)
                        else {
                            return Ok(AdapterValue::Null);
                        };
                        return Ok(unsigned_result(left ^ right, wide));
                    }
                    match (left, right) {
                        (AdapterValue::Integer(left), AdapterValue::Integer(right)) => {
                            Ok(AdapterValue::Integer(left ^ right))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "XOR requires integer operands".to_string(),
                        )),
                    }
                }

                "ADD" | "SUBTRACT" | "MULTIPLY" | "DIVIDE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if func_name == "DIVIDE" {
                        if matches!(left, AdapterValue::Null) || matches!(right, AdapterValue::Null)
                        {
                            return Ok(AdapterValue::Null);
                        }
                        if matches!(
                            left,
                            AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                        ) || matches!(
                            right,
                            AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_)
                        ) {
                            let wide = matches!(left, AdapterValue::Unsigned128(_))
                                || matches!(right, AdapterValue::Unsigned128(_));
                            let (Some(left), Some(right)) =
                                (adapter_unsigned(&left)?, adapter_unsigned(&right)?)
                            else {
                                return Ok(AdapterValue::Null);
                            };
                            return Ok(match left.checked_div(right) {
                                Some(value) => unsigned_result(value, wide),
                                None => AdapterValue::Null,
                            });
                        }
                        if matches!(left, AdapterValue::Float(_))
                            || matches!(right, AdapterValue::Float(_))
                        {
                            let float = |value: &AdapterValue| match value {
                                AdapterValue::Integer(value) => Some(*value as f64),
                                AdapterValue::Unsigned(value) => Some(*value as f64),
                                AdapterValue::Unsigned128(value) => Some(*value as f64),
                                AdapterValue::Float(value) => Some(*value),
                                AdapterValue::Boolean(value) => {
                                    Some(if *value { 1.0 } else { 0.0 })
                                }
                                AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                                _ => None,
                            };
                            return Ok(match (float(&left), float(&right)) {
                                (Some(left), Some(right)) if right != 0.0 => {
                                    AdapterValue::Float(left / right)
                                }
                                _ => AdapterValue::Null,
                            });
                        }
                        let integer = |value: &AdapterValue| match value {
                            AdapterValue::Integer(value) => Some(*value),
                            AdapterValue::Unsigned(value) => i64::try_from(*value).ok(),
                            AdapterValue::Unsigned128(value) => i64::try_from(*value).ok(),
                            AdapterValue::Boolean(value) => Some(i64::from(*value)),
                            _ => None,
                        };
                        return Ok(match (integer(&left), integer(&right)) {
                            (Some(left), Some(right)) => left
                                .checked_div(right)
                                .map_or(AdapterValue::Null, AdapterValue::Integer),
                            _ => AdapterValue::Null,
                        });
                    }
                    let op = match func_name.as_str() {
                        "ADD" => sqlparser::ast::BinaryOperator::Plus,
                        "SUBTRACT" => sqlparser::ast::BinaryOperator::Minus,
                        _ => sqlparser::ast::BinaryOperator::Multiply,
                    };
                    Self::evaluate_binary_op(left, &op, right)
                }

                "LIST_TRANSFORM" | "LIST_APPLY" | "ARRAY_TRANSFORM" | "ARRAY_APPLY"
                | "LIST_FILTER" | "ARRAY_FILTER" | "LIST_REDUCE" | "ARRAY_REDUCE" => {
                    let reduce = matches!(func_name.as_str(), "LIST_REDUCE" | "ARRAY_REDUCE");
                    let max_args = if reduce { 3 } else { 2 };
                    if func.args.len() < 2 || func.args.len() > max_args {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: max_args,
                            actual: func.args.len(),
                        });
                    }
                    let list = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (parameters, body) = match &func.args[1] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(
                                sqlparser::ast::Expr::JsonAccess {
                                    left,
                                    operator: sqlparser::ast::JsonOperator::Arrow,
                                    right,
                                    ..
                                },
                            ),
                        ) => {
                            let parameters = match left.as_ref() {
                                sqlparser::ast::Expr::Identifier(identifier) => {
                                    vec![identifier.value.clone()]
                                }
                                sqlparser::ast::Expr::Tuple(items) => {
                                    let mut parameters = Vec::with_capacity(items.len());
                                    for item in items {
                                        match item {
                                            sqlparser::ast::Expr::Identifier(identifier) => {
                                                parameters.push(identifier.value.clone());
                                            }
                                            _ => {
                                                return Err(ExpressionError::SyntaxError(
                                                    "list lambda parameters must be identifiers"
                                                        .to_string(),
                                                ))
                                            }
                                        }
                                    }
                                    parameters
                                }
                                _ => {
                                    return Err(ExpressionError::SyntaxError(
                                        "list lambda parameters must be identifiers".to_string(),
                                    ))
                                }
                            };
                            (parameters, right.as_ref())
                        }
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "list function requires a lambda argument".to_string(),
                            ))
                        }
                    };
                    let expected_parameters = if reduce { 2 } else { 1 };
                    if parameters.len() != expected_parameters {
                        return Err(ExpressionError::SyntaxError(format!(
                            "{func_name} lambda needs {expected_parameters} parameter(s)"
                        )));
                    }
                    if let Some(column) = lambda_outer_column(body, &parameters) {
                        return Err(ExpressionError::UnsupportedOperation(format!(
                            "{func_name} lambda may read only its parameters, not column '{column}'"
                        )));
                    }
                    let AdapterValue::List(values) = list else {
                        return Ok(match list {
                            AdapterValue::Null => AdapterValue::Null,
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "list lambda requires a list argument".to_string(),
                                ))
                            }
                        });
                    };
                    if reduce {
                        let initial = if func.args.len() == 3 {
                            Some(Self::evaluate_with_context_at_depth(
                                function_argument(func, 2, &func_name)?,
                                row_data,
                                context,
                                depth,
                            )?)
                        } else {
                            None
                        };
                        let mut values = values.into_iter();
                        let mut accumulator = match initial {
                            Some(initial) => Some(initial),
                            None => values.next(),
                        };
                        if accumulator.is_none() {
                            return Err(ExpressionError::EvaluationError(
                                "Cannot perform list_reduce on an empty input list".to_string(),
                            ));
                        }
                        for value in values {
                            let mut row = row_data.clone();
                            row.insert(
                                parameters[0].clone(),
                                accumulator.clone().unwrap_or(AdapterValue::Null),
                            );
                            row.insert(parameters[1].clone(), value);
                            accumulator = Some(Self::evaluate_with_context_at_depth(
                                body, &row, context, depth,
                            )?);
                        }
                        return Ok(accumulator.unwrap_or(AdapterValue::Null));
                    }
                    let filter = matches!(func_name.as_str(), "LIST_FILTER" | "ARRAY_FILTER");
                    if filter
                        && matches!(
                            body,
                            sqlparser::ast::Expr::Value(sqlparser::ast::Value::Null)
                        )
                    {
                        return Err(ExpressionError::TypeMismatch(
                            "LIST_FILTER predicate must be boolean".to_string(),
                        ));
                    }
                    let mut output = Vec::with_capacity(values.len());
                    for value in values {
                        let mut row = row_data.clone();
                        row.insert(parameters[0].clone(), value.clone());
                        let evaluated =
                            Self::evaluate_with_context_at_depth(body, &row, context, depth)?;
                        if filter {
                            match evaluated {
                                AdapterValue::Boolean(true) => output.push(value),
                                AdapterValue::Boolean(false) | AdapterValue::Null => {}
                                _ => {
                                    return Err(ExpressionError::TypeMismatch(
                                        "LIST_FILTER predicate must be boolean".to_string(),
                                    ))
                                }
                            }
                        } else {
                            output.push(evaluated);
                        }
                    }
                    Ok(AdapterValue::List(output))
                }

                "HASH" => {
                    if func.args.is_empty() {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: 0,
                        });
                    }
                    let mut hash = 0_u64;
                    for index in 0..func.args.len() {
                        let argument = function_argument(func, index, &func_name)?;
                        if let sqlparser::ast::Expr::Cast {
                            data_type,
                            expr: inner,
                            ..
                        } = argument
                        {
                            if let Some((precision, scale)) = decimal_parts(data_type) {
                                let value = Self::evaluate_with_context_at_depth(
                                    inner, row_data, context, depth,
                                )?;
                                let value = match decimal_unscaled(value, scale)? {
                                    Some(unscaled) => polars::prelude::AnyValue::Decimal(
                                        unscaled, precision, scale,
                                    ),
                                    None => polars::prelude::AnyValue::Null,
                                };
                                hash = crate::engine::translator::duckdb_combine_hash(
                                    hash,
                                    crate::engine::translator::duckdb_hash_value(&value).map_err(
                                        |error| {
                                            ExpressionError::EvaluationError(format!(
                                                "HASH failed: {error}"
                                            ))
                                        },
                                    )?,
                                );
                                continue;
                            }
                        }
                        let single_precision = matches!(
                            argument,
                            sqlparser::ast::Expr::Cast {
                                data_type: sqlparser::ast::DataType::Real
                                    | sqlparser::ast::DataType::Float(_),
                                ..
                            } | sqlparser::ast::Expr::TryCast {
                                data_type: sqlparser::ast::DataType::Real
                                    | sqlparser::ast::DataType::Float(_),
                                ..
                            }
                        );
                        let value = Self::evaluate_with_context_at_depth(
                            argument, row_data, context, depth,
                        )?;
                        let mut value = printf_any_value(value)?;
                        if single_precision {
                            if let polars::prelude::AnyValue::Float64(float) = value {
                                value = polars::prelude::AnyValue::Float32(float as f32);
                            }
                        }
                        hash = crate::engine::translator::duckdb_combine_hash(
                            hash,
                            crate::engine::translator::duckdb_hash_value(&value).map_err(
                                |error| {
                                    ExpressionError::EvaluationError(format!(
                                        "HASH failed: {error}"
                                    ))
                                },
                            )?,
                        );
                    }
                    Ok(AdapterValue::Unsigned(hash))
                }

                "REPLACE" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let input = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let from = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let to = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match (input, from, to) {
                        (
                            AdapterValue::String(input),
                            AdapterValue::String(from),
                            AdapterValue::String(to),
                        ) => Ok(AdapterValue::String(if from.is_empty() {
                            input
                        } else {
                            input.replace(&from, &to)
                        })),
                        (AdapterValue::Null, _, _)
                        | (_, AdapterValue::Null, _)
                        | (_, _, AdapterValue::Null) => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(
                            "REPLACE requires string arguments".to_string(),
                        )),
                    }
                }

                "CONCAT" => {
                    if func.args.len() < 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    // Native CONCAT converts primitive arguments to text and skips NULL
                    // arguments, or concatenates list elements when any operand is a list.
                    // Every argument is still evaluated.
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::List(_)))
                    {
                        let mut output = Vec::new();
                        for value in values {
                            match value {
                                AdapterValue::List(items) => output.extend(items),
                                AdapterValue::Null => {}
                                _ => {
                                    return Err(ExpressionError::TypeMismatch(
                                        "CONCAT cannot mix lists with other values".to_string(),
                                    ));
                                }
                            }
                        }
                        return Ok(AdapterValue::List(output));
                    }
                    let mut result = String::new();
                    for value in values {
                        match value {
                            AdapterValue::String(text) => result.push_str(&text),
                            AdapterValue::Null => {}
                            AdapterValue::Integer(number) => result.push_str(&number.to_string()),
                            AdapterValue::Float(number) => {
                                result.push_str(&native_float_text(number));
                            }
                            AdapterValue::Boolean(flag) => {
                                result.push_str(if flag { "true" } else { "false" });
                            }
                            AdapterValue::Time(text) => {
                                let time = parse_validation_time(&text).ok_or_else(|| {
                                    ExpressionError::EvaluationError(format!(
                                        "CONCAT could not parse time '{text}'"
                                    ))
                                })?;
                                result.push_str(&time.format("%H:%M:%S").to_string());
                            }
                            other => match native_temporal_text(&other) {
                                Some(text) => result.push_str(&text?),
                                None => {
                                    return Err(ExpressionError::TypeMismatch(
                                        "CONCAT requires text, number, Boolean or temporal arguments".to_string(),
                                    ));
                                }
                            },
                        }
                    }
                    Ok(AdapterValue::String(result))
                }

                "SUBSTRING" | "SUBSTR" => {
                    if func.args.len() != 2 && func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let input = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let start = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let length = if func.args.len() == 3 {
                        Some(Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?)
                    } else {
                        None
                    };
                    evaluate_substring_values(input, start, length)
                }

                "REGEXP_LIKE" | "REGEX_MATCH" | "REGEXP_MATCH" | "REGEXP_MATCHES" | "RLIKE"
                | "LEVENSHTEIN" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if func_name == "LEVENSHTEIN" {
                        // Native distance is NULL for NULL or non-string operands.
                        return Ok(match (left, right) {
                            (AdapterValue::String(a), AdapterValue::String(b)) => {
                                AdapterValue::Integer(
                                    i64::try_from(levenshtein_chars(&a, &b)).unwrap_or(i64::MAX),
                                )
                            }
                            _ => AdapterValue::Null,
                        });
                    }
                    // Substring regex search; primitive patterns are matched as text like native.
                    let pattern = match right {
                        AdapterValue::String(pattern) => pattern,
                        AdapterValue::Integer(pattern) => pattern.to_string(),
                        AdapterValue::Boolean(pattern) => pattern.to_string(),
                        AdapterValue::Float(pattern) => native_float_text(pattern),
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        other => match native_temporal_text(&other) {
                            Some(text) => text?,
                            None => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} pattern must be text, a number, Boolean or temporal"
                                )));
                            }
                        },
                    };
                    match left {
                        AdapterValue::String(text) => Ok(AdapterValue::Boolean(
                            cache::cached_regex(&pattern)?.is_match(&text),
                        )),
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a string source"
                        ))),
                    }
                }

                "DATEDIFF" | "TIMESTAMPDIFF" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    // Like native SQL, the unit must be a quoted string or bare identifier.
                    let unit = match function_argument(func, 0, &func_name)? {
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(
                            text,
                        ))
                        | sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident {
                            value: text,
                            ..
                        }) => text.clone(),
                        _ => {
                            return Err(ExpressionError::UnsupportedOperation(
                                "DATEDIFF unit must be a string or identifier literal".to_string(),
                            ));
                        }
                    };
                    let start = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let end = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    datediff_values(&unit, &start, &end)
                }

                "DATE_PART" | "DATEPART" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    // The part may be a quoted literal or a bare identifier.
                    let part = match function_argument(func, 0, &func_name)? {
                        sqlparser::ast::Expr::Identifier(identifier) => identifier.value.clone(),
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(
                            text,
                        )) => text.clone(),
                        other => {
                            let part = Self::evaluate_with_context_at_depth(
                                other, row_data, context, depth,
                            )?;
                            let AdapterValue::String(part) = part else {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} part must be a text name"
                                )));
                            };
                            part
                        }
                    };
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    date_component(value, temporal_field_name(&part)?)
                }

                "IS_ALPHA" | "IS_ALPHANUMERIC" | "IS_EMAIL" | "IS_PHONE" | "IS_URL" | "IS_UUID" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let valid = match value {
                        AdapterValue::String(text) => {
                            matches_validation_text_pattern(func_name.as_str(), &text)
                        }
                        _ => false,
                    };
                    Ok(AdapterValue::Boolean(valid))
                }

                "TIMEZONE_HOUR" | "TIMEZONE_MINUTE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::DateTime(_) => Ok(AdapterValue::Integer(0)),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} expects a timestamp"
                        ))),
                    }
                }

                "TO_STRING" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    Ok(match value {
                        AdapterValue::Null => AdapterValue::Null,
                        AdapterValue::String(text) => AdapterValue::String(text),
                        AdapterValue::Integer(number) => AdapterValue::String(number.to_string()),
                        AdapterValue::Unsigned(number) => AdapterValue::String(number.to_string()),
                        AdapterValue::Unsigned128(number) => {
                            AdapterValue::String(number.to_string())
                        }
                        AdapterValue::Float(number) => {
                            AdapterValue::String(native_float_text(number))
                        }
                        AdapterValue::Boolean(flag) => AdapterValue::String(flag.to_string()),
                        AdapterValue::List(_) => {
                            return Err(ExpressionError::EvaluationError(
                                "TO_STRING cannot cast a list to text".to_string(),
                            ))
                        }
                        AdapterValue::Struct(_) => {
                            return Err(ExpressionError::EvaluationError(
                                "TO_STRING cannot cast a struct to text".to_string(),
                            ))
                        }
                        AdapterValue::Time(text) => AdapterValue::String(
                            parse_validation_time(&text)
                                .map(validation_time_text)
                                .ok_or_else(|| {
                                    ExpressionError::EvaluationError(format!(
                                        "TO_STRING could not parse time '{text}'"
                                    ))
                                })?,
                        ),
                        other => AdapterValue::String(native_temporal_text(&other).ok_or_else(
                            || {
                                ExpressionError::TypeMismatch(
                                    "TO_STRING requires a scalar value".to_string(),
                                )
                            },
                        )??),
                    })
                }

                "IS_NULL" | "IS_NOT_NULL" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let is_null = matches!(value, AdapterValue::Null);
                    Ok(AdapterValue::Boolean(if func_name == "IS_NULL" {
                        is_null
                    } else {
                        !is_null
                    }))
                }

                "UNIX_TIMESTAMP" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Date(text) => {
                            let date = parse_validation_date(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "UNIX_TIMESTAMP could not parse date '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Integer(
                                date.and_hms_opt(0, 0, 0)
                                    .ok_or_else(|| {
                                        ExpressionError::EvaluationError(
                                            "UNIX_TIMESTAMP is out of range".to_string(),
                                        )
                                    })?
                                    .and_utc()
                                    .timestamp(),
                            ))
                        }
                        AdapterValue::DateTime(text) => {
                            let value = parse_validation_datetime(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "UNIX_TIMESTAMP could not parse datetime '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Integer(value.and_utc().timestamp()))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "UNIX_TIMESTAMP does not support this value".to_string(),
                        )),
                    }
                }

                "YEAR" | "ISOYEAR" | "CENTURY" | "DECADE" | "MILLENNIUM" | "MONTH" | "DAY"
                | "DAYOFMONTH" | "DAYOFYEAR" | "DAYOFWEEK" | "WEEK" | "WEEKOFYEAR" | "QUARTER"
                | "ISODOW" | "WEEKDAY" | "HOUR" | "MINUTE" | "SECOND" | "MILLISECOND"
                | "MICROSECOND" | "NANOSECOND" | "EPOCH" | "EPOCH_MS" | "EPOCH_US" | "EPOCH_NS"
                | "JULIAN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let component = match func_name.as_str() {
                        "DAYOFMONTH" => "DAY",
                        "WEEKOFYEAR" => "WEEK",
                        _ => func_name.as_str(),
                    };
                    date_component(value, component)
                }

                "FLOOR" | "CEIL" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Integer(value) => Ok(AdapterValue::Integer(value)),
                        AdapterValue::Unsigned(value) => Ok(AdapterValue::Unsigned(value)),
                        AdapterValue::Unsigned128(value) => Ok(AdapterValue::Unsigned128(value)),
                        AdapterValue::Float(value) => {
                            Ok(AdapterValue::Float(if func_name == "FLOOR" {
                                value.floor()
                            } else {
                                value.ceil()
                            }))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires numeric argument"
                        ))),
                    }
                }

                "ROUND_EVEN" => {
                    if func.args.is_empty() || func.args.len() > 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let digits = if func.args.len() == 2 {
                        match Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )? {
                            AdapterValue::Integer(digits) => digits,
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "ROUND_EVEN precision must be an integer".to_string(),
                                ))
                            }
                        }
                    } else {
                        0
                    };
                    match cast_to_float(value, false) {
                        AdapterValue::Float(value) => {
                            let scale =
                                10_f64.powi(i32::try_from(digits.clamp(-15, 15)).unwrap_or(0));
                            Ok(AdapterValue::Float(
                                (value * scale).round_ties_even() / scale,
                            ))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(
                            "ROUND_EVEN requires numeric argument".to_string(),
                        )),
                    }
                }

                "ROUND" | "TRUNC" | "TRUNCATE" => {
                    if func.args.is_empty() || func.args.len() > 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let precision = if func.args.len() == 2 {
                        let precision = Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        match precision {
                            AdapterValue::Integer(precision) => Some(precision),
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} precision must be an integer"
                                )));
                            }
                        }
                    } else {
                        Some(0)
                    }
                    .unwrap_or(0);
                    let truncate = func_name != "ROUND";
                    if precision < 0 {
                        // `ROUND(x, -2)` rounds to hundreds, as in the SQL translator.
                        let places = u32::try_from(precision.unsigned_abs())
                            .ok()
                            .filter(|places| *places <= crate::adapters::MAX_NEGATIVE_ROUND_PLACES)
                            .ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} precision must be an integer from -18 through 15"
                                ))
                            })?;
                        return match value {
                            AdapterValue::Integer(value) => {
                                crate::adapters::round_integer_to_tens(value, places, truncate)
                                    .map(AdapterValue::Integer)
                                    .ok_or_else(|| {
                                        ExpressionError::EvaluationError(
                                            "ROUND to a negative precision overflowed BIGINT"
                                                .to_string(),
                                        )
                                    })
                            }
                            AdapterValue::Unsigned(value) => {
                                Ok(round_unsigned_to_tens(u128::from(value), places, truncate)
                                    .and_then(|rounded| u64::try_from(rounded).ok())
                                    .map_or(AdapterValue::Null, AdapterValue::Unsigned))
                            }
                            AdapterValue::Unsigned128(value) => {
                                Ok(round_unsigned_to_tens(value, places, truncate)
                                    .map_or(AdapterValue::Null, AdapterValue::Unsigned128))
                            }
                            AdapterValue::Float(value) => Ok(AdapterValue::Float(
                                crate::adapters::round_float_to_tens(value, places, truncate),
                            )),
                            AdapterValue::Null => Ok(AdapterValue::Null),
                            _ => Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires numeric argument"
                            ))),
                        };
                    }
                    if !(0..=15).contains(&precision) {
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name} precision must be an integer from -18 through 15"
                        )));
                    }
                    if !truncate {
                        if let Some(folded) = crate::decimal_fold::fold_round_function(func) {
                            if let Ok(value) = folded.parse::<f64>() {
                                return Ok(AdapterValue::Float(value));
                            }
                        }
                    }
                    match value {
                        AdapterValue::Integer(value) => Ok(AdapterValue::Integer(value)),
                        AdapterValue::Unsigned(value) => Ok(AdapterValue::Unsigned(value)),
                        AdapterValue::Unsigned128(value) => Ok(AdapterValue::Unsigned128(value)),
                        AdapterValue::Float(value) => {
                            let factor = 10_f64.powi(precision as i32);
                            let scaled = value * factor;
                            let rounded = if scaled.is_finite() {
                                // TRUNC shares ROUND's precision rules but rounds toward zero.
                                if func_name == "ROUND" {
                                    scaled.round() / factor
                                } else {
                                    scaled.trunc() / factor
                                }
                            } else {
                                value
                            };
                            Ok(AdapterValue::Float(rounded))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires numeric argument"
                        ))),
                    }
                }

                "EVEN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match cast_to_float(value, false) {
                        AdapterValue::Float(value) if value.is_finite() => {
                            let magnitude = if value == 0.0 {
                                0.0
                            } else {
                                (value.abs() / 2.0).ceil() * 2.0
                            };
                            Ok(AdapterValue::Float(magnitude.copysign(value)))
                        }
                        AdapterValue::Float(value) => Ok(AdapterValue::Float(value)),
                        other => Ok(other),
                    }
                }

                "SQRT" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Integer(value) => {
                            Ok(AdapterValue::Float((value as f64).sqrt()))
                        }
                        AdapterValue::Unsigned(value) => {
                            Ok(AdapterValue::Float((value as f64).sqrt()))
                        }
                        AdapterValue::Unsigned128(value) => {
                            Ok(AdapterValue::Float((value as f64).sqrt()))
                        }
                        AdapterValue::Float(value) => Ok(AdapterValue::Float(value.sqrt())),
                        AdapterValue::Boolean(value) => {
                            Ok(AdapterValue::Float(if value { 1.0 } else { 0.0 }))
                        }
                        AdapterValue::String(text) => Ok(text
                            .trim()
                            .parse::<f64>()
                            .map(|value| AdapterValue::Float(value.sqrt()))
                            .unwrap_or(AdapterValue::Null)),
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        other => match native_temporal_number(&other) {
                            Some(number) => Ok(AdapterValue::Float(number?.sqrt())),
                            None => Err(ExpressionError::TypeMismatch(
                                "SQRT requires numeric argument".to_string(),
                            )),
                        },
                    }
                }

                "INSTR" | "LOCATE" | "CHARINDEX" | "OCTET_LENGTH" | "BIT_LENGTH" | "ASCII"
                | "UNICODE" | "CHR" | "CHAR" | "NCHAR" | "REPEAT" | "REPLICATE" | "SPACE"
                | "CONCAT_WS" | "LPAD" | "RPAD" | "BTRIM" | "TRANSLATE" => {
                    let (min, max) = match func_name.as_str() {
                        "INSTR" | "LOCATE" | "CHARINDEX" | "REPEAT" | "REPLICATE" => (2, 2),
                        "LPAD" | "RPAD" => (2, 3),
                        "BTRIM" => (1, 2),
                        "TRANSLATE" => (3, 3),
                        "CONCAT_WS" => (1, usize::MAX),
                        _ => (1, 1),
                    };
                    if func.args.len() < min || func.args.len() > max {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: min,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    evaluate_text_utility_function(&func_name, values)
                }

                "LN" | "LOG10" | "LOG2" | "EXP" | "CBRT" | "DEGREES" | "RADIANS" | "SIN"
                | "COS" | "TAN" | "ASIN" | "ACOS" | "ATAN" | "SINH" | "COSH" | "TANH" | "ASINH"
                | "ACOSH" | "ATANH" | "COT" | "SEC" | "CSC" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    // Same Float64 coercion as SQRT (unparseable text is NULL); dates use
                    // epoch days like native casts. EXP accepts only numbers, as natively.
                    let numeric_only = func_name == "EXP";
                    let number = match value {
                        AdapterValue::Integer(value) => Some(value as f64),
                        AdapterValue::Unsigned(value) => Some(value as f64),
                        AdapterValue::Unsigned128(value) => Some(value as f64),
                        AdapterValue::Float(value) => Some(value),
                        AdapterValue::Null => None,
                        AdapterValue::Boolean(value) if !numeric_only => {
                            Some(if value { 1.0 } else { 0.0 })
                        }
                        AdapterValue::String(text) if !numeric_only => {
                            text.trim().parse::<f64>().ok()
                        }
                        ref other @ (AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_))
                            if !numeric_only =>
                        {
                            native_temporal_number(other)
                                .map(|number| number.map(Some))
                                .unwrap_or(Ok(None))?
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires numeric argument"
                            )));
                        }
                    };
                    let Some(number) = number else {
                        return Ok(AdapterValue::Null);
                    };
                    Ok(AdapterValue::Float(match func_name.as_str() {
                        "LN" => number.ln(),
                        "LOG10" => number.log10(),
                        "LOG2" => number.log2(),
                        // Native computes e^x with powf; match its rounding exactly.
                        "EXP" => std::f64::consts::E.powf(number),
                        "CBRT" => number.cbrt(),
                        "DEGREES" => number.to_degrees(),
                        "RADIANS" => number.to_radians(),
                        "SIN" => number.sin(),
                        "COS" => number.cos(),
                        "TAN" => number.tan(),
                        "ASIN" => number.asin(),
                        "ACOS" => number.acos(),
                        "ATAN" => number.atan(),
                        "ASINH" => number.asinh(),
                        "ACOSH" => number.acosh(),
                        "ATANH" => number.atanh(),
                        "SINH" => number.sinh(),
                        "COSH" => number.cosh(),
                        "TANH" => number.tanh(),
                        "COT" => 1.0 / number.tan(),
                        "SEC" => 1.0 / number.cos(),
                        _ => 1.0 / number.sin(),
                    }))
                }

                "POWER" | "POW" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let base = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let exponent = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let number = match base {
                        AdapterValue::Integer(value) => Some(value as f64),
                        AdapterValue::Unsigned(value) => Some(value as f64),
                        AdapterValue::Unsigned128(value) => Some(value as f64),
                        AdapterValue::Float(value) => Some(value),
                        AdapterValue::Boolean(value) => Some(if value { 1.0 } else { 0.0 }),
                        AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "POWER requires numeric arguments".to_string(),
                            ));
                        }
                    };
                    let exponent = match exponent {
                        AdapterValue::Integer(value) => Some(value as f64),
                        AdapterValue::Unsigned(value) => Some(value as f64),
                        AdapterValue::Unsigned128(value) => Some(value as f64),
                        AdapterValue::Float(value) => Some(value),
                        AdapterValue::Boolean(value) => Some(if value { 1.0 } else { 0.0 }),
                        AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "POWER requires numeric arguments".to_string(),
                            ));
                        }
                    };
                    match (number, exponent) {
                        (Some(number), Some(exponent)) => {
                            Ok(AdapterValue::Float(number.powf(exponent)))
                        }
                        _ => Ok(AdapterValue::Null),
                    }
                }

                "ABS" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Integer(value) => value
                            .checked_abs()
                            .map(AdapterValue::Integer)
                            .ok_or_else(|| {
                                ExpressionError::EvaluationError(
                                    "ABS cannot represent the minimum signed integer; cast the value to Float64 first".to_string(),
                                )
                            }),
                        AdapterValue::Unsigned(value) => Ok(AdapterValue::Unsigned(value)),
                        AdapterValue::Unsigned128(value) => Ok(AdapterValue::Unsigned128(value)),
                        AdapterValue::Float(value) => Ok(AdapterValue::Float(value.abs())),
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Boolean(_)
                        | AdapterValue::String(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_)
                        | AdapterValue::List(_) => Err(ExpressionError::TypeMismatch(
                            "ABS requires numeric argument".to_string(),
                        )),
                    }
                }

                "COALESCE" => {
                    if func.args.is_empty() {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: 0,
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    let Some(first) = values
                        .iter()
                        .find(|value| !matches!(value, AdapterValue::Null))
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    promote_value_to_common_type(&values, first.clone(), PromotionScope::AllValues)
                }

                "NULLIF" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(2);
                    for index in 0..2 {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    // Shared equality validates comparable types; NULL equality is unknown.
                    let equal = Self::evaluate_binary_op(
                        values[0].clone(),
                        &sqlparser::ast::BinaryOperator::Eq,
                        values[1].clone(),
                    )?;
                    if matches!(equal, AdapterValue::Boolean(true)) {
                        Ok(AdapterValue::Null)
                    } else {
                        promote_value_to_common_type(
                            &values,
                            values[0].clone(),
                            PromotionScope::AllValues,
                        )
                    }
                }

                "GREATEST" | "LEAST" => {
                    if func.args.len() < 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    // Native selection lets a later argument win ties (visible with signed zeros).
                    let operator = if func_name == "GREATEST" {
                        sqlparser::ast::BinaryOperator::GtEq
                    } else {
                        sqlparser::ast::BinaryOperator::LtEq
                    };
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    // Native finds no common type for text beside non-text values.
                    let has_text = values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::String(_)));
                    if has_text
                        && values.iter().any(|value| {
                            !matches!(value, AdapterValue::String(_) | AdapterValue::Null)
                        })
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} cannot mix text with other types"
                        )));
                    }
                    // NULL arguments are ignored; all-NULL input yields NULL.
                    let mut best: Option<&AdapterValue> = None;
                    for value in values
                        .iter()
                        .filter(|value| !matches!(value, AdapterValue::Null))
                    {
                        best = Some(match best {
                            None => value,
                            Some(current) => match Self::evaluate_binary_op(
                                value.clone(),
                                &operator,
                                current.clone(),
                            )? {
                                AdapterValue::Boolean(true) => value,
                                _ => current,
                            },
                        });
                    }
                    match best {
                        None => Ok(AdapterValue::Null),
                        Some(selected) => promote_value_to_common_type(
                            &values,
                            selected.clone(),
                            PromotionScope::AllValues,
                        ),
                    }
                }

                "MOD" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    // Same floor modulo, NULL and zero-divisor rules as `%`.
                    Self::evaluate_binary_op(left, &sqlparser::ast::BinaryOperator::Modulo, right)
                }

                "SIGN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let number = match value {
                        AdapterValue::Integer(value) => Some(value.signum() as f64),
                        AdapterValue::Unsigned(value) => Some(if value == 0 { 0.0 } else { 1.0 }),
                        AdapterValue::Unsigned128(value) => {
                            Some(if value == 0 { 0.0 } else { 1.0 })
                        }
                        AdapterValue::Float(value) => Some(value),
                        AdapterValue::Boolean(value) => Some(if value { 1.0 } else { 0.0 }),
                        AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                        AdapterValue::Null => None,
                        other => match native_temporal_number(&other) {
                            Some(number) => Some(number?),
                            None => {
                                return Err(ExpressionError::TypeMismatch(
                                    "SIGN requires a numeric argument".to_string(),
                                ));
                            }
                        },
                    };
                    Ok(match number {
                        // Native SIGN reports 1 for NaN; match it rather than inventing NULL.
                        Some(number) if number.is_nan() || number > 0.0 => AdapterValue::Integer(1),
                        Some(number) if number < 0.0 => AdapterValue::Integer(-1),
                        Some(_) => AdapterValue::Integer(0),
                        None => AdapterValue::Null,
                    })
                }

                // Same semantics as the SQL translator: every match is replaced, replacement
                // text takes `\\1` / `${1}` back-references, and a flags literal must include
                // `g` (`i` makes the match case-insensitive).
                "STRPTIME" | "TRY_STRPTIME" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let format = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if text == AdapterValue::Null || format == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let (AdapterValue::String(text), AdapterValue::String(format)) = (text, format)
                    else {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires text and a format"
                        )));
                    };
                    let time_only =
                        crate::engine::translator::strptime_format_is_time_only(&format);
                    let format = format.replace("%F", "%Y-%m-%d");
                    let mut format = crate::engine::translator::strptime_duckdb_format(&format);
                    let mut text = text;
                    // Native ignores a trailing timezone name with `%Z`; drop the
                    // format token and its alphabetic input token.
                    if format.ends_with("%Z") {
                        format.truncate(format.len() - 2);
                        format = format.trim_end().to_string();
                        if let Some((rest, zone)) = text.rsplit_once(char::is_whitespace) {
                            if !zone.is_empty()
                                && zone
                                    .chars()
                                    .all(|character| character.is_ascii_alphabetic())
                            {
                                text = rest.trim_end().to_string();
                            }
                        }
                    }
                    let week_default = if format.ends_with("%W") || format.ends_with("%V") {
                        Some(("%u", "-1"))
                    } else if format.ends_with("%U") {
                        Some(("%w", "-0"))
                    } else {
                        None
                    };
                    if let Some((weekday, day)) = week_default {
                        format = format!("{format}-{weekday}");
                        text = format!("{text}{day}");
                    }
                    let (time_input_prefix, time_format_prefix) = if time_only {
                        let has_hour = ["%H", "%h", "%I", "%i"]
                            .iter()
                            .any(|token| format.contains(token));
                        let has_minute = format.contains("%M");
                        let has_second = format.contains("%S");
                        let has_fraction = ["%f", "%6f", "%9f", "%.f"]
                            .iter()
                            .any(|token| format.contains(token));
                        let mut input = String::new();
                        let mut template = String::new();
                        if !has_hour {
                            input.push_str("00:");
                            template.push_str("%H:");
                        }
                        if !has_minute && (has_second || has_fraction) {
                            input.push_str("00:");
                            template.push_str("%M:");
                        }
                        if !has_second && has_fraction && !has_minute {
                            input.push_str("00.");
                            template.push_str("%S.");
                        }
                        (input, template)
                    } else {
                        (String::new(), String::new())
                    };
                    let has_year = ["%Y", "%y", "%G"]
                        .iter()
                        .any(|token| format.contains(token));
                    if !time_only && !has_year {
                        text = format!("1900-{text}");
                        format = format!("%Y-{format}");
                    }
                    if time_only {
                        text = format!("1900-01-01 {time_input_prefix}{text}");
                        format = format!("%Y-%m-%d {time_format_prefix}{format}");
                    }
                    let hour_default = format.ends_with("%H")
                        || format.ends_with("%I")
                        || (format.ends_with("%p")
                            && !format.contains("%M")
                            && (format.contains("%H") || format.contains("%I")));
                    if hour_default {
                        format = format!("{format}:%M");
                        text = format!("{text}:00");
                    }
                    use chrono::Timelike;
                    let moment = chrono::NaiveDateTime::parse_from_str(&text, &format)
                        .ok()
                        .or_else(|| {
                            chrono::NaiveDate::parse_from_str(&text, &format)
                                .ok()
                                .and_then(|date| date.and_hms_opt(0, 0, 0))
                        });
                    let Some(moment) = moment else {
                        if func_name == "TRY_STRPTIME" {
                            return Ok(AdapterValue::Null);
                        }
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name} could not parse '{text}' with '{format}'"
                        )));
                    };
                    let output =
                        format_epoch_timestamp(moment.and_utc().timestamp(), moment.nanosecond())
                            .ok_or_else(|| {
                            ExpressionError::EvaluationError(format!(
                                "{func_name} result is out of range"
                            ))
                        })?;
                    Ok(AdapterValue::DateTime(output))
                }

                "TO_TIMESTAMP" | "TO_DATETIME" | "FROM_UNIXTIME" => {
                    if matches!(func_name.as_str(), "TO_TIMESTAMP" | "TO_DATETIME")
                        && func.args.len() == 2
                    {
                        let text = Self::evaluate_with_context_at_depth(
                            function_argument(func, 0, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        let format = Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        let AdapterValue::String(format) = format else {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a text format"
                            )));
                        };
                        let format = if format.contains('%') {
                            format
                        } else {
                            crate::engine::translator::postgres_template_to_chrono(
                                &format, &func_name,
                            )?
                        };
                        let text = match text {
                            AdapterValue::Null => return Ok(AdapterValue::Null),
                            AdapterValue::String(text) => text,
                            _ => {
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires text input"
                                )))
                            }
                        };
                        use chrono::Timelike;
                        let moment = chrono::NaiveDateTime::parse_from_str(&text, &format)
                            .ok()
                            .or_else(|| {
                                chrono::NaiveDate::parse_from_str(&text, &format)
                                    .ok()
                                    .and_then(|date| date.and_hms_opt(0, 0, 0))
                            });
                        let moment = moment.ok_or_else(|| {
                            ExpressionError::EvaluationError(format!(
                                "{func_name} could not parse '{text}' with '{format}'"
                            ))
                        })?;
                        let output = format_epoch_timestamp(
                            moment.and_utc().timestamp(),
                            moment.nanosecond(),
                        )
                        .ok_or_else(|| {
                            ExpressionError::EvaluationError(format!(
                                "{func_name} result is out of range"
                            ))
                        })?;
                        return Ok(AdapterValue::DateTime(output));
                    }
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let seconds = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::Integer(_)
                        | AdapterValue::Float(_)
                        | AdapterValue::Boolean(_)
                            if func_name == "TO_DATETIME" =>
                        {
                            return Err(ExpressionError::TypeMismatch(
                                "TO_DATETIME requires text, a date, or a timestamp".to_string(),
                            ))
                        }
                        AdapterValue::Date(text) if func_name == "TO_DATETIME" => {
                            let date = parse_validation_date(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TO_DATETIME could not parse date '{text}'"
                                ))
                            })?;
                            return Ok(AdapterValue::DateTime(
                                date.and_hms_opt(0, 0, 0)
                                    .ok_or_else(|| {
                                        ExpressionError::EvaluationError(
                                            "TO_DATETIME result is out of range".to_string(),
                                        )
                                    })?
                                    .format("%Y-%m-%d %H:%M:%S%.6f")
                                    .to_string(),
                            ));
                        }
                        // Native reads DATE as its day count when converting to
                        // numeric seconds (TO_TIMESTAMP/FROM_UNIXTIME).
                        AdapterValue::Date(text) => {
                            let date = parse_validation_date(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TO_TIMESTAMP could not parse date '{text}'"
                                ))
                            })?;
                            date.signed_duration_since(
                                chrono::NaiveDate::from_ymd_opt(1970, 1, 1).ok_or_else(|| {
                                    ExpressionError::EvaluationError(
                                        "TO_TIMESTAMP epoch is out of range".to_string(),
                                    )
                                })?,
                            )
                            .num_days() as f64
                        }
                        // TO_DATETIME keeps a typed timestamp; the other
                        // spellings return NULL for one.
                        AdapterValue::DateTime(text) if func_name == "TO_DATETIME" => {
                            return Ok(AdapterValue::DateTime(text))
                        }
                        AdapterValue::DateTime(_) => return Ok(AdapterValue::Null),
                        AdapterValue::Time(_)
                            if matches!(func_name.as_str(), "TO_TIMESTAMP" | "FROM_UNIXTIME") =>
                        {
                            return Ok(AdapterValue::Null)
                        }
                        AdapterValue::Integer(value) => value as f64,
                        AdapterValue::Float(value) if value.is_finite() => value,
                        AdapterValue::Boolean(value) => f64::from(u8::from(value)),
                        AdapterValue::String(text) => {
                            if let Some(moment) = parse_validation_datetime(&text).or_else(|| {
                                parse_validation_date(&text)
                                    .and_then(|date| date.and_hms_opt(0, 0, 0))
                            }) {
                                use chrono::Timelike;
                                let output = format_epoch_timestamp(
                                    moment.and_utc().timestamp(),
                                    moment.nanosecond(),
                                )
                                .ok_or_else(|| {
                                    ExpressionError::EvaluationError(
                                        "TO_TIMESTAMP result is out of range".to_string(),
                                    )
                                })?;
                                return Ok(AdapterValue::DateTime(output));
                            }
                            if func_name == "TO_DATETIME" {
                                return Err(ExpressionError::TypeMismatch(
                                    "TO_DATETIME requires text, a date, or a timestamp".to_string(),
                                ));
                            }
                            text.trim().parse::<f64>().map_err(|_| {
                                ExpressionError::TypeMismatch(
                                    "TO_TIMESTAMP requires numeric seconds or a datetime string"
                                        .to_string(),
                                )
                            })?
                        }
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "TO_TIMESTAMP requires numeric seconds or a datetime string"
                                    .to_string(),
                            ))
                        }
                    };
                    if !seconds.is_finite()
                        || seconds < i64::MIN as f64 / 1_000_000.0
                        || seconds > i64::MAX as f64 / 1_000_000.0
                    {
                        return Err(ExpressionError::EvaluationError(
                            "TO_TIMESTAMP seconds are out of range".to_string(),
                        ));
                    }
                    let micros = (seconds * 1_000_000.0).round() as i64;
                    let text = format_epoch_timestamp(
                        micros.div_euclid(1_000_000),
                        (micros.rem_euclid(1_000_000) * 1_000) as u32,
                    )
                    .ok_or_else(|| {
                        ExpressionError::EvaluationError("TO_TIMESTAMP is out of range".to_string())
                    })?;
                    Ok(AdapterValue::DateTime(text))
                }

                "FORMAT_READABLE_SIZE" | "FORMATREADABLEDECIMALSIZE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let Some(bytes) = dateadd_count(&value) else {
                        return Ok(AdapterValue::Null);
                    };
                    let decimal = func_name == "FORMATREADABLEDECIMALSIZE";
                    let divisor = if decimal { 1000.0 } else { 1024.0 };
                    if (bytes.unsigned_abs() as f64) < divisor {
                        return Ok(AdapterValue::String(format!("{bytes} bytes")));
                    }
                    let negative = bytes < 0;
                    let mut value = bytes.unsigned_abs() as f64;
                    let mut unit: usize = 0;
                    while value >= divisor && unit < 5 {
                        value /= divisor;
                        unit += 1;
                    }
                    let truncated = (value * 10.0).floor() / 10.0;
                    let units = if decimal {
                        ["kB", "MB", "GB", "TB", "PB", "EB"]
                    } else {
                        ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"]
                    };
                    Ok(AdapterValue::String(format!(
                        "{}{:.1} {}",
                        if negative { "-" } else { "" },
                        truncated,
                        units[unit - 1]
                    )))
                }

                "TO_INT" | "TO_FLOAT" | "TO_NUMBER" | "TO_BOOLEAN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let target = match func_name.as_str() {
                        "TO_INT" => {
                            if let AdapterValue::String(text) = &value {
                                return Ok(text
                                    .trim()
                                    .parse::<i64>()
                                    .map_or(AdapterValue::Null, AdapterValue::Integer));
                            }
                            sqlparser::ast::DataType::BigInt(None)
                        }
                        "TO_BOOLEAN" => sqlparser::ast::DataType::Boolean,
                        _ => sqlparser::ast::DataType::Double,
                    };
                    if matches!(&value, AdapterValue::List(_) | AdapterValue::Struct(_))
                        && func_name != "TO_BOOLEAN"
                    {
                        return Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} cannot convert a collection to a numeric value"
                        )));
                    }
                    cast_adapter_value(value, &target)
                }

                "TO_TIME" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Time(text) => Ok(AdapterValue::Time(text)),
                        AdapterValue::String(text) => {
                            let text = timestamp_text_without_offset(&text);
                            parse_validation_time(text)
                                .or_else(|| {
                                    parse_validation_datetime(text).map(|value| value.time())
                                })
                                .map(|time| AdapterValue::Time(validation_time_text(time)))
                                .ok_or_else(|| {
                                    ExpressionError::EvaluationError(format!(
                                        "TO_TIME could not parse '{text}'"
                                    ))
                                })
                        }
                        AdapterValue::Date(_) => Ok(AdapterValue::Time("00:00:00".to_string())),
                        AdapterValue::DateTime(text) => parse_validation_datetime(&text)
                            .map(|value| AdapterValue::Time(validation_time_text(value.time())))
                            .ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TO_TIME could not parse '{text}'"
                                ))
                            }),
                        _ => Err(ExpressionError::TypeMismatch(
                            "TO_TIME requires text, a time, or a datetime".to_string(),
                        )),
                    }
                }

                "STR_TO_DATE" => {
                    use crate::engine::translator::{
                        mysql_date_format_kind, mysql_date_format_to_chrono, MysqlDateFormatKind,
                    };
                    use chrono::Timelike;
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let format = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let AdapterValue::String(format) = format else {
                        return Err(ExpressionError::TypeMismatch(
                            "STR_TO_DATE requires a text format".to_string(),
                        ));
                    };
                    let kind = mysql_date_format_kind(&format);
                    let format = mysql_date_format_to_chrono(&format, &func_name)?;
                    let text = match text {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "STR_TO_DATE requires text input".to_string(),
                            ))
                        }
                    };
                    let invalid = || {
                        ExpressionError::EvaluationError(
                            "STR_TO_DATE could not parse its input with the supplied format"
                                .to_string(),
                        )
                    };
                    match kind {
                        MysqlDateFormatKind::Time => {
                            chrono::NaiveTime::parse_from_str(&text, &format)
                                .map(|time| AdapterValue::Time(validation_time_text(time)))
                                .map_err(|_| invalid())
                        }
                        MysqlDateFormatKind::DateTime => {
                            let moment = chrono::NaiveDateTime::parse_from_str(&text, &format)
                                .map_err(|_| invalid())?;
                            format_epoch_timestamp(
                                moment.and_utc().timestamp(),
                                moment.nanosecond(),
                            )
                            .map(AdapterValue::DateTime)
                            .ok_or_else(invalid)
                        }
                        MysqlDateFormatKind::Date => {
                            chrono::NaiveDate::parse_from_str(&text, &format)
                                .map(|date| AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
                                .map_err(|_| invalid())
                        }
                    }
                }

                "TO_DATE" => {
                    if func.args.len() == 2 {
                        let text = Self::evaluate_with_context_at_depth(
                            function_argument(func, 0, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        let format = Self::evaluate_with_context_at_depth(
                            function_argument(func, 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        let AdapterValue::String(format) = format else {
                            return Err(ExpressionError::TypeMismatch(
                                "TO_DATE requires a text format".to_string(),
                            ));
                        };
                        let format = if format.contains('%') {
                            format
                        } else {
                            crate::engine::translator::postgres_template_to_chrono(
                                &format, "TO_DATE",
                            )?
                        };
                        let text = match text {
                            AdapterValue::Null => return Ok(AdapterValue::Null),
                            AdapterValue::String(text) => text,
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "TO_DATE requires text input".to_string(),
                                ))
                            }
                        };
                        let date = chrono::NaiveDate::parse_from_str(&text, &format)
                            .ok()
                            .or_else(|| {
                                chrono::NaiveDateTime::parse_from_str(&text, &format)
                                    .ok()
                                    .map(|value| value.date())
                            });
                        let date = date.ok_or_else(|| {
                            ExpressionError::EvaluationError(format!(
                                "TO_DATE could not parse '{text}' with '{format}'"
                            ))
                        })?;
                        return Ok(AdapterValue::Date(date.format("%Y-%m-%d").to_string()));
                    }
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Date(text) | AdapterValue::DateTime(text) => {
                            let date = parse_validation_date(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TO_DATE could not parse '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
                        }
                        AdapterValue::String(text) => {
                            let text = timestamp_text_without_offset(&text);
                            let date = parse_validation_date(text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TO_DATE could not parse '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Date(date.format("%Y-%m-%d").to_string()))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "TO_DATE requires a date, timestamp, or text".to_string(),
                        )),
                    }
                }

                "TIME_BUCKET" => {
                    if func.args.len() < 2 || func.args.len() > 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let sqlparser::ast::Expr::Interval(interval) =
                        function_argument(func, 0, &func_name)?
                    else {
                        return Err(ExpressionError::UnsupportedOperation(
                            "TIME_BUCKET bucket width must be a literal INTERVAL".to_string(),
                        ));
                    };
                    let Some(parts) = validation_interval(interval) else {
                        return Err(ExpressionError::UnsupportedOperation(
                            "TIME_BUCKET width is not supported".to_string(),
                        ));
                    };
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let origin = if func.args.len() == 3 {
                        Some(Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?)
                    } else {
                        None
                    };
                    validation_time_bucket(&parts, value, origin)
                }

                "MONTH_START" | "MONTH_END" | "WEEK_START" | "WEEK_END" | "YEAR_START"
                | "YEAR_END" | "QUARTER_START" | "QUARTER_END" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    validation_date_boundary(&func_name, value)
                }

                "MAKE_TIME" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let mut parts = Vec::with_capacity(3);
                    for index in 0..3 {
                        let value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        if value == AdapterValue::Null {
                            return Ok(AdapterValue::Null);
                        }
                        parts.push(value);
                    }
                    let hour = dateadd_count(&parts[0])
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| {
                            ExpressionError::TypeMismatch(
                                "MAKE_TIME arguments must be integers".to_string(),
                            )
                        })?;
                    let minute = dateadd_count(&parts[1])
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| {
                            ExpressionError::TypeMismatch(
                                "MAKE_TIME arguments must be integers".to_string(),
                            )
                        })?;
                    if hour > 23 || minute > 59 {
                        return Err(ExpressionError::EvaluationError(
                            "MAKE_TIME is out of range".to_string(),
                        ));
                    }
                    let seconds = make_time_seconds(&parts[2]).ok_or_else(|| {
                        ExpressionError::TypeMismatch(
                            "MAKE_TIME seconds must be numeric".to_string(),
                        )
                    })?;
                    if seconds < 0.0 {
                        return Err(ExpressionError::EvaluationError(
                            "MAKE_TIME is out of range".to_string(),
                        ));
                    }
                    let total = f64::from(hour) * 3600.0 + f64::from(minute) * 60.0 + seconds;
                    if !(0.0..86_400.0).contains(&total) {
                        return Err(ExpressionError::EvaluationError(
                            "MAKE_TIME is out of range".to_string(),
                        ));
                    }
                    let time = chrono::NaiveTime::from_num_seconds_from_midnight_opt(
                        total.trunc() as u32,
                        ((total.fract() * 1_000_000_000.0).round() as u32).min(999_999_999),
                    );
                    Ok(match time {
                        Some(time) => AdapterValue::Time(validation_time_text(time)),
                        None => {
                            return Err(ExpressionError::EvaluationError(
                                "MAKE_TIME is out of range".to_string(),
                            ))
                        }
                    })
                }

                "MAKE_DATE" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let mut parts = Vec::with_capacity(3);
                    for index in 0..3 {
                        let value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        if value == AdapterValue::Null {
                            return Ok(AdapterValue::Null);
                        }
                        parts.push(make_component_count(&value).ok_or_else(|| {
                            ExpressionError::TypeMismatch(
                                "MAKE_DATE arguments must be integers".to_string(),
                            )
                        })?);
                    }
                    let date = i32::try_from(parts[0])
                        .ok()
                        .zip(u32::try_from(parts[1]).ok())
                        .zip(u32::try_from(parts[2]).ok())
                        .and_then(|((year, month), day)| {
                            chrono::NaiveDate::from_ymd_opt(year, month, day)
                        });
                    Ok(match date {
                        Some(date) => AdapterValue::Date(date.format("%Y-%m-%d").to_string()),
                        None => {
                            return Err(ExpressionError::EvaluationError(
                                "MAKE_DATE is out of range".to_string(),
                            ))
                        }
                    })
                }

                "MAKE_TIMESTAMP" | "MAKE_TIMESTAMP_MS" | "MAKE_TIMESTAMP_NS" => {
                    if func_name == "MAKE_TIMESTAMP" && func.args.len() == 6 {
                        use chrono::Timelike;
                        let mut parts = Vec::with_capacity(6);
                        for index in 0..6 {
                            let value = Self::evaluate_with_context_at_depth(
                                function_argument(func, index, &func_name)?,
                                row_data,
                                context,
                                depth,
                            )?;
                            if value == AdapterValue::Null {
                                return Ok(AdapterValue::Null);
                            }
                            parts.push(value);
                        }
                        let integer = |index: usize| {
                            make_component_count(&parts[index]).ok_or_else(|| {
                                ExpressionError::TypeMismatch(
                                    "MAKE_TIMESTAMP arguments must be integers".to_string(),
                                )
                            })
                        };
                        let year = i32::try_from(integer(0)?).ok();
                        let month = u32::try_from(integer(1)?).ok();
                        let day = u32::try_from(integer(2)?).ok();
                        let hour = integer(3)?;
                        let minute = integer(4)?;
                        let seconds = match &parts[5] {
                            AdapterValue::Integer(value) => *value as f64,
                            AdapterValue::Float(value) if value.is_finite() => *value,
                            AdapterValue::String(text) => {
                                text.trim().parse::<f64>().map_err(|_| {
                                    ExpressionError::TypeMismatch(
                                        "MAKE_TIMESTAMP seconds must be numeric".to_string(),
                                    )
                                })?
                            }
                            _ => {
                                return Err(ExpressionError::TypeMismatch(
                                    "MAKE_TIMESTAMP seconds must be numeric".to_string(),
                                ))
                            }
                        };
                        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || seconds < 0.0
                        {
                            return Err(ExpressionError::EvaluationError(
                                "MAKE_TIMESTAMP is out of range".to_string(),
                            ));
                        }
                        let micros = (seconds * 1_000_000.0).round();
                        if !micros.is_finite()
                            || micros < i64::MIN as f64
                            || micros > i64::MAX as f64
                        {
                            return Err(ExpressionError::EvaluationError(
                                "MAKE_TIMESTAMP seconds are out of range".to_string(),
                            ));
                        }
                        let date = year.zip(month).zip(day).and_then(|((year, month), day)| {
                            chrono::NaiveDate::from_ymd_opt(year, month, day)
                        });
                        let moment = date
                            .and_then(|date| date.and_hms_opt(0, 0, 0))
                            .and_then(|moment| {
                                moment.checked_add_signed(chrono::Duration::try_hours(hour)?)
                            })
                            .and_then(|moment| {
                                moment.checked_add_signed(chrono::Duration::try_minutes(minute)?)
                            })
                            .and_then(|moment| {
                                moment.checked_add_signed(chrono::Duration::microseconds(
                                    micros as i64,
                                ))
                            });
                        let text = moment
                            .and_then(|moment| {
                                format_epoch_timestamp(
                                    moment.and_utc().timestamp(),
                                    moment.nanosecond(),
                                )
                            })
                            .ok_or_else(|| {
                                ExpressionError::EvaluationError(
                                    "MAKE_TIMESTAMP is out of range".to_string(),
                                )
                            })?;
                        return Ok(AdapterValue::DateTime(text));
                    }
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if value == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let value = dateadd_count(&value).ok_or_else(|| {
                        ExpressionError::TypeMismatch(
                            "MAKE_TIMESTAMP argument must be an integer".to_string(),
                        )
                    })?;
                    let (seconds, nanos) = match func_name.as_str() {
                        "MAKE_TIMESTAMP" => (
                            value.div_euclid(1_000_000),
                            (value.rem_euclid(1_000_000) * 1_000) as u32,
                        ),
                        "MAKE_TIMESTAMP_MS" => (
                            value.div_euclid(1_000),
                            (value.rem_euclid(1_000) * 1_000_000) as u32,
                        ),
                        _ => (
                            value.div_euclid(1_000_000_000),
                            value.rem_euclid(1_000_000_000) as u32,
                        ),
                    };
                    let text = format_epoch_timestamp(seconds, nanos).ok_or_else(|| {
                        ExpressionError::EvaluationError(
                            "MAKE_TIMESTAMP is out of range".to_string(),
                        )
                    })?;
                    Ok(AdapterValue::DateTime(text))
                }

                "TIME_TO_SEC" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Time(text) => {
                            let time = parse_validation_time(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "TIME_TO_SEC could not parse '{text}'"
                                ))
                            })?;
                            use chrono::Timelike;
                            let seconds = i64::from(time.num_seconds_from_midnight());
                            let fraction = f64::from(time.nanosecond()) / 1_000_000_000.0;
                            Ok(AdapterValue::Float(seconds as f64 + fraction))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "TIME_TO_SEC requires a time argument".to_string(),
                        )),
                    }
                }

                "SEC_TO_TIME" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let seconds = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::Integer(value) => value as f64,
                        AdapterValue::Float(value) if value.is_finite() => value,
                        AdapterValue::Boolean(value) => f64::from(u8::from(value)),
                        AdapterValue::String(text) => text.trim().parse::<f64>().map_err(|_| {
                            ExpressionError::TypeMismatch(
                                "SEC_TO_TIME requires numeric seconds".to_string(),
                            )
                        })?,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SEC_TO_TIME requires numeric seconds".to_string(),
                            ))
                        }
                    };
                    if !seconds.is_finite() || !(0.0..86_400.0).contains(&seconds) {
                        return Err(ExpressionError::EvaluationError(
                            "SEC_TO_TIME requires finite seconds whose rounded clock time is at least 0 and less than 86400 seconds".to_string(),
                        ));
                    }
                    let whole = seconds.trunc() as u32;
                    let nanos =
                        ((seconds.fract() * 1_000_000_000.0).round() as u32).min(999_999_999);
                    let time = chrono::NaiveTime::from_num_seconds_from_midnight_opt(whole, nanos)
                        .ok_or_else(|| {
                            ExpressionError::EvaluationError(
                                "SEC_TO_TIME is out of range".to_string(),
                            )
                        })?;
                    Ok(AdapterValue::Time(polars_time_text(time)))
                }

                "DATE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::Date(text) => Ok(AdapterValue::Date(text)),
                        AdapterValue::DateTime(text) => {
                            let parsed = parse_validation_datetime(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "DATE could not parse datetime '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Date(
                                parsed.date().format("%Y-%m-%d").to_string(),
                            ))
                        }
                        AdapterValue::String(text) => {
                            if let Some(parsed) = parse_validation_datetime(&text) {
                                return Ok(AdapterValue::Date(
                                    parsed.date().format("%Y-%m-%d").to_string(),
                                ));
                            }
                            let parsed = parse_validation_date(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "DATE could not parse '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::Date(parsed.format("%Y-%m-%d").to_string()))
                        }
                        _ => Err(ExpressionError::TypeMismatch(
                            "DATE requires a date, timestamp, or text argument".to_string(),
                        )),
                    }
                }

                "DATE_ADD" | "DATE_SUB" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    if let sqlparser::ast::Expr::Interval(interval) =
                        function_argument(func, 1, &func_name)?
                    {
                        let Some(parts) = validation_interval(interval) else {
                            return Err(ExpressionError::UnsupportedOperation(format!(
                                "{func_name} INTERVAL form is not supported in validation; use DATEADD('unit', count, value)"
                            )));
                        };
                        let mut value = Self::evaluate_with_context_at_depth(
                            function_argument(func, 0, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        if value == AdapterValue::Null {
                            return Ok(AdapterValue::Null);
                        }
                        for (unit, count) in parts {
                            let count = if func_name == "DATE_SUB" {
                                count.checked_neg().ok_or_else(|| {
                                    ExpressionError::EvaluationError(
                                        "DATE_SUB count overflowed".to_string(),
                                    )
                                })?
                            } else {
                                count
                            };
                            value = dateadd_interval_values(&unit, count, value)?;
                        }
                        return Ok(value);
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if value == AdapterValue::Null || count == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let count = match count {
                        AdapterValue::Integer(count) => Some(count),
                        AdapterValue::Boolean(count) => Some(i64::from(count)),
                        AdapterValue::String(text) => text.trim().parse::<i64>().ok(),
                        _ => None,
                    };
                    let Some(count) = count else {
                        return Ok(AdapterValue::Null);
                    };
                    let count = if func_name == "DATE_SUB" {
                        count.checked_neg().ok_or_else(|| {
                            ExpressionError::EvaluationError(
                                "DATE_SUB count overflowed".to_string(),
                            )
                        })?
                    } else {
                        count
                    };
                    dateadd_values("day", count, value)
                }

                "DATEADD" | "TIMESTAMPADD" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let unit = match function_argument(func, 0, &func_name)? {
                        sqlparser::ast::Expr::Identifier(identifier) => identifier.value.clone(),
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(
                            text,
                        )) => text.clone(),
                        other => {
                            let unit = Self::evaluate_with_context_at_depth(
                                other, row_data, context, depth,
                            )?;
                            let AdapterValue::String(unit) = unit else {
                                return Err(ExpressionError::TypeMismatch(
                                    "DATEADD unit must be text".to_string(),
                                ));
                            };
                            unit
                        }
                    };
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if count == AdapterValue::Null {
                        return Ok(AdapterValue::Null);
                    }
                    let Some(count) = dateadd_count(&count) else {
                        return Err(ExpressionError::TypeMismatch(
                            "DATEADD count must be an integer".to_string(),
                        ));
                    };
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    dateadd_values(&unit, count, value)
                }

                // DuckDB's DATE_DIFF(part, start, end), as native SQL: below a month both ends
                // are truncated to the unit first (a week to the day, then days / 7).
                "DATE_DIFF" | "DATESUB" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::UnsupportedOperation(
                            "DATE_DIFF/DATESUB in validation takes (part, start, end); use DATEDIFF otherwise".to_string(),
                        ));
                    }
                    let unit = match function_argument(func, 0, &func_name)? {
                        sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(
                            text,
                        ))
                        | sqlparser::ast::Expr::Identifier(sqlparser::ast::Ident {
                            value: text,
                            ..
                        }) => text.to_ascii_lowercase(),
                        _ => {
                            return Err(ExpressionError::UnsupportedOperation(
                                "DATE_DIFF unit must be a string or identifier literal".to_string(),
                            ));
                        }
                    };
                    let mut ends = Vec::with_capacity(2);
                    for index in 1..3 {
                        ends.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if matches!(ends[0], AdapterValue::Time(_))
                        || matches!(ends[1], AdapterValue::Time(_))
                    {
                        let (AdapterValue::Time(left), AdapterValue::Time(right)) =
                            (&ends[0], &ends[1])
                        else {
                            return Err(ExpressionError::TypeMismatch(
                                "DATE_DIFF requires two time values".to_string(),
                            ));
                        };
                        use chrono::Timelike;
                        let left = parse_validation_time(left).ok_or_else(|| {
                            ExpressionError::EvaluationError(
                                "DATE_DIFF could not parse time".to_string(),
                            )
                        })?;
                        let right = parse_validation_time(right).ok_or_else(|| {
                            ExpressionError::EvaluationError(
                                "DATE_DIFF could not parse time".to_string(),
                            )
                        })?;
                        let nanos = |time: chrono::NaiveTime| {
                            i128::from(time.num_seconds_from_midnight()) * 1_000_000_000
                                + i128::from(time.nanosecond())
                        };
                        let diff = nanos(right) - nanos(left);
                        let unit_nanos: i128 = match unit.trim_end_matches('s') {
                            "day" | "week" => 86_400_000_000_000,
                            "hour" => 3_600_000_000_000,
                            "minute" => 60_000_000_000,
                            "second" => 1_000_000_000,
                            "millisecond" => 1_000_000,
                            "microsecond" => 1_000,
                            "nanosecond" => 1,
                            _ => {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "DATE_DIFF unit '{unit}' is not supported for times"
                                )))
                            }
                        };
                        return Ok(AdapterValue::Integer(
                            i64::try_from(diff / unit_nanos).unwrap_or(if diff < 0 {
                                i64::MIN
                            } else {
                                i64::MAX
                            }),
                        ));
                    }
                    let singular = unit.trim_end_matches('s');
                    let truncate_to = match singular {
                        "week" | "day" => Some("day"),
                        "hour" | "minute" | "second" => Some(singular),
                        _ => None,
                    };
                    if let Some(truncate_to) = truncate_to {
                        let part = AdapterValue::String(truncate_to.to_string());
                        for end in &mut ends {
                            *end = calendar_function("DATE_TRUNC", end, Some(&part))?;
                        }
                    }
                    if singular == "week" {
                        return match datediff_values("day", &ends[0], &ends[1])? {
                            AdapterValue::Integer(days) => Ok(AdapterValue::Integer(days / 7)),
                            other => Ok(other),
                        };
                    }
                    datediff_values(&unit, &ends[0], &ends[1])
                }
                "LAST_DAY" | "DAYNAME" | "MONTHNAME" | "ERA" | "DATE_TRUNC" | "DATETRUNC"
                | "STRFTIME" | "DATE_FORMAT" | "TIME_FORMAT" | "TO_CHAR" => {
                    let expected = if matches!(
                        func_name.as_str(),
                        "DATE_TRUNC"
                            | "DATETRUNC"
                            | "STRFTIME"
                            | "DATE_FORMAT"
                            | "TIME_FORMAT"
                            | "TO_CHAR"
                    ) {
                        2
                    } else {
                        1
                    };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(expected);
                    for index in 0..expected {
                        let argument = function_argument(func, index, &func_name)?;
                        if index == 0 && matches!(func_name.as_str(), "DATE_TRUNC" | "DATETRUNC") {
                            match argument {
                                sqlparser::ast::Expr::Value(
                                    sqlparser::ast::Value::SingleQuotedString(text),
                                ) => {
                                    values.push(AdapterValue::String(text.clone()));
                                    continue;
                                }
                                sqlparser::ast::Expr::Identifier(_) => {
                                    return Err(ExpressionError::UnsupportedOperation(format!(
                                        "{func_name} argument 1 must be a literal string"
                                    )))
                                }
                                _ => {}
                            }
                        }
                        values.push(Self::evaluate_with_context_at_depth(
                            argument, row_data, context, depth,
                        )?);
                    }
                    // DATE_TRUNC takes the unit first; the others take the value first.
                    let (temporal, other) = if func_name == "DATE_TRUNC" || func_name == "DATETRUNC"
                    {
                        (&values[1], values.first())
                    } else {
                        (&values[0], values.get(1))
                    };
                    if matches!(func_name.as_str(), "DATE_FORMAT" | "TIME_FORMAT") {
                        let Some(AdapterValue::String(format)) = other else {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a text format"
                            )));
                        };
                        let format = crate::engine::translator::mysql_date_format_to_chrono(
                            format, &func_name,
                        )?;
                        let format = AdapterValue::String(format);
                        return calendar_function("STRFTIME", temporal, Some(&format));
                    }
                    if func_name == "TO_CHAR" {
                        let Some(AdapterValue::String(format)) = other else {
                            return Err(ExpressionError::TypeMismatch(
                                "TO_CHAR requires a text format".to_string(),
                            ));
                        };
                        let format = if format.contains('%') {
                            format.clone()
                        } else {
                            crate::engine::translator::postgres_template_to_chrono(
                                format, "TO_CHAR",
                            )?
                        };
                        let format = AdapterValue::String(format);
                        return calendar_function("STRFTIME", temporal, Some(&format));
                    }
                    if func_name == "STRFTIME" && !matches!(other, Some(AdapterValue::String(_))) {
                        return Err(ExpressionError::TypeMismatch(
                            "STRFTIME requires a text format".to_string(),
                        ));
                    }
                    let calendar_name = if func_name == "DATETRUNC" {
                        "DATE_TRUNC"
                    } else {
                        func_name.as_str()
                    };
                    calendar_function(calendar_name, temporal, other)
                }
                "JSON_STRUCTURE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => {
                            return Err(ExpressionError::EvaluationError(
                                "JSON_STRUCTURE expects text, got null".to_string(),
                            ))
                        }
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    let parsed =
                        serde_json::from_str::<serde_json::Value>(&text).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_STRUCTURE cannot parse JSON: {error}"
                            ))
                        })?;
                    fn structure(value: serde_json::Value) -> serde_json::Value {
                        match value {
                            serde_json::Value::Object(mut values) => {
                                for value in values.values_mut() {
                                    *value = structure(value.take());
                                }
                                serde_json::Value::Object(values)
                            }
                            serde_json::Value::Array(values) => {
                                let mut seen = Vec::new();
                                for value in values {
                                    let entry = structure(value);
                                    if !seen.contains(&entry) {
                                        seen.push(entry);
                                    }
                                }
                                serde_json::Value::Array(seen)
                            }
                            serde_json::Value::Null => {
                                serde_json::Value::String("\"NULL\"".to_string())
                            }
                            serde_json::Value::Bool(_) => {
                                serde_json::Value::String("BOOLEAN".to_string())
                            }
                            serde_json::Value::String(_) => {
                                serde_json::Value::String("VARCHAR".to_string())
                            }
                            serde_json::Value::Number(number) => serde_json::Value::String(
                                if number.is_u64() {
                                    "UBIGINT"
                                } else if number.is_i64() {
                                    "BIGINT"
                                } else {
                                    "DOUBLE"
                                }
                                .to_string(),
                            ),
                        }
                    }
                    let structure = serde_json::to_string(&structure(parsed)).map_err(|error| {
                        ExpressionError::EvaluationError(format!("JSON_STRUCTURE failed: {error}"))
                    })?;
                    Ok(AdapterValue::String(structure))
                }

                "JSON_PRETTY" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => {
                            return Err(ExpressionError::EvaluationError(
                                "JSON_PRETTY expects text, got null".to_string(),
                            ))
                        }
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    let parsed =
                        serde_json::from_str::<serde_json::Value>(&text).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_PRETTY cannot parse JSON: {error}"
                            ))
                        })?;
                    let mut bytes = Vec::new();
                    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
                    let mut serializer =
                        serde_json::Serializer::with_formatter(&mut bytes, formatter);
                    serde::Serialize::serialize(&parsed, &mut serializer).map_err(|error| {
                        ExpressionError::EvaluationError(format!("JSON_PRETTY failed: {error}"))
                    })?;
                    let output = String::from_utf8(bytes).map_err(|error| {
                        ExpressionError::EvaluationError(format!("JSON_PRETTY failed: {error}"))
                    })?;
                    Ok(AdapterValue::String(output))
                }

                "JSON_CONTAINS" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let candidate = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(value), AdapterValue::String(candidate)) =
                        (value, candidate)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    let value =
                        serde_json::from_str::<serde_json::Value>(&value).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_CONTAINS cannot parse JSON: {error}"
                            ))
                        })?;
                    let candidate =
                        serde_json::from_str::<serde_json::Value>(&candidate).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_CONTAINS cannot parse JSON: {error}"
                            ))
                        })?;
                    fn contains(value: &serde_json::Value, candidate: &serde_json::Value) -> bool {
                        if value == candidate {
                            return true;
                        }
                        match candidate {
                            serde_json::Value::Object(candidate_object) => match value {
                                serde_json::Value::Object(values) => {
                                    candidate_object.iter().all(|(key, candidate)| {
                                        values
                                            .get(key)
                                            .is_some_and(|value| contains(value, candidate))
                                    }) || values.values().any(|value| contains(value, candidate))
                                }
                                serde_json::Value::Array(values) => {
                                    values.iter().any(|value| contains(value, candidate))
                                }
                                _ => false,
                            },
                            serde_json::Value::Array(candidate) => match value {
                                serde_json::Value::Array(values) => {
                                    candidate.iter().all(|candidate| {
                                        values.iter().any(|value| contains(value, candidate))
                                    })
                                }
                                serde_json::Value::Object(values) => {
                                    candidate.iter().all(|candidate| {
                                        values.values().any(|value| contains(value, candidate))
                                    })
                                }
                                _ => false,
                            },
                            _ => match value {
                                serde_json::Value::Array(values) => {
                                    values.iter().any(|value| contains(value, candidate))
                                }
                                serde_json::Value::Object(values) => {
                                    values.values().any(|value| contains(value, candidate))
                                }
                                _ => false,
                            },
                        }
                    }
                    Ok(AdapterValue::Boolean(contains(&value, &candidate)))
                }

                "JSON_MERGE_PATCH" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let patch = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(value), AdapterValue::String(patch)) = (value, patch)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    let value =
                        serde_json::from_str::<serde_json::Value>(&value).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_MERGE_PATCH cannot parse JSON: {error}"
                            ))
                        })?;
                    let patch =
                        serde_json::from_str::<serde_json::Value>(&patch).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_MERGE_PATCH cannot parse JSON: {error}"
                            ))
                        })?;
                    fn merge(
                        target: serde_json::Value,
                        patch: serde_json::Value,
                    ) -> serde_json::Value {
                        let serde_json::Value::Object(patch) = patch else {
                            return patch;
                        };
                        let mut target = match target {
                            serde_json::Value::Object(target) => target,
                            _ => serde_json::Map::new(),
                        };
                        for (key, value) in patch {
                            if value.is_null() {
                                target.remove(&key);
                            } else {
                                let existing =
                                    target.remove(&key).unwrap_or(serde_json::Value::Null);
                                target.insert(key, merge(existing, value));
                            }
                        }
                        serde_json::Value::Object(target)
                    }
                    Ok(AdapterValue::String(
                        serde_json::to_string(&merge(value, patch)).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_MERGE_PATCH failed: {error}"
                            ))
                        })?,
                    ))
                }

                "JSON_ARRAY" | "JSON_OBJECT" => {
                    let object = func_name == "JSON_OBJECT";
                    if object && func.args.len() % 2 != 0 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    fn to_json(value: AdapterValue) -> Result<serde_json::Value> {
                        Ok(match value {
                            AdapterValue::Null => serde_json::Value::Null,
                            AdapterValue::Boolean(value) => serde_json::Value::Bool(value),
                            AdapterValue::Integer(value) => serde_json::Value::Number(value.into()),
                            AdapterValue::Unsigned(value) => {
                                serde_json::Value::Number(value.into())
                            }
                            AdapterValue::Unsigned128(value) => u64::try_from(value).map_or_else(
                                |_| serde_json::Value::String(value.to_string()),
                                |value| serde_json::Value::Number(value.into()),
                            ),
                            AdapterValue::Float(value) => serde_json::Number::from_f64(value)
                                .map_or(serde_json::Value::Null, serde_json::Value::Number),
                            AdapterValue::String(value) => serde_json::Value::String(value),
                            AdapterValue::Date(value)
                            | AdapterValue::DateTime(value)
                            | AdapterValue::Time(value) => serde_json::Value::String(value),
                            AdapterValue::Struct(_) => {
                                return Err(ExpressionError::TypeMismatch(
                                    "JSON cannot format a struct value".to_string(),
                                ))
                            }
                            AdapterValue::List(values) => serde_json::Value::Array(
                                values
                                    .into_iter()
                                    .map(to_json)
                                    .collect::<Result<Vec<_>>>()?,
                            ),
                        })
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    let json = if object {
                        let mut map = serde_json::Map::new();
                        let mut values = values.into_iter();
                        while let (Some(key), Some(value)) = (values.next(), values.next()) {
                            let key = match key {
                                AdapterValue::String(key) => key,
                                AdapterValue::Null => return Ok(AdapterValue::Null),
                                other => match cast_adapter_value(
                                    other,
                                    &sqlparser::ast::DataType::Varchar(None),
                                )? {
                                    AdapterValue::String(key) => key,
                                    _ => return Ok(AdapterValue::Null),
                                },
                            };
                            map.insert(key, to_json(value)?);
                        }
                        serde_json::Value::Object(map)
                    } else {
                        serde_json::Value::Array(
                            values
                                .into_iter()
                                .map(to_json)
                                .collect::<Result<Vec<_>>>()?,
                        )
                    };
                    Ok(AdapterValue::String(serde_json::to_string(&json).map_err(
                        |error| {
                            ExpressionError::EvaluationError(format!("{func_name} failed: {error}"))
                        },
                    )?))
                }

                "JSON_EXTRACT" | "JSON_VALUE" | "JSON_EXTRACT_STRING" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let path = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(text), AdapterValue::String(path)) = (value, path)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    let Some((current, wildcard)) = json_path_value(&text, &path, &func_name)?
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    if func_name == "JSON_EXTRACT_STRING" {
                        if current.is_null() {
                            return Ok(AdapterValue::Null);
                        }
                        return Ok(match current {
                            serde_json::Value::String(value) => AdapterValue::String(value),
                            other if wildcard => {
                                AdapterValue::String(json_spaced_array(&other).unwrap_or_default())
                            }
                            other => AdapterValue::String(serde_json::to_string(&other).map_err(
                                |error| {
                                    ExpressionError::EvaluationError(format!(
                                        "JSON_EXTRACT_STRING failed: {error}"
                                    ))
                                },
                            )?),
                        });
                    }
                    Ok(AdapterValue::String(if wildcard {
                        json_spaced_array(&current).unwrap_or_default()
                    } else {
                        serde_json::to_string(&current).map_err(|error| {
                            ExpressionError::EvaluationError(format!("{func_name} failed: {error}"))
                        })?
                    }))
                }

                "JSON_EXISTS" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let path = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(text), AdapterValue::String(path)) = (value, path)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    Ok(AdapterValue::Boolean(
                        json_path_value(&text, &path, &func_name)?.is_some(),
                    ))
                }

                "JSON_KEYS" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => {
                            return Err(ExpressionError::EvaluationError(
                                "JSON_KEYS expects text, got null".to_string(),
                            ))
                        }
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    let parsed =
                        serde_json::from_str::<serde_json::Value>(&text).map_err(|error| {
                            ExpressionError::EvaluationError(format!(
                                "JSON_KEYS cannot parse JSON: {error}"
                            ))
                        })?;
                    let keys = match parsed {
                        serde_json::Value::Object(values) => values
                            .into_iter()
                            .map(|(key, _)| AdapterValue::String(key))
                            .collect(),
                        _ => Vec::new(),
                    };
                    Ok(AdapterValue::List(keys))
                }

                "JSON_QUOTE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let quoted = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => {
                            serde_json::to_string(&text).map_err(|error| {
                                ExpressionError::EvaluationError(format!(
                                    "JSON_QUOTE failed: {error}"
                                ))
                            })?
                        }
                        AdapterValue::Integer(value) => value.to_string(),
                        AdapterValue::Unsigned(value) => value.to_string(),
                        AdapterValue::Boolean(value) => value.to_string(),
                        AdapterValue::Float(value) => serde_json::Number::from_f64(value)
                            .map_or_else(|| native_float_text(value), |number| number.to_string()),
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => {
                                serde_json::to_string(&text).map_err(|error| {
                                    ExpressionError::EvaluationError(format!(
                                        "JSON_QUOTE failed: {error}"
                                    ))
                                })?
                            }
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    Ok(AdapterValue::String(quoted))
                }

                "JSON_VALID" | "JSON_TYPE" | "JSON_ARRAY_LENGTH" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => {
                            return Err(ExpressionError::EvaluationError(format!(
                                "{func_name} expects text, got null"
                            )))
                        }
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    let parsed = serde_json::from_str::<serde_json::Value>(&text);
                    if func_name == "JSON_VALID" {
                        return Ok(AdapterValue::Boolean(parsed.is_ok()));
                    }
                    let parsed = parsed.map_err(|error| {
                        ExpressionError::EvaluationError(format!(
                            "{func_name} cannot parse '{text}': {error}"
                        ))
                    })?;
                    match func_name.as_str() {
                        "JSON_ARRAY_LENGTH" => Ok(AdapterValue::Integer(match parsed {
                            serde_json::Value::Array(values) => {
                                i64::try_from(values.len()).unwrap_or(i64::MAX)
                            }
                            _ => 0,
                        })),
                        _ => Ok(AdapterValue::String(
                            match parsed {
                                serde_json::Value::Object(_) => "OBJECT",
                                serde_json::Value::Array(_) => "ARRAY",
                                serde_json::Value::String(_) => "VARCHAR",
                                serde_json::Value::Bool(_) => "BOOLEAN",
                                serde_json::Value::Null => "NULL",
                                serde_json::Value::Number(number) => {
                                    if number.is_u64() {
                                        "UBIGINT"
                                    } else if number.is_i64() {
                                        "BIGINT"
                                    } else {
                                        "DOUBLE"
                                    }
                                }
                            }
                            .to_string(),
                        )),
                    }
                }

                "REGEXP_ESCAPE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    Ok(AdapterValue::String(regex::escape(&text)))
                }

                "TYPEOF" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let argument = function_argument(func, 0, &func_name)?;
                    if let sqlparser::ast::Expr::Cast {
                        data_type,
                        expr: inner,
                        ..
                    }
                    | sqlparser::ast::Expr::TryCast {
                        data_type,
                        expr: inner,
                        ..
                    } = argument
                    {
                        if let Some(name) = cast_type_name(data_type) {
                            let inner_depth = Self::validate_eval_frame(depth, row_data, context)?;
                            Self::evaluate_with_context_at_depth(
                                inner,
                                row_data,
                                context,
                                inner_depth,
                            )?;
                            return Ok(AdapterValue::String(name));
                        }
                    }
                    let value =
                        Self::evaluate_with_context_at_depth(argument, row_data, context, depth)?;
                    let type_name = adapter_type_name(&value);
                    Ok(AdapterValue::String(type_name))
                }

                "PARSE_FORMATTED_BYTES" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    let bytes = crate::adapters::parse_formatted_bytes(&text)
                        .map_err(ExpressionError::EvaluationError)?;
                    Ok(AdapterValue::Integer(bytes))
                }

                "HEX" | "TO_HEX" | "BIN" | "TO_BINARY" | "UNHEX" | "FROM_HEX" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    if matches!(value, AdapterValue::Null) {
                        return Ok(AdapterValue::Null);
                    }
                    let binary = matches!(func_name.as_str(), "BIN" | "TO_BINARY");
                    let decode = matches!(func_name.as_str(), "UNHEX" | "FROM_HEX");
                    if decode {
                        let AdapterValue::String(text) = value else {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires text"
                            )));
                        };
                        let text = text.trim();
                        // Native reads a leading odd nibble as a byte (for example `f` -> 0x0f).
                        let mut bytes = Vec::with_capacity(text.len().div_ceil(2));
                        for pair in text.as_bytes().rchunks(2).rev() {
                            let byte = pair.iter().try_fold(0_u8, |value, digit| {
                                let digit = match digit {
                                    b'0'..=b'9' => digit - b'0',
                                    b'a'..=b'f' => digit - b'a' + 10,
                                    b'A'..=b'F' => digit - b'A' + 10,
                                    _ => {
                                        return Err(ExpressionError::EvaluationError(format!(
                                            "{func_name} requires hexadecimal text"
                                        )))
                                    }
                                };
                                Ok(value * 16 + digit)
                            })?;
                            bytes.push(byte);
                        }
                        return String::from_utf8(bytes)
                            .map(AdapterValue::String)
                            .map_err(|_| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} decoded bytes are not valid UTF-8"
                                ))
                            });
                    }
                    let encode_text = |text: &str| {
                        let bytes = text.as_bytes();
                        let mut output =
                            String::with_capacity(bytes.len() * if binary { 8 } else { 2 });
                        for byte in bytes {
                            if binary {
                                for shift in (0..8).rev() {
                                    output.push(if byte & (1 << shift) == 0 { '0' } else { '1' });
                                }
                            } else {
                                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                                output.push(char::from(HEX[usize::from(byte >> 4)]));
                                output.push(char::from(HEX[usize::from(byte & 0x0f)]));
                            }
                        }
                        output
                    };
                    match value {
                        AdapterValue::Integer(value) => {
                            let digits = if binary {
                                if value < 0 {
                                    format!("{:064b}", value as u64)
                                } else {
                                    format!("{value:b}")
                                }
                            } else if value < 0 {
                                format!("{:016X}", value as u64)
                            } else {
                                format!("{value:X}")
                            };
                            Ok(AdapterValue::String(digits))
                        }
                        AdapterValue::Unsigned(value) => Ok(AdapterValue::String(if binary {
                            format!("{value:b}")
                        } else {
                            format!("{value:X}")
                        })),
                        AdapterValue::Unsigned128(value) => Ok(AdapterValue::String(if binary {
                            format!("{value:b}")
                        } else {
                            format!("{value:X}")
                        })),
                        AdapterValue::String(text) => Ok(AdapterValue::String(encode_text(&text))),
                        AdapterValue::Boolean(flag) => {
                            Ok(AdapterValue::String(encode_text(if flag {
                                "true"
                            } else {
                                "false"
                            })))
                        }
                        AdapterValue::Float(number) => Ok(AdapterValue::String(encode_text(
                            &native_float_text(number),
                        ))),
                        AdapterValue::Time(text) => {
                            let time = parse_validation_time(&text).ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} could not parse time '{text}'"
                                ))
                            })?;
                            Ok(AdapterValue::String(encode_text(
                                &time.format("%H:%M:%S").to_string(),
                            )))
                        }
                        other => match native_temporal_text(&other) {
                            Some(text) => Ok(AdapterValue::String(encode_text(&text?))),
                            None => Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires text, a number, Boolean or temporal value"
                            ))),
                        },
                    }
                }

                "PARSE_FILENAME" | "PARSE_DIRNAME" | "PARSE_DIRPATH" | "PARSE_PATH" => {
                    if func.args.is_empty() || func.args.len() > 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let text = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text,
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    Ok(match func_name.as_str() {
                        "PARSE_FILENAME" => AdapterValue::String(
                            crate::adapters::path_last_component(&text)
                                .unwrap_or_default()
                                .to_string(),
                        ),
                        "PARSE_DIRNAME" => {
                            AdapterValue::String(crate::adapters::parse_dirname(&text))
                        }
                        "PARSE_DIRPATH" => {
                            AdapterValue::String(crate::adapters::parse_dirpath(&text))
                        }
                        _ => AdapterValue::List(
                            crate::adapters::path_split_components(&text)
                                .into_iter()
                                .map(|part| AdapterValue::String(part.to_string()))
                                .collect(),
                        ),
                    })
                }

                "TO_BASE" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let number = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let base = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let integer = |value: &AdapterValue| match value {
                        AdapterValue::Integer(value) => Some(*value),
                        AdapterValue::Float(value) if value.is_finite() => Some(*value as i64),
                        AdapterValue::String(value) => value.trim().parse::<i64>().ok(),
                        AdapterValue::Boolean(value) => Some(i64::from(*value)),
                        AdapterValue::Null | AdapterValue::Float(_) => None,
                        _ => None,
                    };
                    let (Some(number), Some(base)) = (integer(&number), integer(&base)) else {
                        return Ok(AdapterValue::Null);
                    };
                    if number < 0 {
                        return Err(ExpressionError::EvaluationError(
                            "'to_base' number must be greater than or equal to 0".to_string(),
                        ));
                    }
                    if !(2..=36).contains(&base) {
                        return Err(ExpressionError::EvaluationError(
                            "'to_base' radix must be between 2 and 36".to_string(),
                        ));
                    }
                    let digits = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
                    let mut number = number as u64;
                    if number == 0 {
                        return Ok(AdapterValue::String("0".to_string()));
                    }
                    let mut output = Vec::new();
                    while number > 0 {
                        output.push(digits[(number % base as u64) as usize] as char);
                        number /= base as u64;
                    }
                    output.reverse();
                    Ok(AdapterValue::String(output.into_iter().collect()))
                }

                "ENCODE" | "DECODE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    match value {
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        AdapterValue::String(text) => Ok(AdapterValue::String(text)),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a text argument in validation"
                        ))),
                    }
                }

                "MD5" | "SHA1" | "SHA256" | "TO_BASE64" | "BASE64" | "FROM_BASE64"
                | "URL_ENCODE" | "URL_DECODE" | "SOUNDEX" | "NFC_NORMALIZE" | "STRIP_ACCENTS"
                | "FORMAT_BYTES" | "FORMATREADABLESIZE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    // SOUNDEX reads only text; the others read the value's text form, as native SQL.
                    if func_name == "FORMAT_BYTES" || func_name == "FORMATREADABLESIZE" {
                        return match cast_adapter_value(
                            value,
                            &sqlparser::ast::DataType::BigInt(None),
                        )? {
                            AdapterValue::Integer(bytes) => {
                                Ok(AdapterValue::String(crate::adapters::format_bytes(bytes)))
                            }
                            _ => Ok(AdapterValue::Null),
                        };
                    }
                    let text = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::String(text) => text,
                        AdapterValue::Time(text) => parse_validation_time(&text)
                            .ok_or_else(|| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} could not parse time '{text}'"
                                ))
                            })?
                            .format("%H:%M:%S")
                            .to_string(),
                        _ if func_name == "SOUNDEX" => return Ok(AdapterValue::Null),
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    Ok(match func_name.as_str() {
                        "MD5" => AdapterValue::String(crate::adapters::hex_digest(&text, false)),
                        "SHA1" => AdapterValue::String(crate::adapters::hex_sha1(&text)),
                        "SHA256" => AdapterValue::String(crate::adapters::hex_digest(&text, true)),
                        "SOUNDEX" => crate::adapters::soundex(&text)
                            .map_or(AdapterValue::Null, AdapterValue::String),
                        "BASE64" => AdapterValue::String(
                            crate::adapters::text_codec("TO_BASE64", &text).map_err(|detail| {
                                ExpressionError::EvaluationError(format!(
                                    "BASE64 cannot decode '{text}': {detail}"
                                ))
                            })?,
                        ),
                        _ => AdapterValue::String(
                            crate::adapters::text_codec(&func_name, &text).map_err(|detail| {
                                ExpressionError::EvaluationError(format!(
                                    "{func_name} cannot decode '{text}': {detail}"
                                ))
                            })?,
                        ),
                    })
                }
                "SIMILARITY_SCORE" | "FUZZY_MATCH" | "EDITDIST3" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(left), AdapterValue::String(right)) = (left, right)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    if func_name == "EDITDIST3" {
                        return Ok(AdapterValue::Integer(
                            i64::try_from(strsim::levenshtein(&left, &right)).unwrap_or(i64::MAX),
                        ));
                    }
                    let longest = left.chars().count().max(right.chars().count());
                    let similarity = if longest == 0 {
                        1.0
                    } else {
                        1.0 - strsim::levenshtein(&left, &right) as f64 / longest as f64
                    };
                    if func_name == "FUZZY_MATCH" {
                        return Ok(AdapterValue::Boolean(similarity >= 0.8));
                    }
                    Ok(AdapterValue::Float(similarity))
                }

                "JACCARD" | "HAMMING" | "MISMATCHES" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(left), AdapterValue::String(right)) = (left, right)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    if func_name == "JACCARD" {
                        if left.is_empty() || right.is_empty() {
                            return Err(ExpressionError::EvaluationError(
                                "Jaccard Function: An argument too short!".to_string(),
                            ));
                        }
                        if left == right {
                            return Ok(AdapterValue::Float(1.0));
                        }
                        let left: std::collections::HashSet<char> = left.chars().collect();
                        let right: std::collections::HashSet<char> = right.chars().collect();
                        let intersection = left.intersection(&right).count();
                        let union = left.len() + (right.len() - intersection);
                        return Ok(AdapterValue::Float(intersection as f64 / union as f64));
                    }
                    if left == right {
                        return Ok(AdapterValue::Integer(0));
                    }
                    let mut left = left.chars();
                    let mut right = right.chars();
                    let mut mismatches = 0_usize;
                    loop {
                        match (left.next(), right.next()) {
                            (Some(left), Some(right)) => mismatches += usize::from(left != right),
                            (None, None) => break,
                            _ => {
                                return Err(ExpressionError::EvaluationError(
                                    "Mismatch Function: Strings must be of equal length!"
                                        .to_string(),
                                ))
                            }
                        }
                    }
                    Ok(AdapterValue::Integer(
                        i64::try_from(mismatches).unwrap_or(i64::MAX),
                    ))
                }

                "LIST_VALUE" | "LIST_PACK" | "ARRAY_VALUE" => {
                    if func_name == "ARRAY_VALUE" && func.args.is_empty() {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: 0,
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    Ok(AdapterValue::List(values))
                }

                "GENERATE_SERIES" | "RANGE" => {
                    if !(2..=3).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    if let [AdapterValue::Integer(start), AdapterValue::Integer(stop), rest @ ..] =
                        values.as_slice()
                    {
                        let step = match rest {
                            [] => Some(1),
                            [AdapterValue::Integer(step)] => Some(*step),
                            _ => None,
                        };
                        if let Some(step) = step {
                            let inclusive = func_name == "GENERATE_SERIES";
                            let mut output = Vec::new();
                            let mut value = *start;
                            while match step.cmp(&0) {
                                std::cmp::Ordering::Greater => {
                                    if inclusive {
                                        value <= *stop
                                    } else {
                                        value < *stop
                                    }
                                }
                                std::cmp::Ordering::Less => {
                                    if inclusive {
                                        value >= *stop
                                    } else {
                                        value > *stop
                                    }
                                }
                                std::cmp::Ordering::Equal => false,
                            } {
                                if output.len() >= 1_000_000 {
                                    return Err(ExpressionError::EvaluationError(format!(
                                        "{func_name} result is too large"
                                    )));
                                }
                                output.push(AdapterValue::Integer(value));
                                let Some(next) = value.checked_add(step) else {
                                    break;
                                };
                                value = next;
                            }
                            return Ok(AdapterValue::List(output));
                        }
                    }
                    let numeric = |value: &AdapterValue| match value {
                        AdapterValue::Integer(value) => Ok(*value as f64),
                        AdapterValue::Float(value) => Ok(*value),
                        AdapterValue::String(value) => value.trim().parse::<f64>().map_err(|_| {
                            ExpressionError::TypeMismatch(format!(
                                "{func_name} arguments must be numeric"
                            ))
                        }),
                        AdapterValue::Boolean(value) => Ok(f64::from(u8::from(*value))),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} arguments must be numeric"
                        ))),
                    };
                    let start = numeric(&values[0])?;
                    let stop = numeric(&values[1])?;
                    let step = if values.len() == 3 {
                        numeric(&values[2])?
                    } else {
                        1.0
                    };
                    if !start.is_finite() || !stop.is_finite() || !step.is_finite() {
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name} arguments must be finite"
                        )));
                    }
                    if step == 0.0 {
                        return if func_name == "ARRAY_RANGE" {
                            Err(ExpressionError::EvaluationError(format!(
                                "{func_name} step must not be zero"
                            )))
                        } else {
                            // DuckDB's RANGE and GENERATE_SERIES give an empty list.
                            Ok(AdapterValue::List(Vec::new()))
                        };
                    }
                    let inclusive = func_name == "GENERATE_SERIES";
                    let mut output = Vec::new();
                    let mut value = start;
                    let within = |value: f64| {
                        if step > 0.0 {
                            if inclusive {
                                value <= stop
                            } else {
                                value < stop
                            }
                        } else if inclusive {
                            value >= stop
                        } else {
                            value > stop
                        }
                    };
                    while within(value) {
                        if output.len() >= 1_000_000 {
                            return Err(ExpressionError::EvaluationError(format!(
                                "{func_name} result is too large"
                            )));
                        }
                        output.push(AdapterValue::Float(value));
                        if inclusive && value == stop {
                            break;
                        }
                        let next = value + step;
                        if next == value {
                            return Err(ExpressionError::EvaluationError(format!("{func_name} step does not advance at the current floating-point precision")));
                        }
                        value = next;
                    }
                    Ok(AdapterValue::List(output))
                }

                "SUBSTRING_GRAPHEME" => {
                    use unicode_segmentation::UnicodeSegmentation;
                    if func.args.len() < 2 || func.args.len() > 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let start = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let length = if func.args.len() == 3 {
                        Some(Self::evaluate_with_context_at_depth(
                            function_argument(func, 2, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?)
                    } else {
                        None
                    };
                    let (AdapterValue::String(text), AdapterValue::Integer(start)) = (text, start)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    if matches!(length.as_ref(), Some(AdapterValue::Null)) {
                        return Ok(AdapterValue::Null);
                    }
                    let length_arg = match length {
                        None => None,
                        Some(AdapterValue::Integer(length)) => Some(length),
                        Some(AdapterValue::Float(length)) if length.is_finite() => {
                            Some(length as i64)
                        }
                        Some(AdapterValue::String(length)) => match length.trim().parse::<i64>() {
                            Ok(length) => Some(length),
                            Err(_) => return Ok(AdapterValue::Null),
                        },
                        Some(AdapterValue::Boolean(length)) => Some(i64::from(length)),
                        Some(AdapterValue::Float(_)) => return Ok(AdapterValue::Null),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SUBSTRING_GRAPHEME length must be an integer".to_string(),
                            ))
                        }
                    };
                    let graphemes: Vec<&str> = text.graphemes(true).collect();
                    let total = i64::try_from(graphemes.len()).unwrap_or(i64::MAX);
                    let begin = match start.cmp(&0) {
                        std::cmp::Ordering::Greater => start - 1,
                        std::cmp::Ordering::Less => total + start,
                        std::cmp::Ordering::Equal => {
                            return Ok(AdapterValue::String(String::new()))
                        }
                    };
                    let begin = begin.clamp(0, total) as usize;
                    // A negative length selects graphemes before `begin`.
                    let (begin, end) = match length_arg {
                        Some(count) if count < 0 => ((begin as i64 + count).max(0) as usize, begin),
                        Some(count) => (begin, begin.saturating_add(count as usize)),
                        None => (begin, graphemes.len()),
                    };
                    let begin = begin.min(end);
                    let end = end.min(graphemes.len()).max(begin);
                    Ok(AdapterValue::String(graphemes[begin..end].concat()))
                }

                "LENGTH_GRAPHEME" | "LEFT_GRAPHEME" | "RIGHT_GRAPHEME" => {
                    use unicode_segmentation::UnicodeSegmentation;
                    let expected = if func_name == "LENGTH_GRAPHEME" { 1 } else { 2 };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let AdapterValue::String(text) = value else {
                        return Ok(AdapterValue::Null);
                    };
                    let graphemes: Vec<&str> = text.graphemes(true).collect();
                    if func_name == "LENGTH_GRAPHEME" {
                        return Ok(AdapterValue::Integer(
                            i64::try_from(graphemes.len()).unwrap_or(i64::MAX),
                        ));
                    }
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = match count {
                        AdapterValue::Integer(count) => Some(count),
                        AdapterValue::Float(count) if count.is_finite() => Some(count as i64),
                        AdapterValue::String(count) => count.trim().parse::<i64>().ok(),
                        AdapterValue::Boolean(count) => Some(i64::from(count)),
                        AdapterValue::Null | AdapterValue::Float(_) => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} count must be an integer"
                            )))
                        }
                    };
                    let Some(count) = count else {
                        return Ok(AdapterValue::Null);
                    };
                    let length = i64::try_from(graphemes.len()).unwrap_or(i64::MAX);
                    let dropped = count.unsigned_abs().min(length as u64) as usize;
                    let selected = if count < 0 {
                        let kept = graphemes.len() - dropped;
                        if func_name == "LEFT_GRAPHEME" {
                            &graphemes[..kept]
                        } else {
                            &graphemes[dropped..]
                        }
                    } else if dropped == 0 {
                        &graphemes[0..0]
                    } else if func_name == "LEFT_GRAPHEME" {
                        if dropped <= graphemes.len() {
                            &graphemes[..dropped]
                        } else {
                            &graphemes[..]
                        }
                    } else if dropped <= graphemes.len() {
                        &graphemes[graphemes.len() - dropped..]
                    } else {
                        &graphemes[..]
                    };
                    Ok(AdapterValue::String(selected.concat()))
                }

                "EQUI_WIDTH_BINS" => {
                    if func.args.len() != 4 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 4,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(4);
                    for index in 0..4 {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    let integer = values[0..2]
                        .iter()
                        .all(|value| matches!(value, AdapterValue::Integer(_)));
                    let number = |value: &AdapterValue| match value {
                        AdapterValue::Integer(value) => Ok(*value as f64),
                        AdapterValue::Float(value) => Ok(*value),
                        AdapterValue::String(value) => value.trim().parse::<f64>().map_err(|_| {
                            ExpressionError::TypeMismatch(
                                "EQUI_WIDTH_BINS bounds must be numeric".to_string(),
                            )
                        }),
                        _ => Err(ExpressionError::TypeMismatch(
                            "EQUI_WIDTH_BINS bounds must be numeric".to_string(),
                        )),
                    };
                    let bins = match values[2] {
                        AdapterValue::Integer(bins) => bins,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "EQUI_WIDTH_BINS bins must be an integer".to_string(),
                            ))
                        }
                    };
                    let nice = match values[3] {
                        AdapterValue::Boolean(nice) => nice,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "EQUI_WIDTH_BINS nice flag must be a Boolean".to_string(),
                            ))
                        }
                    };
                    if integer {
                        let bins = crate::engine::translator::equi_width_bins_integer(
                            match values[0] {
                                AdapterValue::Integer(value) => value,
                                _ => unreachable!(),
                            },
                            match values[1] {
                                AdapterValue::Integer(value) => value,
                                _ => unreachable!(),
                            },
                            bins,
                            nice,
                        )
                        .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?;
                        Ok(AdapterValue::List(
                            bins.into_iter().map(AdapterValue::Integer).collect(),
                        ))
                    } else {
                        let bins = crate::engine::translator::equi_width_bins_double(
                            number(&values[0])?,
                            number(&values[1])?,
                            bins,
                            nice,
                        )
                        .map_err(|error| ExpressionError::EvaluationError(error.to_string()))?;
                        Ok(AdapterValue::List(
                            bins.into_iter().map(AdapterValue::Float).collect(),
                        ))
                    }
                }

                "BAR" => {
                    if !(3..=4).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    let number = |value: &AdapterValue| match value {
                        AdapterValue::Integer(value) => Ok(*value as f64),
                        AdapterValue::Float(value) => Ok(*value),
                        AdapterValue::String(value) => value.trim().parse::<f64>().map_err(|_| {
                            ExpressionError::TypeMismatch(
                                "BAR arguments must be numeric".to_string(),
                            )
                        }),
                        AdapterValue::Boolean(value) => Ok(f64::from(u8::from(*value))),
                        _ => Err(ExpressionError::TypeMismatch(
                            "BAR arguments must be numeric".to_string(),
                        )),
                    };
                    let value = number(&values[0])?;
                    let minimum = number(&values[1])?;
                    let maximum = number(&values[2])?;
                    let width = if values.len() == 4 {
                        match &values[3] {
                            AdapterValue::Integer(width) => *width,
                            AdapterValue::Float(width) if width.is_finite() => *width as i64,
                            AdapterValue::String(width) => width.trim().parse::<i64>().unwrap_or(0),
                            _ => 0,
                        }
                    } else {
                        80
                    };
                    if width < 1 {
                        return Err(ExpressionError::EvaluationError(
                            "Max bar width must be >= 1".to_string(),
                        ));
                    }
                    const BLOCKS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];
                    let width = usize::try_from(width).map_err(|_| {
                        ExpressionError::EvaluationError("Max bar width is too large".to_string())
                    })?;
                    let fraction = if maximum > minimum {
                        ((value - minimum) / (maximum - minimum)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let exact = fraction * width as f64;
                    let full = exact.floor() as usize;
                    let partial = (((exact - full as f64) * 8.0).floor() as usize).min(7);
                    let mut bar = String::new();
                    bar.extend(std::iter::repeat_n('█', full.min(width)));
                    if partial > 0 && full < width {
                        bar.push(BLOCKS[partial - 1]);
                    }
                    bar.extend(std::iter::repeat_n(
                        ' ',
                        width.saturating_sub(bar.chars().count()),
                    ));
                    Ok(AdapterValue::String(bar))
                }

                "CONSTANT_OR_NULL" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let constant = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    Ok(if matches!(constant, AdapterValue::Null) {
                        AdapterValue::Null
                    } else {
                        value
                    })
                }

                "ERROR" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let message = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let message = match message {
                        AdapterValue::String(text) => text,
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        other => match cast_adapter_value(
                            other,
                            &sqlparser::ast::DataType::Varchar(None),
                        )? {
                            AdapterValue::String(text) => text,
                            _ => return Ok(AdapterValue::Null),
                        },
                    };
                    Err(ExpressionError::EvaluationError(message))
                }

                "DAMERAU_LEVENSHTEIN" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let left = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let right = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let (AdapterValue::String(left), AdapterValue::String(right)) = (left, right)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    Ok(AdapterValue::Integer(
                        i64::try_from(strsim::damerau_levenshtein(&left, &right))
                            .unwrap_or(i64::MAX),
                    ))
                }

                "FACTORIAL" | "WIDTH_BUCKET" | "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY" => {
                    let expected = match func_name.as_str() {
                        "FACTORIAL" => 1,
                        "WIDTH_BUCKET" => 4,
                        _ => 2,
                    };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(expected);
                    for index in 0..expected {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if func_name != "WIDTH_BUCKET"
                        && values
                            .iter()
                            .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    let text = |value: &AdapterValue| match cast_adapter_value(
                        value.clone(),
                        &sqlparser::ast::DataType::Varchar(None),
                    )? {
                        AdapterValue::String(text) => Ok(text),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires text arguments"
                        ))),
                    };
                    // Numeric text is trimmed and parsed, as native SQL; other text is NULL.
                    let float = |value: &AdapterValue| match value {
                        AdapterValue::Null => Ok(None),
                        AdapterValue::Integer(number) => Ok(Some(*number as f64)),
                        AdapterValue::Unsigned(number) => Ok(Some(*number as f64)),
                        AdapterValue::Unsigned128(number) => Ok(Some(*number as f64)),
                        AdapterValue::Float(number) => Ok(Some(*number)),
                        AdapterValue::Boolean(value) => Ok(Some(if *value { 1.0 } else { 0.0 })),
                        AdapterValue::String(text) => Ok(text.trim().parse::<f64>().ok()),
                        other => native_temporal_number(other)
                            .map(|number| number.map(Some))
                            .unwrap_or_else(|| {
                                Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires numeric arguments"
                                )))
                            }),
                    };
                    match func_name.as_str() {
                        "JARO_WINKLER_SIMILARITY" | "JARO_SIMILARITY" => {
                            let winkler = func_name == "JARO_WINKLER_SIMILARITY";
                            let left = match &values[0] {
                                AdapterValue::String(value) => std::borrow::Cow::Borrowed(value.as_str()),
                                other => std::borrow::Cow::Owned(text(other)?),
                            };
                            let right = match &values[1] {
                                AdapterValue::String(value) => std::borrow::Cow::Borrowed(value.as_str()),
                                other => std::borrow::Cow::Owned(text(other)?),
                            };
                            Ok(AdapterValue::Float(crate::adapters::jaro_similarity(&left, &right, winkler)))
                        }
                        "FACTORIAL" => match &values[0] {
                            AdapterValue::Float(number) => match cast_adapter_value(AdapterValue::Float(*number), &sqlparser::ast::DataType::BigInt(None))? {
                                AdapterValue::Integer(number) => crate::adapters::factorial(number)
                                    .map(AdapterValue::Integer)
                                    .map_err(ExpressionError::EvaluationError),
                                _ => Err(ExpressionError::TypeMismatch(
                                    "FACTORIAL requires a finite number within the signed 64-bit integer range".to_string()
                                )),
                            },
                            AdapterValue::Boolean(value) => crate::adapters::factorial(i64::from(*value))
                                .map(AdapterValue::Integer)
                                .map_err(ExpressionError::EvaluationError),
                            AdapterValue::Integer(number) => crate::adapters::factorial(*number)
                                .map(AdapterValue::Integer)
                                .map_err(ExpressionError::EvaluationError),
                            AdapterValue::Unsigned(number) => crate::adapters::factorial(i64::try_from(*number).unwrap_or(i64::MAX))
                                .map(AdapterValue::Integer)
                                .map_err(ExpressionError::EvaluationError),
                            AdapterValue::String(text) => text.parse::<i64>()
                                .map_err(|_| ExpressionError::TypeMismatch("FACTORIAL requires an integer argument".to_string()))
                                .and_then(|number| crate::adapters::factorial(number).map_err(ExpressionError::EvaluationError))
                                .map(AdapterValue::Integer),
                            AdapterValue::Unsigned128(number) => match i64::try_from(*number) {
                                Ok(number) => crate::adapters::factorial(number)
                                    .map(AdapterValue::Integer)
                                    .map_err(ExpressionError::EvaluationError),
                                Err(_) => Err(ExpressionError::EvaluationError(format!(
                                    "FACTORIAL({number}) needs 0 through 20"
                                ))),
                            },
                            other => match native_temporal_integer(other) {
                                Some(number) => number
                                    .and_then(|number| crate::adapters::factorial(number).map_err(ExpressionError::EvaluationError))
                                    .map(AdapterValue::Integer),
                                None => Err(ExpressionError::TypeMismatch("FACTORIAL requires an integer argument".to_string())),
                            },
                        },
                        _ => {
                            let invalid_count = || ExpressionError::TypeMismatch(
                                "WIDTH_BUCKET count must convert to a signed 64-bit integer".to_string()
                            );
                            let count = match &values[3] {
                                AdapterValue::Null => Ok(None),
                                AdapterValue::Integer(count) => Ok(Some(*count)),
                                AdapterValue::Unsigned(count) => i64::try_from(*count).map(Some).map_err(|_| invalid_count()),
                                AdapterValue::Unsigned128(count) => i64::try_from(*count).map(Some).map_err(|_| invalid_count()),
                                AdapterValue::Boolean(count) => Ok(Some(i64::from(*count))),
                                AdapterValue::Float(count) => match cast_adapter_value(AdapterValue::Float(*count), &sqlparser::ast::DataType::BigInt(None))? {
                                    AdapterValue::Integer(count) => Ok(Some(count)),
                                    _ => Err(invalid_count()),
                                },
                                AdapterValue::String(count) => count.parse::<i64>().map(Some).map_err(|_| invalid_count()),
                                other => native_temporal_integer(other)
                                    .map(|count| count.map(Some))
                                    .unwrap_or_else(|| Err(invalid_count())),
                            }?;
                            let (Some(x), Some(low), Some(high), Some(count)) = (float(&values[0])?, float(&values[1])?, float(&values[2])?, count) else {
                                return Ok(AdapterValue::Null);
                            };
                            crate::adapters::width_bucket(x, low, high, count)
                                .map(AdapterValue::Integer)
                                .map_err(|message| ExpressionError::EvaluationError(message.to_string()))
                        }
                    }
                }
                "PRINTF" => {
                    let format = match func.args.first() {
                        Some(sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::Value(
                                sqlparser::ast::Value::SingleQuotedString(format),
                            )),
                        )) => format.clone(),
                        _ => {
                            return Err(ExpressionError::UnsupportedOperation(
                                "PRINTF argument 1 must be a literal string".to_string(),
                            ))
                        }
                    };
                    let conversions = crate::engine::polars_translator::printf_conversions(
                        &format,
                        func.args.len().saturating_sub(1),
                    )?;
                    let mut values = Vec::with_capacity(conversions.len());
                    for (index, _conversion) in conversions.iter().enumerate() {
                        let value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index + 1, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        values.push(printf_any_value(value)?);
                    }
                    Ok(
                        crate::engine::polars_translator::printf_row(&format, &values)?
                            .map_or(AdapterValue::Null, AdapterValue::String),
                    )
                }
                "FORMAT" => {
                    let format = match func.args.first() {
                        Some(sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(sqlparser::ast::Expr::Value(
                                sqlparser::ast::Value::SingleQuotedString(format),
                            )),
                        )) => format.clone(),
                        _ => {
                            return Err(ExpressionError::UnsupportedOperation(
                                "FORMAT argument 1 must be a literal string".to_string(),
                            ))
                        }
                    };
                    let mut values = Vec::with_capacity(func.args.len().saturating_sub(1));
                    for index in 1..func.args.len() {
                        let value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                        // Temporal values format as their native text.
                        values.push(printf_any_value(value)?);
                    }
                    Ok(
                        crate::engine::polars_translator::format_row(&format, &values)?
                            .map_or(AdapterValue::Null, AdapterValue::String),
                    )
                }
                "GAMMA" | "LGAMMA" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let value = match value {
                        AdapterValue::Null => return Ok(AdapterValue::Null),
                        AdapterValue::Integer(value) => value as f64,
                        AdapterValue::Float(value) => value,
                        AdapterValue::String(value) => {
                            value.trim().parse::<f64>().map_err(|_| {
                                ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires a numeric argument"
                                ))
                            })?
                        }
                        AdapterValue::Boolean(value) => f64::from(u8::from(value)),
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a numeric argument"
                            )))
                        }
                    };
                    if value == 0.0 {
                        return Err(ExpressionError::EvaluationError(format!(
                            "{func_name}: cannot take gamma of zero"
                        )));
                    }
                    Ok(AdapterValue::Float(if func_name == "GAMMA" {
                        libm::tgamma(value)
                    } else {
                        libm::lgamma(value)
                    }))
                }

                "LOG" => {
                    if func.args.is_empty() || func.args.len() > 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(func.args.len());
                    for index in 0..func.args.len() {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    let number = |value: &AdapterValue| match value {
                        AdapterValue::Integer(number) => Ok(*number as f64),
                        AdapterValue::Unsigned(number) => Ok(*number as f64),
                        AdapterValue::Unsigned128(number) => Ok(*number as f64),
                        AdapterValue::Float(number) => Ok(*number),
                        AdapterValue::String(text) => text.trim().parse::<f64>().map_err(|_| {
                            ExpressionError::TypeMismatch(
                                "LOG requires numeric arguments".to_string(),
                            )
                        }),
                        _ => Err(ExpressionError::TypeMismatch(
                            "LOG requires numeric arguments".to_string(),
                        )),
                    };
                    Ok(AdapterValue::Float(if values.len() == 1 {
                        number(&values[0])?.log10()
                    } else {
                        number(&values[1])?.ln() / number(&values[0])?.ln()
                    }))
                }

                "PI" | "ATAN2" | "FMOD" | "NEXTAFTER" | "ISNAN" | "ISFINITE" | "ISINF"
                | "SIGNBIT" | "GCD" | "LCM" | "BIT_COUNT" | "NVL2" => {
                    let expected = match func_name.as_str() {
                        "PI" => 0,
                        "ISNAN" | "ISFINITE" | "ISINF" | "SIGNBIT" | "BIT_COUNT" => 1,
                        "NVL2" => 3,
                        _ => 2,
                    };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(expected);
                    for index in 0..expected {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    if func_name == "NVL2" {
                        // NVL2(value, if_not_null, if_null).
                        let mut values = values.into_iter();
                        let first = values.next().unwrap_or(AdapterValue::Null);
                        let present = values.next().unwrap_or(AdapterValue::Null);
                        let absent = values.next().unwrap_or(AdapterValue::Null);
                        return Ok(if matches!(first, AdapterValue::Null) {
                            absent
                        } else {
                            present
                        });
                    }
                    if !matches!(
                        func_name.as_str(),
                        "ATAN2" | "FMOD" | "NEXTAFTER" | "GCD" | "LCM"
                    ) && values
                        .iter()
                        .any(|value| matches!(value, AdapterValue::Null))
                    {
                        return Ok(AdapterValue::Null);
                    }
                    let float = |value: &AdapterValue| -> Result<Option<f64>> {
                        Ok(match value {
                            AdapterValue::Integer(number) => Some(*number as f64),
                            AdapterValue::Unsigned(number) => Some(*number as f64),
                            AdapterValue::Unsigned128(number) => Some(*number as f64),
                            AdapterValue::Float(number) => Some(*number),
                            AdapterValue::Boolean(value) => Some(if *value { 1.0 } else { 0.0 }),
                            AdapterValue::String(text) => text.trim().parse::<f64>().ok(),
                            AdapterValue::Null => None,
                            _ => {
                                if let Some(number) = native_temporal_number(value) {
                                    return number.map(Some);
                                }
                                return Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires numeric arguments"
                                )));
                            }
                        })
                    };
                    let integer = |value: &AdapterValue| {
                        match value {
                        AdapterValue::Integer(number) => Ok(*number),
                        AdapterValue::Boolean(value) => Ok(i64::from(*value)),
                        AdapterValue::Float(number) => match cast_adapter_value(AdapterValue::Float(*number), &sqlparser::ast::DataType::BigInt(None))? {
                            AdapterValue::Integer(number) => Ok(number),
                            _ => Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires a finite number within the signed 64-bit integer range"
                            ))),
                        },
                        AdapterValue::String(text) => text.parse::<i64>().map_err(|_| {
                            ExpressionError::TypeMismatch(format!("{func_name} requires integer arguments"))
                        }),
                        _ => native_temporal_integer(value).unwrap_or_else(|| {
                            Err(ExpressionError::TypeMismatch(format!("{func_name} requires integer arguments")))
                        }),
                    }
                    };
                    match func_name.as_str() {
                        "PI" => Ok(AdapterValue::Float(std::f64::consts::PI)),
                        "ATAN2" | "FMOD" | "NEXTAFTER" => {
                            let (Some(left), Some(right)) = (float(&values[0])?, float(&values[1])?) else {
                                return Ok(AdapterValue::Null);
                            };
                            Ok(AdapterValue::Float(crate::adapters::float_binary(&func_name, left, right)))
                        }
                        "ISNAN" => Ok(float(&values[0])?.map_or(AdapterValue::Null, |value| AdapterValue::Boolean(value.is_nan()))),
                        "ISFINITE" => Ok(float(&values[0])?.map_or(AdapterValue::Null, |value| AdapterValue::Boolean(value.is_finite()))),
                        "ISINF" => Ok(float(&values[0])?.map_or(AdapterValue::Null, |value| AdapterValue::Boolean(value.is_infinite()))),
                        "SIGNBIT" => Ok(float(&values[0])?.map_or(AdapterValue::Null, |value| AdapterValue::Boolean(value < 0.0 || (value.is_nan() && value.is_sign_negative())))),
                        "BIT_COUNT" => Ok(AdapterValue::Integer(match &values[0] {
                            AdapterValue::Boolean(value) => i64::from(*value),
                            AdapterValue::Float(number) => match cast_adapter_value(AdapterValue::Float(*number), &sqlparser::ast::DataType::BigInt(None))? {
                                AdapterValue::Integer(number) => i64::from(number.count_ones()),
                                _ => return Err(ExpressionError::TypeMismatch(
                                    "BIT_COUNT requires a finite number within the signed 64-bit integer range".to_string()
                                )),
                            },
                            AdapterValue::Unsigned(number) => i64::from(number.count_ones()),
                            AdapterValue::Unsigned128(number) => i64::from(number.count_ones()),
                            AdapterValue::String(text) => i64::from(text.parse::<i64>().map_err(|_| {
                                ExpressionError::TypeMismatch("BIT_COUNT requires integer arguments".to_string())
                            })?.count_ones()),
                            AdapterValue::Integer(number) => i64::from(number.count_ones()),
                            other => i64::from(match native_temporal_integer(other) {
                                Some(number) => number?,
                                None => integer(other)?,
                            }.count_ones()),
                        })),
                        _ => {
                            if matches!(
                                (&values[0], &values[1]),
                                (AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_), _)
                                    | (_, AdapterValue::Unsigned(_) | AdapterValue::Unsigned128(_))
                            ) {
                                return unsigned_gcd_lcm(&values[0], &values[1], func_name == "LCM");
                            }
                            let operand = |value: &AdapterValue| match value {
                                AdapterValue::Null => Ok(None),
                                other => integer(other).map(Some),
                            };
                            let (Some(left), Some(right)) = (operand(&values[0])?, operand(&values[1])?) else {
                                return Ok(AdapterValue::Null);
                            };
                            let (mut a, mut b) = (left.unsigned_abs(), right.unsigned_abs());
                            while b != 0 {
                                (a, b) = (b, a % b);
                            }
                            let gcd = a;
                            let result = if func_name == "GCD" {
                                gcd
                            } else {
                                // GCD is 0 only when both are 0, and then LCM is 0.
                                match left.unsigned_abs().checked_div(gcd) {
                                    None => 0,
                                    Some(quotient) => quotient.checked_mul(right.unsigned_abs()).ok_or_else(|| {
                                        ExpressionError::EvaluationError("LCM overflowed the 64-bit integer range".to_string())
                                    })?,
                                }
                            };
                            i64::try_from(result)
                                .map(AdapterValue::Integer)
                                .map_err(|_| ExpressionError::EvaluationError(format!("{func_name} overflowed the 64-bit integer range")))
                        }
                    }
                }
                "REGEXP_REPLACE" | "REGEX_REPLACE" => {
                    if !(3..=4).contains(&func.args.len()) {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let flags = if func.args.len() == 4 {
                        match function_argument(func, 3, &func_name)? {
                            sqlparser::ast::Expr::Value(
                                sqlparser::ast::Value::SingleQuotedString(flags),
                            ) => Some(flags.as_str()),
                            _ => {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                "{func_name} flags must be a string literal such as 'g' or 'gi'"
                            )))
                            }
                        }
                    } else {
                        None
                    };
                    let mut values = [AdapterValue::Null, AdapterValue::Null, AdapterValue::Null];
                    for (index, value) in values.iter_mut().enumerate() {
                        *value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                    }
                    let insensitive = match flags {
                        None => false,
                        Some(flags) => {
                            if let Some(flag) =
                                flags.chars().find(|flag| !matches!(flag, 'g' | 'i' | 'c'))
                            {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{func_name} flag '{flag}' is not supported; use 'g', optionally with 'i' or 'c'"
                                )));
                            }
                            if !flags.contains('g') {
                                return Err(ExpressionError::UnsupportedOperation(format!(
                                    "{func_name} replaces every match; add the 'g' flag ('{flags}g') to say so"
                                )));
                            }
                            flags
                                .rfind('i')
                                .is_some_and(|i| flags.rfind('c').is_none_or(|c| i > c))
                        }
                    };
                    match (&values[0], &values[1], &values[2]) {
                        (
                            AdapterValue::String(text),
                            AdapterValue::String(pattern),
                            AdapterValue::String(replacement),
                        ) => {
                            let insensitive_pattern;
                            let pattern = if insensitive {
                                insensitive_pattern = format!("(?i){pattern}");
                                insensitive_pattern.as_str()
                            } else {
                                pattern.as_str()
                            };
                            let regex = cache::cached_regex(pattern)?;
                            let replaced = regex.replace_all(
                                text,
                                crate::adapters::postgres_replacement(replacement).as_ref(),
                            );
                            Ok(AdapterValue::String(replaced.into_owned()))
                        }
                        (AdapterValue::Null, _, _)
                        | (_, AdapterValue::Null, _)
                        | (_, _, AdapterValue::Null) => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires text arguments"
                        ))),
                    }
                }
                // The first match's group (0 = whole match), NULL when nothing matches.
                "REGEXP_EXTRACT" | "REGEX_EXTRACT" | "REGEXP_SUBSTR" => {
                    let valid_arity = if func_name == "REGEXP_SUBSTR" {
                        func.args.len() == 2
                    } else {
                        (2..=3).contains(&func.args.len())
                    };
                    if !valid_arity {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: if func_name == "REGEXP_SUBSTR" { 2 } else { 3 },
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let pattern = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let group = if func.args.len() == 3 {
                        crate::adapters::literal_signed_i64(function_argument(func, 2, &func_name)?)
                            .and_then(|group| usize::try_from(group).ok())
                            .ok_or_else(|| {
                                ExpressionError::TypeMismatch(format!(
                                "{func_name} capture group must be a literal non-negative integer"
                            ))
                            })?
                    } else {
                        0
                    };
                    match (&text, &pattern) {
                        (AdapterValue::String(text), AdapterValue::String(pattern)) => {
                            let regex = cache::cached_regex(pattern)?;
                            Ok(regex
                                .captures(text)
                                .and_then(|captures| captures.get(group))
                                .map_or(AdapterValue::Null, |found| {
                                    AdapterValue::String(found.as_str().to_string())
                                }))
                        }
                        (AdapterValue::Null, _) | (_, AdapterValue::Null) => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires text arguments"
                        ))),
                    }
                }

                "LEFT" | "RIGHT" => {
                    if func.args.len() != 2 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 2,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    // Native casts the count to Int64 (floats truncate, numeric text parses)
                    // and rejects negative counts.
                    let count = match count {
                        AdapterValue::Integer(count) => Some(count),
                        AdapterValue::Float(count) if count.is_finite() => {
                            Some(count.trunc() as i64)
                        }
                        AdapterValue::String(text) => {
                            Some(text.trim().parse::<i64>().map_err(|_| {
                                ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires an integer count"
                                ))
                            })?)
                        }
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(format!(
                                "{func_name} requires an integer count"
                            )));
                        }
                    };
                    // DuckDB's negative count keeps all but |count| characters.
                    match (text, count) {
                        (AdapterValue::String(text), Some(count)) => Ok(AdapterValue::String(
                            sql_left_right(&text, count, func_name == "LEFT"),
                        )),
                        (AdapterValue::String(_) | AdapterValue::Null, _) => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(format!(
                            "{func_name} requires a string argument"
                        ))),
                    }
                }

                "REVERSE" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    match Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )? {
                        AdapterValue::String(text) => {
                            if text.chars().nth(1).is_none() {
                                return Ok(AdapterValue::String(text));
                            }
                            let mut reversed = String::with_capacity(text.len());
                            reversed.extend(text.chars().rev());
                            Ok(AdapterValue::String(reversed))
                        }
                        AdapterValue::Null => Ok(AdapterValue::Null),
                        _ => Err(ExpressionError::TypeMismatch(
                            "REVERSE requires a string argument".to_string(),
                        )),
                    }
                }

                "NVL" | "IFNULL" | "IF" | "IFF" | "IIF" | "STARTS_WITH" | "ENDS_WITH"
                | "CONTAINS" => {
                    let expected = if matches!(func_name.as_str(), "IF" | "IFF" | "IIF") {
                        3
                    } else {
                        2
                    };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = Vec::with_capacity(expected);
                    for index in 0..expected {
                        values.push(Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?);
                    }
                    match func_name.as_str() {
                        // Two-argument COALESCE spellings.
                        "NVL" | "IFNULL" => match values
                            .iter()
                            .find(|value| !matches!(value, AdapterValue::Null))
                        {
                            None => Ok(AdapterValue::Null),
                            Some(first) => promote_value_to_common_type(
                                &values,
                                first.clone(),
                                PromotionScope::AllValues,
                            ),
                        },
                        "IF" | "IFF" | "IIF" => {
                            let selected = match &values[0] {
                                AdapterValue::Boolean(true) => values[1].clone(),
                                AdapterValue::Boolean(false) | AdapterValue::Null => {
                                    values[2].clone()
                                }
                                // Native casts numeric conditions to Boolean: nonzero is true.
                                AdapterValue::Integer(value) => {
                                    if *value != 0 {
                                        values[1].clone()
                                    } else {
                                        values[2].clone()
                                    }
                                }
                                AdapterValue::Unsigned(value) => {
                                    if *value != 0 {
                                        values[1].clone()
                                    } else {
                                        values[2].clone()
                                    }
                                }
                                AdapterValue::Unsigned128(value) => {
                                    if *value != 0 {
                                        values[1].clone()
                                    } else {
                                        values[2].clone()
                                    }
                                }
                                AdapterValue::Float(value) => {
                                    if *value != 0.0 {
                                        values[1].clone()
                                    } else {
                                        values[2].clone()
                                    }
                                }
                                _ => {
                                    return Err(ExpressionError::TypeMismatch(format!(
                                        "{func_name} condition must be Boolean"
                                    )));
                                }
                            };
                            if matches!(selected, AdapterValue::Null) {
                                Ok(selected)
                            } else {
                                let literal_condition = Self::is_constant_condition(
                                    function_argument(func, 0, &func_name)?,
                                );
                                let branches = &values[1..];
                                let has_time = branches
                                    .iter()
                                    .any(|value| matches!(value, AdapterValue::Time(_)));
                                let has_numeric = branches.iter().any(|value| {
                                    matches!(
                                        value,
                                        AdapterValue::Integer(_)
                                            | AdapterValue::Unsigned(_)
                                            | AdapterValue::Unsigned128(_)
                                            | AdapterValue::Float(_)
                                    )
                                });
                                let has_text = branches
                                    .iter()
                                    .any(|value| matches!(value, AdapterValue::String(_)));
                                // Native leaves TIME/numeric IF branches uncoerced.
                                if literal_condition && has_time && has_numeric && !has_text {
                                    Ok(selected)
                                } else {
                                    let scope = if literal_condition {
                                        PromotionScope::SelectedValue
                                    } else {
                                        PromotionScope::AllValues
                                    };
                                    promote_value_to_common_type(branches, selected, scope)
                                }
                            }
                        }
                        _ => {
                            if func_name == "CONTAINS" {
                                if let AdapterValue::List(items) = &values[0] {
                                    if matches!(values[1], AdapterValue::Null) {
                                        return Ok(AdapterValue::Null);
                                    }
                                    if matches!(values[1], AdapterValue::List(_)) {
                                        return Err(ExpressionError::TypeMismatch(
                                            "CONTAINS needle must not be a list".to_string(),
                                        ));
                                    }
                                    let mut found = false;
                                    for item in items
                                        .iter()
                                        .filter(|item| !matches!(item, AdapterValue::Null))
                                    {
                                        if Self::values_equal(item, &values[1])? {
                                            found = true;
                                            break;
                                        }
                                    }
                                    return Ok(AdapterValue::Boolean(found));
                                }
                            }
                            // Native coerces primitive patterns to text; match its spellings.
                            let pattern = match &values[1] {
                                AdapterValue::String(pattern) => Some(pattern.clone()),
                                AdapterValue::Integer(pattern) => Some(pattern.to_string()),
                                AdapterValue::Boolean(pattern) => Some(pattern.to_string()),
                                AdapterValue::Float(pattern) => Some(native_float_text(*pattern)),
                                AdapterValue::Null => None,
                                other => match native_temporal_text(other) {
                                    Some(text) => Some(text?),
                                    None => {
                                        return Err(ExpressionError::TypeMismatch(format!(
                                            "{func_name} pattern must be text, a number, Boolean or temporal"
                                        )));
                                    }
                                },
                            };
                            match (&values[0], pattern) {
                                (AdapterValue::String(text), Some(pattern)) => {
                                    Ok(AdapterValue::Boolean(match func_name.as_str() {
                                        "STARTS_WITH" => text.starts_with(pattern.as_str()),
                                        "ENDS_WITH" => text.ends_with(pattern.as_str()),
                                        _ => text.contains(pattern.as_str()),
                                    }))
                                }
                                (AdapterValue::String(_) | AdapterValue::Null, _) => {
                                    Ok(AdapterValue::Null)
                                }
                                _ => Err(ExpressionError::TypeMismatch(format!(
                                    "{func_name} requires a string source"
                                ))),
                            }
                        }
                    }
                }

                "SUBSTRING_INDEX" => {
                    if func.args.len() != 3 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 3,
                            actual: func.args.len(),
                        });
                    }
                    let text = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let delimiter = Self::evaluate_with_context_at_depth(
                        function_argument(func, 1, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = Self::evaluate_with_context_at_depth(
                        function_argument(func, 2, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let count = match count {
                        AdapterValue::Integer(count) => Some(count),
                        AdapterValue::Unsigned(count) => {
                            Some(i64::try_from(count).map_err(|_| {
                                ExpressionError::EvaluationError(
                                    "SUBSTRING_INDEX count exceeds the signed 64-bit integer range"
                                        .to_string(),
                                )
                            })?)
                        }
                        AdapterValue::Unsigned128(count) => {
                            Some(i64::try_from(count).map_err(|_| {
                                ExpressionError::EvaluationError(
                                    "SUBSTRING_INDEX count exceeds the signed 64-bit integer range"
                                        .to_string(),
                                )
                            })?)
                        }
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SUBSTRING_INDEX count must be an integer or NULL".to_string(),
                            ))
                        }
                    };
                    let text = match text {
                        AdapterValue::String(text) => Some(text),
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SUBSTRING_INDEX source must be text or NULL".to_string(),
                            ))
                        }
                    };
                    let delimiter = match delimiter {
                        AdapterValue::String(delimiter) => Some(delimiter),
                        AdapterValue::Null => None,
                        _ => {
                            return Err(ExpressionError::TypeMismatch(
                                "SUBSTRING_INDEX delimiter must be text or NULL".to_string(),
                            ))
                        }
                    };
                    let (Some(text), Some(delimiter), Some(count)) = (text, delimiter, count)
                    else {
                        return Ok(AdapterValue::Null);
                    };
                    if count == 0 || delimiter.is_empty() {
                        return Ok(AdapterValue::String(String::new()));
                    }
                    let mut matches = text.match_indices(&delimiter);
                    let limit = usize::try_from(count.unsigned_abs()).unwrap_or(usize::MAX);
                    let boundary = if count > 0 {
                        matches.nth(limit - 1)
                    } else {
                        matches
                            .clone()
                            .count()
                            .checked_sub(limit)
                            .and_then(|position| matches.nth(position))
                    };
                    let Some((boundary, _)) = boundary else {
                        return Ok(AdapterValue::String(text));
                    };
                    if count > 0 {
                        Ok(AdapterValue::String(text[..boundary].to_string()))
                    } else {
                        let start = boundary + delimiter.len();
                        Ok(AdapterValue::String(text[start..].to_string()))
                    }
                }

                "STRPOS" | "SPLIT_PART" | "INITCAP" => {
                    let expected = match func_name.as_str() {
                        "STRPOS" => 2,
                        "SPLIT_PART" => 3,
                        _ => 1,
                    };
                    if func.args.len() != expected {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected,
                            actual: func.args.len(),
                        });
                    }
                    let mut values = [AdapterValue::Null, AdapterValue::Null, AdapterValue::Null];
                    for (index, value) in values.iter_mut().take(expected).enumerate() {
                        *value = Self::evaluate_with_context_at_depth(
                            function_argument(func, index, &func_name)?,
                            row_data,
                            context,
                            depth,
                        )?;
                    }
                    evaluate_text_search_function(&func_name, &values[..expected])
                }

                "IS_DATE" | "IS_DATETIME" | "IS_BOOLEAN" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let value = Self::evaluate_with_context_at_depth(
                        function_argument(func, 0, &func_name)?,
                        row_data,
                        context,
                        depth,
                    )?;
                    let matches = match (func_name.as_str(), value) {
                        ("IS_DATE", AdapterValue::Date(_) | AdapterValue::DateTime(_)) => true,
                        ("IS_DATE", AdapterValue::String(text)) => {
                            let text = timestamp_text_without_offset(&text).trim_end();
                            let date = crate::adapters::iso_timestamp_date(text).unwrap_or(text);
                            chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
                        }
                        ("IS_DATETIME", AdapterValue::DateTime(_)) => true,
                        ("IS_DATETIME", AdapterValue::String(text)) => {
                            let text = timestamp_text_without_offset(&text).trim_end();
                            chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").is_ok()
                                || chrono::NaiveDateTime::parse_from_str(
                                    text,
                                    "%Y-%m-%d %H:%M:%S%.f",
                                )
                                .is_ok()
                        }
                        ("IS_BOOLEAN", AdapterValue::Boolean(_)) => true,
                        ("IS_BOOLEAN", AdapterValue::Integer(value)) => value == 0 || value == 1,
                        ("IS_BOOLEAN", AdapterValue::Unsigned(value)) => value == 0 || value == 1,
                        ("IS_BOOLEAN", AdapterValue::Unsigned128(value)) => {
                            value == 0 || value == 1
                        }
                        ("IS_BOOLEAN", AdapterValue::Float(value)) => value == 0.0 || value == 1.0,
                        ("IS_BOOLEAN", AdapterValue::String(text)) => {
                            const SPELLINGS: [&str; 10] =
                                ["true", "yes", "1", "y", "t", "false", "no", "0", "n", "f"];
                            let text = text.trim();
                            SPELLINGS
                                .iter()
                                .any(|spelling| text.eq_ignore_ascii_case(spelling))
                        }
                        _ => false,
                    };
                    Ok(AdapterValue::Boolean(matches))
                }

                "IS_NUMERIC" => {
                    if func.args.len() != 1 {
                        return Err(ExpressionError::InvalidArgumentCount {
                            function: func_name.clone(),
                            expected: 1,
                            actual: func.args.len(),
                        });
                    }
                    let arg_expr = match &func.args[0] {
                        sqlparser::ast::FunctionArg::Unnamed(
                            sqlparser::ast::FunctionArgExpr::Expr(expr),
                        ) => expr,
                        _ => {
                            return Err(ExpressionError::SyntaxError(
                                "IS_NUMERIC requires a simple expression argument".to_string(),
                            ));
                        }
                    };
                    let arg =
                        Self::evaluate_with_context_at_depth(arg_expr, row_data, context, depth)?;
                    let is_numeric = match arg {
                        AdapterValue::Integer(_)
                        | AdapterValue::Unsigned(_)
                        | AdapterValue::Unsigned128(_)
                        | AdapterValue::Float(_) => true,
                        AdapterValue::String(s) => s
                            .trim()
                            .parse::<f64>()
                            .is_ok_and(|number| number.is_finite()),
                        AdapterValue::Null
                        | AdapterValue::Boolean(_)
                        | AdapterValue::Date(_)
                        | AdapterValue::DateTime(_)
                        | AdapterValue::Time(_)
                        | AdapterValue::Struct(_)
                        | AdapterValue::List(_) => false,
                    };
                    Ok(AdapterValue::Boolean(is_numeric))
                }

                _ => Err(ExpressionError::UnsupportedOperation(format!(
                    "Function {func_name} not supported in validation"
                ))),
            }
        }
    }
}
