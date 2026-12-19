// Pure SQL INTERVAL parsing helpers.

fn interval_unit_name(unit: &str) -> Option<String> {
    let lowered = unit.to_ascii_lowercase();
    let canonical = match lowered.as_str() {
        "year" | "years" => "year",
        "month" | "months" => "month",
        "week" | "weeks" => "week",
        "day" | "days" => "day",
        "hour" | "hours" => "hour",
        "minute" | "minutes" => "minute",
        "second" | "seconds" => "second",
        "millisecond" | "milliseconds" | "ms" | "msec" => "millisecond",
        "microsecond" | "microseconds" | "us" | "usec" => "microsecond",
        "nanosecond" | "nanoseconds" | "ns" => "nanosecond",
        _ => return None,
    };
    Some(canonical.to_string())
}

fn interval_leading_unit(field: &sqlparser::ast::DateTimeField) -> Option<&'static str> {
    if matches!(field, sqlparser::ast::DateTimeField::Year) {
        Some("year")
    } else if matches!(field, sqlparser::ast::DateTimeField::Month) {
        Some("month")
    } else if matches!(field, sqlparser::ast::DateTimeField::Week) {
        Some("week")
    } else if matches!(field, sqlparser::ast::DateTimeField::Day) {
        Some("day")
    } else if matches!(field, sqlparser::ast::DateTimeField::Hour) {
        Some("hour")
    } else if matches!(field, sqlparser::ast::DateTimeField::Minute) {
        Some("minute")
    } else if matches!(field, sqlparser::ast::DateTimeField::Second) {
        Some("second")
    } else if matches!(
        field,
        sqlparser::ast::DateTimeField::Millisecond | sqlparser::ast::DateTimeField::Milliseconds
    ) {
        Some("millisecond")
    } else if matches!(
        field,
        sqlparser::ast::DateTimeField::Microsecond | sqlparser::ast::DateTimeField::Microseconds
    ) {
        Some("microsecond")
    } else {
        None
    }
}

fn validation_interval(interval: &sqlparser::ast::Interval) -> Option<Vec<(String, i64)>> {
    if let Some(field) = interval.leading_field.as_ref() {
        let unit = interval_leading_unit(field)?;
        let amount = if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::Number(text, _)) =
            interval.value.as_ref()
        {
            text.trim().parse::<i64>().ok()?
        } else if let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) =
            interval.value.as_ref()
        {
            text.trim().parse::<i64>().ok()?
        } else {
            return None;
        };
        if amount < 0 {
            return None;
        }
        return Some(vec![(unit.to_string(), amount)]);
    }
    let sqlparser::ast::Expr::Value(sqlparser::ast::Value::SingleQuotedString(text)) =
        interval.value.as_ref()
    else {
        return None;
    };
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() % 2 != 0 {
        return None;
    }
    let pair_count = tokens.len() / 2;
    let mut parts = Vec::with_capacity(pair_count);
    let mut idx: usize = 0;
    while idx < tokens.len() {
        let amount = tokens[idx].parse::<i64>().ok()?;
        if amount < 0 {
            return None;
        }
        let unit = interval_unit_name(tokens[idx.saturating_add(1)])?;
        parts.push((unit, amount));
        idx = idx.saturating_add(2);
    }
    debug_assert_eq!(parts.len(), pair_count);
    debug_assert_eq!(idx, tokens.len());
    Some(parts)
}
