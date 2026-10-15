//! Pipeline templates for creating new pipelines from composition patterns.
//!
//! Functional core: all functions return static data, no I/O.

/// Available pipeline template kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    /// Minimal pipeline: one node, no imports
    Basic,
    /// Uses stdlib imports, reusable node templates, merge composition
    Composed,
    /// Parameterized node generation from column lists
    Parameterized,
}

/// Metadata about a template for UI display.
#[derive(Debug, Clone)]
pub struct TemplateInfo {
    pub kind: TemplateKind,
    pub name: &'static str,
    pub description: &'static str,
}

const TEMPLATES: &[TemplateInfo] = &[
    TemplateInfo {
        kind: TemplateKind::Basic,
        name: "Basic",
        description: "Minimal pipeline with one transformation node",
    },
    TemplateInfo {
        kind: TemplateKind::Composed,
        name: "Composed",
        description: "Reusable node templates with stdlib imports and merge composition",
    },
    TemplateInfo {
        kind: TemplateKind::Parameterized,
        name: "Parameterized",
        description: "Generate cleaning nodes from a column list using stdlib helpers",
    },
];

const BASIC_TEMPLATE: &str = r#"{
  version = "0.1.0",
  metadata = {
    description = "New pipeline",
    author = "",
  },
  io = {
    input_files = ["input.csv"],
    output_file = "output.csv",
    input_format = "csv",
    output_format = "csv",
    delimiter = ",",
    has_header = true,
  },
  pipeline = [
    {
      id = "node_1",
      name = "Transform",
      input_source = "original",
      transformations = [
        { "type" = "Trim", column = "name", description = "Trim whitespace", enabled = true, index = 0 },
      ],
    },
  ],
}
"#;

const COMPOSED_TEMPLATE: &str = r#"let T = import "transforms.ncl" in
let P = import "patterns.ncl" in

# Reusable node template: trim + uppercase a column
let clean_node = fun id_val col_name source =>
  P.node_from id_val "Clean %{col_name}" source (T.clean_text col_name)
in

P.pipeline "0.1.0" "Composed pipeline" [
  clean_node "node_1" "name" "original",
  clean_node "node_2" "address" "node_1",
]
& P.csv_io "input.csv" "output.csv"
"#;

const PARAMETERIZED_TEMPLATE: &str = r#"let T = import "transforms.ncl" in
let P = import "patterns.ncl" in

# Columns to clean — add or remove entries to change the pipeline
let columns = ["name", "email", "address"] in

let make_node = fun idx col =>
  let id_val = "node_%{std.to_string (idx + 1)}" in
  let source = if idx == 0 then "original" else "node_%{std.to_string idx}" in
  P.node_from id_val "Clean %{col}" source (T.clean_text col)
in

P.pipeline "0.1.0" "Parameterized cleaning pipeline" (
  std.array.map_with_index make_node columns
)
& P.csv_io "input.csv" "output.csv"
"#;

/// Generate a pipeline template as a Nickel source string.
///
/// Pure function — returns static content.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed policy enum must force compile-time semantics for new variants"
    )
)]
pub fn generate_template(kind: TemplateKind) -> &'static str {
    match kind {
        TemplateKind::Basic => BASIC_TEMPLATE,
        TemplateKind::Composed => COMPOSED_TEMPLATE,
        TemplateKind::Parameterized => PARAMETERIZED_TEMPLATE,
    }
}

/// List all available templates with metadata.
///
/// Pure function — returns static data.
pub fn list_templates() -> &'static [TemplateInfo] {
    TEMPLATES
}

/// Parse a template name string into a TemplateKind.
///
/// Accepts: "basic", "composed", "parameterized" (case-insensitive).
pub fn parse_template_name(name: &str) -> Option<TemplateKind> {
    match name.to_lowercase().as_str() {
        "basic" => Some(TemplateKind::Basic),
        "composed" => Some(TemplateKind::Composed),
        "parameterized" => Some(TemplateKind::Parameterized),
        _ => None,
    }
}
