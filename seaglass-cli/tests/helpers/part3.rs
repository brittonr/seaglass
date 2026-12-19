impl TransformConfig {
    /// Shorthand: a transform with no params.
    pub fn simple(type_name: &str, column: &str) -> Self {
        Self {
            type_name: type_name.to_string(),
            column: column.to_string(),
            params: std::collections::HashMap::new(),
            where_clause: None,
            output_mode: None,
            nickel_expression: None,
        }
    }

    /// Shorthand: a transform with params.
    pub fn with_params(type_name: &str, column: &str, params: &[(&str, &str)]) -> Self {
        Self {
            type_name: type_name.to_string(),
            column: column.to_string(),
            params: params
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            where_clause: None,
            output_mode: None,
            nickel_expression: None,
        }
    }

    /// Shorthand for Filter transform with a where clause.
    /// The Nickel stdlib requires `params.where_clause` for Filter.
    pub fn filter(where_clause: &str) -> Self {
        let mut params = std::collections::HashMap::new();
        params.insert("where_clause".to_string(), where_clause.to_string());
        Self {
            type_name: "Filter".to_string(),
            column: FILTER_ROW_COLUMN.to_string(),
            params,
            where_clause: None,
            output_mode: None,
            nickel_expression: None,
        }
    }

    /// Author Sort through the Nickel helper, retaining per-key directions.
    pub fn sort(specs: &[(&str, bool)], nulls_last: bool) -> Self {
        use std::fmt::Write as _;

        let mut expression = String::from("(let T = import \"transforms.ncl\" in T.sort [");
        for (index, (column, descending)) in specs.iter().enumerate() {
            if index != 0 {
                expression.push_str(", ");
            }
            write!(
                expression,
                "{{ column = {}, descending = {descending} }}",
                serde_json::json!(column)
            )
            .expect("writing to a String cannot fail");
        }
        write!(expression, "] {nulls_last})").expect("writing to a String cannot fail");
        let mut config = Self::simple("Sort", "_row");
        config.nickel_expression = Some(expression);
        config
    }

    /// Set output mode to "newcolumn".
    pub fn new_column(mut self) -> Self {
        self.output_mode = Some(NEW_COLUMN_OUTPUT_MODE.to_string());
        self
    }

    /// Set output mode to a custom column name.
    pub fn custom_column(mut self, name: &str) -> Self {
        self.output_mode = Some(format!("{{ customcolumn = \"{name}\" }}"));
        self
    }

    /// Add a where_clause to this transform.
    pub fn with_where(mut self, clause: &str) -> Self {
        self.where_clause = Some(clause.to_string());
        self
    }
}

#[derive(Clone)]
pub struct ValidationBlock {
    pub name: String,
    pub expression: String,
    pub error_message: String,
    pub mode: String,
    pub severity: Option<String>,
    pub column: Option<String>,
}

impl ValidationBlock {
    /// Shorthand: expression-based validation with warn mode.
    pub fn warn(name: &str, expression: &str, error_message: &str) -> Self {
        Self {
            name: name.to_string(),
            expression: expression.to_string(),
            error_message: error_message.to_string(),
            mode: "warn".to_string(),
            severity: Some("warning".to_string()),
            column: None,
        }
    }

    /// Shorthand: strict mode (fail on first violation).
    pub fn strict(name: &str, expression: &str, error_message: &str) -> Self {
        Self {
            name: name.to_string(),
            expression: expression.to_string(),
            error_message: error_message.to_string(),
            mode: "strict".to_string(),
            severity: Some("error".to_string()),
            column: None,
        }
    }

    /// Shorthand: collect mode (gather all violations).
    pub fn collect(name: &str, expression: &str, error_message: &str) -> Self {
        Self {
            name: name.to_string(),
            expression: expression.to_string(),
            error_message: error_message.to_string(),
            mode: "collect".to_string(),
            severity: Some("error".to_string()),
            column: None,
        }
    }
}

#[derive(Clone)]
pub struct NodeConfig {
    pub id: String,
    pub name: String,
    pub input_source: String,
    pub transformations: Vec<TransformConfig>,
    pub validations: Vec<ValidationBlock>,
}

