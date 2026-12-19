// ── helpers ──────────────────────────────────────────────────────────────────

trait OutputTrim {
    fn ends_with(&self, suffix: &str) -> bool;
    fn pop(&mut self) -> Option<char>;
}

impl OutputTrim for String {
    fn ends_with(&self, suffix: &str) -> bool {
        self.as_str().ends_with(suffix)
    }

    fn pop(&mut self) -> Option<char> {
        String::pop(self)
    }
}

fn exit_with_error(message: impl AsRef<str>) -> ! {
    eprintln!("seaglass-codegen: {}", message.as_ref());
    std::process::exit(1)
}

struct ValueErrorContext<'a> {
    expected: &'a str,
    context: &'a str,
    value: &'a serde_json::Value,
}

fn exit_with_value_error(error: ValueErrorContext<'_>) -> ! {
    exit_with_error(format!(
        "expected {} for {}, got {}",
        error.expected, error.context, error.value
    ))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
fn value_str<'a>(value: &'a serde_json::Value, context: &str) -> &'a str {
    match value.as_str() {
        Some(string) => string,
        None => exit_with_value_error(ValueErrorContext {
            expected: "string",
            context,
            value,
        }),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON numeric access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
fn value_f64(value: &serde_json::Value, context: &str) -> f64 {
    match value.as_f64() {
        Some(number) => number,
        None => exit_with_value_error(ValueErrorContext {
            expected: "number",
            context,
            value,
        }),
    }
}

fn value_i64(value: &serde_json::Value, context: &str) -> i64 {
    value_f64(value, context) as i64
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "JSON array access and process-exit diagnostics are runtime codegen shell operations"
    )
)]
fn value_array<'a>(value: &'a serde_json::Value, context: &str) -> &'a [serde_json::Value] {
    match value.as_array() {
        Some(values) => values.as_slice(),
        None => exit_with_value_error(ValueErrorContext {
            expected: "array",
            context,
            value,
        }),
    }
}

const CANONICAL_KEY_SEPARATOR: char = '\u{1f}';

fn canonical_item_key(value: &serde_json::Value, keys: &[&str], context: &str) -> String {
    debug_assert!(!keys.is_empty(), "canonical sort keys should not be empty");
    keys.iter()
        .map(|key| value_str(&value[*key], &format!("{context}.{key}")))
        .collect::<Vec<_>>()
        .join(&CANONICAL_KEY_SEPARATOR.to_string())
}

fn canonical_array_items<'a>(
    value: &'a serde_json::Value,
    context: &str,
    keys: &[&str],
) -> Vec<&'a serde_json::Value> {
    let mut items: Vec<&serde_json::Value> = value_array(value, context).iter().collect();
    items.sort_by(|left, right| {
        let left_key = canonical_item_key(left, keys, context);
        let right_key = canonical_item_key(right, keys, context);
        left_key.cmp(&right_key)
    });
    items
}

fn canonical_string_items<'a>(value: &'a serde_json::Value, context: &str) -> Vec<&'a str> {
    let mut items: Vec<&str> = value_array(value, context)
        .iter()
        .map(|item| value_str(item, context))
        .collect();
    items.sort_unstable();
    items
}

fn create_dir_all_or_exit(path: &std::path::Path, context: &str) {
    if let Err(error) = std::fs::create_dir_all(path) {
        exit_with_error(format!("{context} {}: {error}", path.display()));
    }
}

fn trim_trailing_blank_lines(output: &mut impl OutputTrim) {
    while output.ends_with("\n\n") {
        output.pop();
    }
}

fn emit_cohesive_constant_namespace_allow(
    output: &mut impl crate::codegen::engine::CodegenOutput,
    reason: &str,
) {
    debug_assert!(!reason.is_empty());
    pushln!(output, "#[cfg_attr(");
    pushln!(output, "    any(dylint, dylint_lib = \"tigerstyle\"),");
    pushln!(output, "    allow(");
    pushln!(output, "        tigerstyle::type_accumulation,");
    pushln!(output, "        reason = \"{reason}\"");
    pushln!(output, "    )");
    pushln!(output, ")]");
}

struct WritePathRequest<'a> {
    path: &'a std::path::Path,
    content: &'a str,
    context: &'a str,
}

fn write_path_or_exit(request: WritePathRequest<'_>) {
    if let Err(error) = std::fs::write(request.path, request.content) {
        exit_with_error(format!(
            "{} {}: {error}",
            request.context,
            request.path.display()
        ));
    }
}

fn find_project_root(mut directory: std::path::PathBuf) -> std::path::PathBuf {
    for _step in 0..MAX_PROJECT_ROOT_SEARCH_STEPS {
        if directory.join("seaglass-config-nickel").exists()
            && directory.join("seaglass-constants").exists()
        {
            return directory;
        }
        if !directory.pop() {
            break;
        }
    }
    exit_with_error("cannot find project root")
}

fn eval(path: &std::path::Path) -> serde_json::Value {
    debug_assert!(path.is_file());
    debug_assert!(path.extension().is_some_and(|extension| extension == "ncl"));
    let src = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => exit_with_error(format!("read {}: {error}", path.display())),
    };
    let mut ctx = nickel_lang::Context::new();
    if let Some(parent) = path.parent() {
        ctx = ctx.with_added_import_paths(vec![parent.as_os_str().to_owned()]);
    }
    let expr = match ctx.eval_deep_for_export(&src) {
        Ok(expr) => expr,
        Err(error) => {
            let mut buf = Vec::new();
            match error.format(&mut buf, nickel_lang::ErrorFormat::Text) {
                Ok(()) => exit_with_error(format!(
                    "{}: {}",
                    path.display(),
                    String::from_utf8_lossy(&buf)
                )),
                Err(format_error) => exit_with_error(format!(
                    "{}: render Nickel error: {format_error}",
                    path.display()
                )),
            }
        }
    };
    match expr.to_serde::<serde_json::Value>() {
        Ok(value) => value,
        Err(error) => exit_with_error(format!("{}: {error}", path.display())),
    }
}

fn s(v: &serde_json::Value, k: &str) -> String {
    value_str(&v[k], k).to_string()
}
fn i(v: &serde_json::Value, k: &str) -> i64 {
    value_i64(&v[k], k)
}
fn f(v: &serde_json::Value, k: &str) -> f64 {
    value_f64(&v[k], k)
}
fn header(name: &str) -> String {
    format!(
        "//! @generated from configs/{name} — do not edit manually.\n//! Re-generate with: cargo run --bin seaglass-codegen\n\n"
    )
}
struct GeneratedFile<'a> {
    dir: &'a std::path::Path,
    name: &'a str,
    content: &'a str,
}

fn write_file(file: GeneratedFile<'_>) {
    let path = file.dir.join(file.name);
    write_path_or_exit(WritePathRequest {
        path: &path,
        content: file.content,
        context: "write output file",
    });
    println!("  wrote {} ({} bytes)", file.name, file.content.len());
}
