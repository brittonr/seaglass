//! Deterministic Vega-Lite v5 specification export for `ChartSpec`.

use alloc::format;
use alloc::string::{String, ToString};

use super::types::{ChartKind, ChartSpec};

/// Canonical Vega-Lite v5 schema URI.
pub const VEGA_LITE_V5_SCHEMA: &str = "https://vega.github.io/schema/vega-lite/v5.json";

const fn default_none<T>() -> Option<T> {
    None
}

/// Typed Vega-Lite mark descriptor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VegaLiteMark {
    #[serde(rename = "type")]
    pub mark_type: String,
    pub tooltip: bool,
}

/// Typed Vega-Lite channel encoding field definition.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VegaLiteFieldDef {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub aggregate: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub bin: Option<bool>,
}

/// Typed Vega-Lite encoding channels.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VegaLiteEncoding {
    pub x: VegaLiteFieldDef,
    pub y: VegaLiteFieldDef,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub color: Option<VegaLiteFieldDef>,
}

/// Deterministic serializable Vega-Lite v5 chart specification.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VegaLiteSpec {
    #[serde(rename = "$schema")]
    pub schema: String,
    pub description: String,
    pub title: String,
    pub mark: VegaLiteMark,
    pub encoding: VegaLiteEncoding,
}

struct JsonField<'a> {
    key: &'a str,
    value: &'a str,
    needs_comma: bool,
}

struct JsonWriter {
    buf: String,
}

impl JsonWriter {
    fn new() -> Self {
        Self {
            buf: String::with_capacity(256),
        }
    }

    fn push_raw(&mut self, text: &str) {
        self.buf.push_str(text);
    }

    fn push_str(&mut self, text: &str) {
        self.buf.push('"');
        for ch in text.chars() {
            match ch {
                '"' => self.buf.push_str("\\\""),
                '\\' => self.buf.push_str("\\\\"),
                '\n' => self.buf.push_str("\\n"),
                '\r' => self.buf.push_str("\\r"),
                '\t' => self.buf.push_str("\\t"),
                c if c.is_control() => {
                    let code = u32::from(c);
                    self.buf.push_str(&format!("\\u{code:04x}"));
                }
                c => self.buf.push(c),
            }
        }
        self.buf.push('"');
    }

    fn push_kv(&mut self, field: JsonField<'_>) {
        if field.needs_comma {
            self.buf.push(',');
        }
        self.push_str(field.key);
        self.buf.push(':');
        self.push_str(field.value);
    }

    fn push_field_def(&mut self, def: &VegaLiteFieldDef) {
        self.buf.push('{');
        let mut needs_comma = false;
        if let Some(field) = def.field.as_deref() {
            self.push_kv(JsonField {
                key: "field",
                value: field,
                needs_comma,
            });
            needs_comma = true;
        }
        self.push_kv(JsonField {
            key: "type",
            value: &def.field_type,
            needs_comma,
        });
        if let Some(agg) = def.aggregate.as_deref() {
            self.push_kv(JsonField {
                key: "aggregate",
                value: agg,
                needs_comma: true,
            });
        }
        if let Some(bin) = def.bin {
            self.push_raw(if bin {
                ",\"bin\":true"
            } else {
                ",\"bin\":false"
            });
        }
        self.buf.push('}');
    }

    fn finish(self) -> String {
        self.buf
    }
}

impl ChartSpec {
    /// Build a deterministic typed Vega-Lite v5 specification for this chart.
    pub fn to_vega_lite_spec(&self) -> VegaLiteSpec {
        let encoding = build_encoding(self);
        debug_assert_ne!(self.x_column, "");
        debug_assert_ne!(self.kind.vega_lite_mark(), "");
        VegaLiteSpec {
            schema: VEGA_LITE_V5_SCHEMA.to_string(),
            description: format!("Seaglass chart '{}' ({})", self.id, self.kind.as_str()),
            title: self.title.clone(),
            mark: VegaLiteMark {
                mark_type: self.kind.vega_lite_mark().to_string(),
                tooltip: true,
            },
            encoding,
        }
    }

    /// Render a deterministic canonical Vega-Lite v5 JSON string (no_std + alloc compatible).
    pub fn to_vega_lite_json(&self) -> String {
        let vl = self.to_vega_lite_spec();
        let mut writer = JsonWriter::new();
        writer.push_raw("{");
        writer.push_kv(JsonField {
            key: "$schema",
            value: &vl.schema,
            needs_comma: false,
        });
        writer.push_kv(JsonField {
            key: "description",
            value: &vl.description,
            needs_comma: true,
        });
        writer.push_kv(JsonField {
            key: "title",
            value: &vl.title,
            needs_comma: true,
        });
        writer.push_raw(",\"mark\":{\"type\":");
        writer.push_str(&vl.mark.mark_type);
        writer.push_raw(",\"tooltip\":true},\"encoding\":{\"x\":");
        writer.push_field_def(&vl.encoding.x);
        writer.push_raw(",\"y\":");
        writer.push_field_def(&vl.encoding.y);
        if let Some(color) = vl.encoding.color.as_ref() {
            writer.push_raw(",\"color\":");
            writer.push_field_def(color);
        }
        writer.push_raw("}}");
        let out = writer.finish();
        debug_assert!(out.starts_with('{'));
        debug_assert!(out.ends_with('}'));
        out
    }
}

fn quant_field(
    field: Option<String>,
    aggregate: Option<&str>,
    bin: Option<bool>,
) -> VegaLiteFieldDef {
    VegaLiteFieldDef {
        field,
        field_type: "quantitative".to_string(),
        aggregate: aggregate.map(ToString::to_string),
        bin,
    }
}

fn nominal_field(field: String) -> VegaLiteFieldDef {
    VegaLiteFieldDef {
        field: Some(field),
        field_type: "nominal".to_string(),
        aggregate: None,
        bin: None,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed 6-variant chart kind encoding dispatch"
    )
)]
pub(crate) fn build_encoding(spec: &ChartSpec) -> VegaLiteEncoding {
    let y_or_x = spec
        .y_column
        .clone()
        .unwrap_or_else(|| spec.x_column.clone());
    let (x, y, mut color) = match spec.kind {
        ChartKind::Histogram => (
            quant_field(Some(spec.x_column.clone()), None, Some(true)),
            quant_field(None, Some("count"), None),
            None,
        ),
        ChartKind::Bar => {
            let agg = if spec.y_column.is_some() {
                "sum"
            } else {
                "count"
            };
            (
                nominal_field(spec.x_column.clone()),
                quant_field(spec.y_column.clone(), Some(agg), None),
                None,
            )
        }
        ChartKind::Line | ChartKind::Scatter => (
            quant_field(Some(spec.x_column.clone()), None, None),
            quant_field(Some(y_or_x), None, None),
            None,
        ),
        ChartKind::BoxPlot => (
            nominal_field(
                spec.group_column
                    .clone()
                    .unwrap_or_else(|| spec.x_column.clone()),
            ),
            quant_field(Some(y_or_x), None, None),
            None,
        ),
        ChartKind::Heatmap => (
            quant_field(Some(spec.x_column.clone()), None, Some(true)),
            quant_field(Some(y_or_x), None, Some(true)),
            Some(quant_field(None, Some("count"), None)),
        ),
    };
    if color.is_none() {
        if let Some(group) = spec.group_column.clone() {
            color = Some(nominal_field(group));
        }
    }
    VegaLiteEncoding { x, y, color }
}
