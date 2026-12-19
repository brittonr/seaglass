//! Vega-Lite v5 JSON export, spec validation, and brush-to-Filter promotion.

const VEGA_LITE_V5_SCHEMA: &str = "https://vega.github.io/schema/vega-lite/v5.json";
const MAX_IDENTIFIER_LEN: usize = 128;
const MAX_TITLE_LEN: usize = 256;
const MAX_BRUSH_CATEGORIES: usize = 64;

impl super::chartdto::ChartSpec {
    /// Render deterministic Vega-Lite v5 JSON value for this chart specification.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 6-type chart kind Vega-Lite encoding"
        )
    )]
    pub fn to_vega_lite_json(&self) -> serde_json::Value {
        let y_or_x = self
            .y_column
            .clone()
            .unwrap_or_else(|| self.x_column.clone());
        let mut encoding = match self.kind {
            super::chartdto::ChartKind::Histogram => serde_json::json!({
                "x": { "field": self.x_column, "type": "quantitative", "bin": true },
                "y": { "type": "quantitative", "aggregate": "count" }
            }),
            super::chartdto::ChartKind::Bar => bar_vega_encoding(self),
            super::chartdto::ChartKind::Line | super::chartdto::ChartKind::Scatter => {
                serde_json::json!({
                    "x": { "field": self.x_column, "type": "quantitative" },
                    "y": { "field": y_or_x, "type": "quantitative" }
                })
            }
            super::chartdto::ChartKind::BoxPlot => serde_json::json!({
                "x": { "field": self.group_column.clone().unwrap_or_else(|| self.x_column.clone()), "type": "nominal" },
                "y": { "field": y_or_x, "type": "quantitative" }
            }),
            super::chartdto::ChartKind::Heatmap => serde_json::json!({
                "x": { "field": self.x_column, "type": "quantitative", "bin": true },
                "y": { "field": y_or_x, "type": "quantitative", "bin": true },
                "color": { "type": "quantitative", "aggregate": "count" }
            }),
        };
        if encoding.get("color").is_none() {
            if let Some(group) = self.group_column.as_deref() {
                encoding["color"] = serde_json::json!({ "field": group, "type": "nominal" });
            }
        }
        serde_json::json!({
            "$schema": VEGA_LITE_V5_SCHEMA,
            "description": format!("Seaglass chart '{}' ({})", self.id, self.kind.as_str()),
            "title": self.title,
            "mark": { "type": self.kind.vega_lite_mark(), "tooltip": true },
            "encoding": encoding,
        })
    }
}

pub(crate) fn bar_vega_encoding(spec: &super::chartdto::ChartSpec) -> serde_json::Value {
    let agg = if spec.y_column.is_some() {
        "sum"
    } else {
        "count"
    };
    let y_enc = match spec.y_column.as_deref() {
        Some(col) => {
            serde_json::json!({ "field": col, "type": "quantitative", "aggregate": agg })
        }
        None => serde_json::json!({ "type": "quantitative", "aggregate": agg }),
    };
    serde_json::json!({
        "x": { "field": spec.x_column, "type": "nominal" },
        "y": y_enc
    })
}

/// Validate a [`super::chartdto::ChartSpec`] fail-closed.
pub(crate) fn validate_chart_spec(spec: &super::chartdto::ChartSpec) -> Result<(), String> {
    validate_ident(&spec.id)?;
    validate_ident(&spec.x_column)?;
    if let Some(y_col) = spec.y_column.as_deref() {
        validate_ident(y_col)?;
    }
    if let Some(g_col) = spec.group_column.as_deref() {
        validate_ident(g_col)?;
    }
    let title = spec.title.trim();
    if title.is_empty() || title.len() > MAX_TITLE_LEN || title.chars().any(char::is_control) {
        return Err(format!(
            "chart title must be 1..={MAX_TITLE_LEN} printable characters"
        ));
    }
    if spec.max_bins == 0 || spec.max_bins > super::chartdto::HARD_CHART_MAX_BINS {
        return Err(format!(
            "max_bins must be in 1..={}",
            super::chartdto::HARD_CHART_MAX_BINS
        ));
    }
    if spec.max_points == 0 || spec.max_points > super::chartdto::HARD_CHART_MAX_POINTS {
        return Err(format!(
            "max_points must be in 1..={}",
            super::chartdto::HARD_CHART_MAX_POINTS
        ));
    }
    debug_assert_ne!(spec.x_column, "");
    debug_assert!(spec.max_bins <= super::chartdto::HARD_CHART_MAX_BINS);
    Ok(())
}

/// Promote a [`super::chartdto::ChartBrushSelection`] into SQL and Nickel `Filter` snippets.
pub fn promote_brush_to_filter(
    brush: &super::chartdto::ChartBrushSelection,
) -> Result<super::chartdto::BrushFilterPromotion, String> {
    validate_ident(&brush.column)?;
    if brush.min_value.is_some_and(|v| !v.is_finite())
        || brush.max_value.is_some_and(|v| !v.is_finite())
    {
        return Err("brush numeric bounds must be finite".to_string());
    }
    if let (Some(low), Some(high)) = (brush.min_value, brush.max_value) {
        if low > high {
            return Err("brush min_value must be <= max_value".to_string());
        }
    }
    let mut clauses = Vec::new();
    if let Some(low) = brush.min_value {
        clauses.push(format!("{} >= {low}", brush.column));
    }
    if let Some(high) = brush.max_value {
        clauses.push(format!("{} <= {high}", brush.column));
    }
    if let Some(cat_clause) = category_brush_clause(brush)? {
        clauses.push(cat_clause);
    }
    if clauses.is_empty() {
        return Err("brush must specify min_value, max_value, or categories".to_string());
    }
    let predicate_sql = clauses.join(" AND ");
    let escaped = predicate_sql.replace('\\', "\\\\").replace('"', "\\\"");
    let nickel_snippet =
        format!("{{ type = \"Filter\", config = {{ expression = \"{escaped}\" }} }}");
    debug_assert_ne!(predicate_sql, "");
    Ok(super::chartdto::BrushFilterPromotion {
        column: brush.column.clone(),
        predicate_sql,
        nickel_snippet,
    })
}

fn category_brush_clause(
    brush: &super::chartdto::ChartBrushSelection,
) -> Result<Option<String>, String> {
    debug_assert_ne!(brush.column, "");
    if brush.categories.is_empty() {
        return Ok(None);
    }
    if brush.categories.len() > MAX_BRUSH_CATEGORIES {
        return Err(format!(
            "brush categories cannot exceed {MAX_BRUSH_CATEGORIES} entries"
        ));
    }
    let mut unique = std::collections::BTreeSet::new();
    for raw in &brush.categories {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
            return Err("brush categories must be non-empty printable text".to_string());
        }
        unique.insert(trimmed.replace('\'', "''"));
    }
    let quoted: Vec<String> = unique.into_iter().map(|c| format!("'{c}'")).collect();
    debug_assert_ne!(quoted.len(), 0);
    if quoted.len() == 1 {
        Ok(Some(format!("{} = {}", brush.column, quoted[0])))
    } else {
        Ok(Some(format!("{} IN ({})", brush.column, quoted.join(", "))))
    }
}

pub(crate) fn validate_ident(value: &str) -> Result<(), String> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_IDENTIFIER_LEN {
        return Err(format!(
            "identifier must be 1..={MAX_IDENTIFIER_LEN} characters"
        ));
    }
    let is_ok = bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.'));
    if !is_ok {
        return Err(format!("identifier '{value}' contains invalid characters"));
    }
    debug_assert_ne!(value, "");
    Ok(())
}
