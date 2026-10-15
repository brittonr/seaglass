// Shared test helpers for CLI integration tests.
//
// Provides pipeline-building utilities that support multiple nodes,
// arbitrary transformations, any input/output format, and validation blocks.

const NICKEL_BUFFER_CAPACITY: usize = 2048;
const CSV_DELIMITER: &str = ",";
const CSV_LINE_ENDING: &str = "\n";
const DEFAULT_VALIDATION_INDEX: u32 = 0;
const ORIGINAL_INPUT_SOURCE: &str = "Original";
const FILTER_ROW_COLUMN: &str = "_row";
const NEW_COLUMN_OUTPUT_MODE: &str = "\"newcolumn\"";
const TEST_AUTHOR: &str = "test";
const TEST_CREATED_AT: &str = "2025-01-01T00:00:00Z";
const TEST_DESCRIPTION: &str = "integration test pipeline";

pub struct FixtureName<'a>(&'a str);
pub struct FixtureBody<'a>(&'a str);
pub struct FailureContext<'a>(&'a str);

struct EscapedLine<'a> {
    prefix: &'a str,
    value: &'a str,
    suffix: &'a str,
}

impl<'a> From<&'a str> for FixtureName<'a> {
    fn from(value: &'a str) -> Self {
        Self(value)
    }
}

impl<'a> From<&'a str> for FixtureBody<'a> {
    fn from(value: &'a str) -> Self {
        Self(value)
    }
}

impl<'a> From<&'a String> for FixtureBody<'a> {
    fn from(value: &'a String) -> Self {
        Self(value.as_str())
    }
}

impl<'a> From<&'a str> for FailureContext<'a> {
    fn from(value: &'a str) -> Self {
        Self(value)
    }
}

fn fixture_cell_text(value: &seaglass_runtime_fixtures::FixtureValue) -> String {
    match value {
        seaglass_runtime_fixtures::FixtureValue::Null => String::new(),
        seaglass_runtime_fixtures::FixtureValue::Boolean(value) => value.to_string(),
        seaglass_runtime_fixtures::FixtureValue::Integer(value) => value.to_string(),
        seaglass_runtime_fixtures::FixtureValue::FloatBits(bits) => {
            f64::from_bits(*bits).to_string()
        }
        seaglass_runtime_fixtures::FixtureValue::Text(value) => value.clone(),
    }
}

fn fixture_table_csv(table: &seaglass_runtime_fixtures::FixtureTable) -> String {
    let mut lines = Vec::with_capacity(table.rows.len().saturating_add(1));
    lines.push(table.columns.join(CSV_DELIMITER));
    for row in &table.rows {
        let values = row.iter().map(fixture_cell_text).collect::<Vec<_>>();
        lines.push(values.join(CSV_DELIMITER));
    }
    let mut csv = lines.join(CSV_LINE_ENDING);
    csv.push_str(CSV_LINE_ENDING);
    csv
}

fn fixture_output_texts(table: &seaglass_runtime_fixtures::FixtureTable) -> Vec<String> {
    table
        .rows
        .iter()
        .flat_map(|row| row.iter().map(fixture_cell_text))
        .collect()
}

pub fn basic_uppercase_input_csv() -> String {
    fixture_table_csv(&seaglass_runtime_fixtures::basic_uppercase_fixture().input)
}

pub fn basic_uppercase_expected_output_texts() -> Vec<String> {
    let fixture = seaglass_runtime_fixtures::basic_uppercase_fixture();
    let output = must_some(
        fixture.expected.output.as_ref(),
        "basic uppercase fixture should have output",
    );
    fixture_output_texts(output)
}

pub fn assert_text_contains_fixture_output(content: &str) {
    for expected_value in basic_uppercase_expected_output_texts() {
        assert!(
            content.contains(&expected_value),
            "output should contain fixture value {expected_value}: {content}"
        );
    }
}

pub fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

pub fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

pub fn write_text<'a, B, C>(path: &std::path::Path, content: B, context: C)
where
    B: Into<FixtureBody<'a>>,
    C: Into<FailureContext<'a>>,
{
    let content = content.into();
    let context = context.into();
    must_ok(std::fs::write(path, content.0), context.0);
}

struct NickelBuffer {
    content: String,
}

impl NickelBuffer {
    fn new() -> Self {
        Self {
            content: String::with_capacity(NICKEL_BUFFER_CAPACITY),
        }
    }

    fn push_line(&mut self, line: &str) {
        self.content.push_str(line);
        self.content.push('\n');
    }

    fn push_escaped_line(&mut self, line: EscapedLine<'_>) {
        let escaped_value = line.value.replace('"', "\\\"");
        self.push_line(&format!("{}{}{}", line.prefix, escaped_value, line.suffix));
    }

    fn into_string(self) -> String {
        self.content
    }
}

fn path_for_pipeline_config(path: &std::path::Path) -> String {
    path.strip_prefix(project_root())
        .map(|relative| relative.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

fn append_io_block(buffer: &mut NickelBuffer, config: &PipelineConfig) {
    debug_assert!(!config.input_format.is_empty(), "input format is required");
    debug_assert!(
        !config.output_format.is_empty(),
        "output format is required"
    );
    buffer.push_line("  io = {");
    if let Some(delimiter) = config.delimiter.as_ref() {
        buffer.push_line(&format!("    delimiter = \"{delimiter}\","));
    }
    buffer.push_line("    has_header = true,");
    buffer.push_line(&format!(
        "    input_files = [\"{}\"],",
        path_for_pipeline_config(&config.input_path)
    ));
    buffer.push_line(&format!("    input_format = \"{}\",", config.input_format));
    buffer.push_line(&format!(
        "    output_file = \"{}\",",
        path_for_pipeline_config(&config.output_path)
    ));
    buffer.push_line(&format!("    output_format = \"{}\"", config.output_format));
    buffer.push_line("  },");
}

fn append_metadata_block(buffer: &mut NickelBuffer) {
    buffer.push_line("  metadata = {");
    buffer.push_line(&format!("    author = \"{TEST_AUTHOR}\","));
    buffer.push_line(&format!("    created_at = \"{TEST_CREATED_AT}\","));
    buffer.push_line(&format!("    description = \"{TEST_DESCRIPTION}\""));
    buffer.push_line("  },");
}

fn append_params_block(
    buffer: &mut NickelBuffer,
    params: &std::collections::HashMap<String, String>,
) {
    debug_assert!(
        params.keys().all(|key| !key.is_empty()),
        "parameter keys must be present"
    );
    debug_assert!(
        params.values().all(|value| !value.contains('\0')),
        "parameter values must not contain NUL bytes"
    );
    buffer.push_line("          params = {");
    let mut sorted_params: Vec<_> = params.iter().collect();
    sorted_params.sort_by_key(|(left, _)| *left);
    let param_count = sorted_params.len();
    for (index, (key, value)) in sorted_params.iter().enumerate() {
        let suffix = if index.saturating_add(1) < param_count {
            ","
        } else {
            ""
        };
        if value.contains('[') || value.contains('"') {
            buffer.push_line(&format!("            {key} = m%\"{value}\"%{suffix}"));
        } else {
            buffer.push_line(&format!("            {key} = \"{value}\"{suffix}"));
        }
    }
    buffer.push_line("          },");
}
