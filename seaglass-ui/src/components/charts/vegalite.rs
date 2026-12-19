//! Deterministic Vega-Lite v5 JSON export and `Promote Brush to Filter` predicate generation.

const VEGA_LITE_SCHEMA_URL: &str = "https://vega.github.io/schema/vega-lite/v5.json";
const MAX_PREDICATE_CLAUSES: usize = 3;
const ESTIMATED_CATEGORY_CHARS: usize = 16;

/// Build deterministic Vega-Lite v5 JSON for any of the 6 supported chart types.
pub fn build_vega_lite_json(
    spec: &super::model::ChartSpec,
    series: &super::model::ChartSeriesData,
) -> String {
    let values = build_vega_values(spec.kind, series);
    let encoding = build_vega_encoding(spec);
    let doc = serde_json::json!({
        "$schema": VEGA_LITE_SCHEMA_URL,
        "title": spec.title,
        "mark": spec.kind.vega_lite_mark(),
        "data": { "values": values },
        "encoding": encoding,
    });
    match serde_json::to_string_pretty(&doc) {
        Ok(text) => text,
        Err(_) => "{}".to_string(),
    }
}

/// Convert an active `ChartBrushState` into a typed SQL + Nickel `Filter` predicate.
pub fn promote_brush_to_filter_predicate(
    brush: &super::model::ChartBrushState,
) -> Option<super::model::PromotedFilterPredicate> {
    debug_assert!(MAX_PREDICATE_CLAUSES > 0);
    if !brush.is_active {
        return None;
    }
    let column = brush.column.trim();
    if column.is_empty() {
        return None;
    }
    let quoted_col = quote_sql_identifier(column);
    let mut sql_parts = Vec::with_capacity(MAX_PREDICATE_CLAUSES);
    if let Some(min_v) = brush.min_value {
        if !min_v.is_finite() {
            return None;
        }
        sql_parts.push(format!("{quoted_col} >= {min_v}"));
    }
    if let Some(max_v) = brush.max_value {
        if !max_v.is_finite() {
            return None;
        }
        sql_parts.push(format!("{quoted_col} <= {max_v}"));
    }
    if !brush.categories.is_empty() {
        let list = build_sql_category_list(&brush.categories);
        sql_parts.push(format!("{quoted_col} IN ({list})"));
    }
    if sql_parts.is_empty() {
        return None;
    }
    debug_assert_ne!(sql_parts.len(), 0);
    let predicate_sql = sql_parts.join(" AND ");
    let escaped_col = escape_nickel_string(column);
    let escaped_sql = escape_nickel_string(&predicate_sql);
    let nickel_snippet =
        format!("{{ type = 'Filter, column = \"{escaped_col}\", predicate = \"{escaped_sql}\" }}");
    Some(super::model::PromotedFilterPredicate {
        column: column.to_string(),
        min_value: brush.min_value,
        max_value: brush.max_value,
        categories: brush.categories.clone(),
        predicate_sql,
        nickel_snippet,
    })
}

fn build_sql_category_list(categories: &[String]) -> String {
    let cap = categories.len().saturating_mul(ESTIMATED_CATEGORY_CHARS);
    let mut list = String::with_capacity(cap);
    for (idx, cat) in categories.iter().enumerate() {
        if idx > 0 {
            list.push_str(", ");
        }
        list.push('\'');
        for ch in cat.chars() {
            if ch == '\'' {
                list.push_str("''");
            } else if !ch.is_control() {
                list.push(ch);
            }
        }
        list.push('\'');
    }
    list
}

fn build_vega_values(
    kind: super::model::ChartKind,
    series: &super::model::ChartSeriesData,
) -> serde_json::Value {
    let serialized = match kind {
        super::model::ChartKind::Histogram | super::model::ChartKind::Bar => {
            serde_json::to_value(series.bins.as_slice())
        }
        super::model::ChartKind::Line | super::model::ChartKind::Scatter => {
            serde_json::to_value(series.points.as_slice())
        }
        super::model::ChartKind::BoxPlot => serde_json::to_value(series.box_groups.as_slice()),
        super::model::ChartKind::Heatmap => serde_json::to_value(series.heatmap_cells.as_slice()),
    };
    match serialized {
        Ok(value) => value,
        Err(_) => serde_json::Value::Array(Vec::new()),
    }
}

fn build_vega_encoding(spec: &super::model::ChartSpec) -> serde_json::Value {
    let x_field = spec.x_column.as_str();
    let y_field = spec.y_column.as_deref().unwrap_or("count");
    let mut map = serde_json::Map::new();
    match spec.kind {
        super::model::ChartKind::Histogram | super::model::ChartKind::Bar => {
            map.insert(
                "x".to_string(),
                serde_json::json!({ "field": "label", "type": "ordinal", "title": x_field }),
            );
            map.insert(
                "y".to_string(),
                serde_json::json!({ "field": "count", "type": "quantitative", "title": y_field }),
            );
        }
        super::model::ChartKind::Line | super::model::ChartKind::Scatter => {
            map.insert(
                "x".to_string(),
                serde_json::json!({ "field": "x", "type": "quantitative", "title": x_field }),
            );
            map.insert(
                "y".to_string(),
                serde_json::json!({ "field": "y", "type": "quantitative", "title": y_field }),
            );
        }
        super::model::ChartKind::BoxPlot => {
            map.insert(
                "x".to_string(),
                serde_json::json!({ "field": "group", "type": "nominal", "title": x_field }),
            );
            map.insert(
                "y".to_string(),
                serde_json::json!({ "field": "median", "type": "quantitative", "title": y_field }),
            );
        }
        super::model::ChartKind::Heatmap => {
            map.insert(
                "x".to_string(),
                serde_json::json!({ "field": "x_label", "type": "ordinal", "title": x_field }),
            );
            map.insert(
                "y".to_string(),
                serde_json::json!({ "field": "y_label", "type": "ordinal", "title": y_field }),
            );
            map.insert(
                "color".to_string(),
                serde_json::json!({ "field": "value", "type": "quantitative" }),
            );
        }
    }
    debug_assert_ne!(map.len(), 0);
    debug_assert!(map.contains_key("x"));
    serde_json::Value::Object(map)
}

fn quote_sql_identifier(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().saturating_add(2));
    out.push('"');
    for ch in raw.chars() {
        if ch == '"' {
            out.push_str("\"\"");
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    out.push('"');
    out
}

fn escape_nickel_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ if ch.is_control() => {}
            _ => out.push(ch),
        }
    }
    out
}