impl NodeConfig {
    /// Shorthand: a node with a single transform, reading from the original input.
    pub fn single(id: &str, transform: TransformConfig) -> Self {
        Self {
            id: id.to_string(),
            name: id.to_string(),
            input_source: ORIGINAL_INPUT_SOURCE.to_string(),
            transformations: vec![transform],
            validations: vec![],
        }
    }

    /// Shorthand: a node reading from another node.
    pub fn chained(id: &str, input_source: &str, transform: TransformConfig) -> Self {
        Self {
            id: id.to_string(),
            name: id.to_string(),
            input_source: input_source.to_string(),
            transformations: vec![transform],
            validations: vec![],
        }
    }

    /// A node with multiple transforms.
    pub fn multi(id: &str, transforms: Vec<TransformConfig>) -> Self {
        Self {
            id: id.to_string(),
            name: id.to_string(),
            input_source: ORIGINAL_INPUT_SOURCE.to_string(),
            transformations: transforms,
            validations: vec![],
        }
    }

    /// A node with transforms and validations.
    pub fn with_validations(mut self, validations: Vec<ValidationBlock>) -> Self {
        self.validations = validations;
        self
    }
}

pub struct PipelineConfig {
    pub input_path: std::path::PathBuf,
    pub output_path: std::path::PathBuf,
    pub input_format: String,
    pub output_format: String,
    pub delimiter: Option<String>,
    pub nodes: Vec<NodeConfig>,
}

impl PipelineConfig {
    /// Simplest case: CSV → CSV with one node.
    pub fn csv_single(input: &std::path::Path, output: &std::path::Path, node: NodeConfig) -> Self {
        Self {
            input_path: input.to_path_buf(),
            output_path: output.to_path_buf(),
            input_format: "csv".to_string(),
            output_format: "csv".to_string(),
            delimiter: None,
            nodes: vec![node],
        }
    }

    /// CSV → CSV with multiple nodes.
    pub fn csv_nodes(
        input: &std::path::Path,
        output: &std::path::Path,
        nodes: Vec<NodeConfig>,
    ) -> Self {
        Self {
            input_path: input.to_path_buf(),
            output_path: output.to_path_buf(),
            input_format: "csv".to_string(),
            output_format: "csv".to_string(),
            delimiter: None,
            nodes,
        }
    }
}

// ---------------------------------------------------------------------------
// Nickel generation
// ---------------------------------------------------------------------------

/// Build a valid Nickel pipeline string from a `PipelineConfig`.
/// Validation indices follow their per-node array positions, starting at zero.
pub fn build_pipeline_ncl(config: &PipelineConfig) -> String {
    let mut ncl = NickelBuffer::new();
    ncl.push_line("{");
    append_io_block(&mut ncl, config);
    append_metadata_block(&mut ncl);
    append_pipeline_nodes(&mut ncl, &config.nodes);
    ncl.push_line("  version = \"0.1.0\"");
    ncl.push_line("}");
    ncl.into_string()
}

/// Write a Nickel pipeline to disk, returning its path.
pub fn create_pipeline(dir: &std::path::Path, config: &PipelineConfig) -> std::path::PathBuf {
    let ncl_path = dir.join("pipeline.ncl");
    let content = build_pipeline_ncl(config);
    write_text(&ncl_path, &content, "write generated Nickel pipeline");
    ncl_path
}

/// Write a named Nickel pipeline to disk, returning its path.
pub fn create_named_pipeline(
    dir: &std::path::Path,
    name: &str,
    config: &PipelineConfig,
) -> std::path::PathBuf {
    let ncl_path = dir.join(name);
    let content = build_pipeline_ncl(config);
    write_text(&ncl_path, &content, "write named Nickel pipeline");
    ncl_path
}

/// List every regular file under `root` as sorted relative paths.
pub fn relative_files(root: &std::path::Path) -> Vec<String> {
    fn collect(root: &std::path::Path, directory: &std::path::Path, files: &mut Vec<String>) {
        for entry in must_ok(std::fs::read_dir(directory), "list scratch directory") {
            let path = must_ok(entry, "read scratch directory entry").path();
            if path.is_dir() {
                collect(root, &path, files);
            } else {
                let relative = must_ok(path.strip_prefix(root), "relativize scratch path");
                files.push(relative.display().to_string());
            }
        }
    }

    let mut files = Vec::new();
    collect(root, root, &mut files);
    files.sort();
    files
}
