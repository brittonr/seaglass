// Integration tests for the seaglass-cli binary.
//
// Each test runs the compiled binary via `std::process::Command` and checks
// exit codes, stdout, and stderr.

struct FixtureName<'a>(&'a str);
struct FixtureBody<'a>(&'a str);
struct FailureContext<'a>(&'a str);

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

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

trait CommandTestExt {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output;
}

impl CommandTestExt for std::process::Command {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output {
        must_ok(self.output(), context)
    }
}

trait PathTestExt {
    fn utf8_or_abort(&self, context: &str) -> &str;
}

impl PathTestExt for std::path::Path {
    fn utf8_or_abort(&self, context: &str) -> &str {
        if let Ok(relative) = self.strip_prefix(project_root()) {
            return Box::leak(relative.to_string_lossy().into_owned().into_boxed_str());
        }
        must_some(self.to_str(), context)
    }
}

fn project_root() -> std::path::PathBuf {
    must_some(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent(),
        "manifest directory has workspace parent",
    )
    .to_path_buf()
}

fn cli() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-cli"));
    command.current_dir(project_root());
    command
}

fn temp_dir() -> tempfile::TempDir {
    let root = project_root().join(".seaglass-test-tmp/seaglass-cli-integration-tests");
    must_ok(
        std::fs::create_dir_all(&root),
        "create CLI integration test temporary root",
    );
    must_ok(
        tempfile::Builder::new().prefix("case-").tempdir_in(root),
        "create temporary directory",
    )
}

fn write_text<'a, B, C>(path: &std::path::Path, content: B, context: C)
where
    B: Into<FixtureBody<'a>>,
    C: Into<FailureContext<'a>>,
{
    let content = content.into();
    let context = context.into();
    must_ok(std::fs::write(path, content.0), context.0);
}

fn read_text(path: &std::path::Path, context: &str) -> String {
    must_ok(std::fs::read_to_string(path), context)
}

fn metadata_len(path: &std::path::Path, context: &str) -> u64 {
    must_ok(path.metadata(), context).len()
}

fn assert_contains_any(text: &str, needles: &[&str], context: &str) {
    let has_expected_match = needles.iter().any(|needle| text.contains(needle));
    assert!(has_expected_match, "{context}: {text}");
}

/// Create a minimal CSV file in `dir` and return its path.
fn create_csv<'a, N, B>(dir: &std::path::Path, name: N, content: B) -> std::path::PathBuf
where
    N: Into<FixtureName<'a>>,
    B: Into<FixtureBody<'a>>,
{
    let name = name.into();
    let content = content.into();
    let path = dir.join(name.0);
    write_text(&path, content.0, "write fixture CSV");
    path
}

/// Create a minimal valid Nickel pipeline pointing at `input` and `output`.
fn create_pipeline(
    dir: &std::path::Path,
    input: &std::path::Path,
    output: &std::path::Path,
) -> std::path::PathBuf {
    debug_assert!(!input.as_os_str().is_empty(), "input path must be present");
    debug_assert!(
        !output.as_os_str().is_empty(),
        "output path must be present"
    );
    let ncl = dir.join("pipeline.ncl");
    let content = format!(
        r#"{{
  io = {{
    delimiter = ",",
    has_header = true,
    input_files = ["{input}"],
    input_format = "csv",
    output_file = "{output}",
    output_format = "csv"
  }},
  metadata = {{
    author = "test",
    created_at = "2025-01-01T00:00:00Z",
    description = "integration test pipeline"
  }},
  pipeline = [
    {{
      id = "node_1",
      input_source = "Original",
      name = "Test Node",
      transformations = [
        {{
          column = "name",
          description = "uppercase",
          enabled = true,
          index = 0,
          type = "UpperCase"
        }}
      ]
    }}
  ],
  version = "0.1.0"
}}"#,
        input = input.display(),
        output = output.display(),
    );
    write_text(&ncl, &content, "write fixture Nickel pipeline");
    ncl
}

/// Create a pipeline with intentionally invalid Nickel syntax.
fn create_invalid_pipeline(dir: &std::path::Path) -> std::path::PathBuf {
    let ncl = dir.join("bad.ncl");
    write_text(
        &ncl,
        "{ this is not = valid nickel {{{{",
        "write invalid Nickel pipeline",
    );
    ncl
}

// ---------------------------------------------------------------------------
// Help & version
// ---------------------------------------------------------------------------

#[test]
fn no_args_shows_help() {
    let out = cli().output_or_abort("run cli command");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = format!("{stdout}{stderr}");
    // Clap may print help to stdout or stderr depending on version
    assert_contains_any(
        &combined,
        &["Seaglass CLI", "seaglass"],
        "expected help output",
    );
}

#[test]
fn version_flag() {
    let out = cli().arg("--version").output_or_abort("run cli command");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("0.1.0"), "expected version: {stdout}");
}

// ---------------------------------------------------------------------------
// new subcommand
// ---------------------------------------------------------------------------
