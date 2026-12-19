use seaglass_kernel::pipeline::ParsedFileFormat;

/// Cap on per-file format warnings before they collapse into one summary.
const MAX_REPORTED_FORMAT_MISMATCHES: usize = 3;

/// Cap on ignored JSON keys named in one warning before the rest are counted.
const MAX_REPORTED_IGNORED_KEYS: usize = 10;

/// Pure: every pipeline-level warning, in a stable order.
///
/// `seaglass-cli` logs these through tracing and `seaglass-run` prints them to stderr, so a
/// headless run reports the same dead settings, mismatched formats, and discarded branches.
pub fn pipeline_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    pipeline_warnings_with_output(pipeline, None)
}

/// Pure: the same warnings, checking the `--output` path the run will actually write.
///
/// `-o` replaces the declared output path but not `io.output_format`, so a `.csv` override on a
/// JSON pipeline writes JSON into a CSV name; the declared path is not written and is not checked.
pub fn pipeline_warnings_with_output(
    pipeline: &seaglass_types::pipeline::Pipeline,
    output_override: Option<&str>,
) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let mut warnings = Vec::new();
    if pipeline.pipeline.is_empty() {
        // A misspelled top-level `pipeline` key loads with no nodes (the loader ignores it), and
        // the run then copies the input to the output and exits 0.
        warnings.push(
            "the pipeline has no nodes, so the output is a copy of the input; check the 'pipeline' key spelling"
                .to_string(),
        );
    }
    if pipeline.validation.rejected_output.is_some() {
        let enabled_rules = pipeline
            .pipeline
            .iter()
            .flat_map(|node| node.validations.iter())
            .filter(|rule| rule.enabled)
            .count();
        if !pipeline.validation.enabled || enabled_rules == 0 {
            warnings.push(
                "validation.rejected_output is set but no enabled validation rule can run, so no rejected rows will be written; enable validation and add an enabled rule"
                    .to_string(),
            );
        }
    }
    warnings.extend(format_mismatch_warnings(pipeline, output_override));
    let settings = unapplied_execution_settings(&pipeline.execution);
    if !settings.is_empty() {
        warnings.push(format!(
            "pipeline execution settings are stored but not applied: {}",
            settings.join("; ")
        ));
    }
    let checks = unapplied_transformation_checks(pipeline);
    if !checks.is_empty() {
        warnings.push(format!(
            "transformation `validate` blocks are stored but not applied: {}",
            checks.join("; ")
        ));
    }
    warnings.extend(ignored_output_mode_warnings(pipeline));
    warnings.extend(count_column_warnings(pipeline));
    warnings.extend(ignored_where_clause_warnings(pipeline));
    warnings.extend(unapplied_io_setting_warnings(pipeline));
    warnings.extend(ignored_export_param_warnings(pipeline));
    let columns = ignored_column_selections(pipeline);
    if !columns.is_empty() {
        warnings.push(format!(
            "column is ignored by these transformations, which read their input from params: {}",
            columns.join("; ")
        ));
    }
    warnings.extend(output_over_input_warning(pipeline, output_override));
    warnings.extend(exports_over_inputs(pipeline));
    warnings.extend(exports_over_output(pipeline));
    warnings.extend(exports_over_each_other(pipeline));
    warnings.extend(exports_before_stop_rules(pipeline));
    if let Some(warning) = discarded_branches_warning(pipeline) {
        warnings.push(warning);
    }
    if let Some(warning) = unused_join_source_warning(pipeline) {
        warnings.push(warning);
    }
    warnings
}

/// Imperative shell: logs detailed pipeline information.
pub fn details(pipeline: &seaglass_types::pipeline::Pipeline, output_override: Option<&str>) {
    tracing::info!("Pipeline loaded with {} nodes", pipeline.pipeline.len());
    for warning in pipeline_warnings_with_output(pipeline, output_override) {
        tracing::warn!("{}", log_safe(&warning));
    }
    for (index, node) in pipeline.pipeline.iter().enumerate() {
        node_details(index, node);
    }
}

/// Cap on discarded nodes named in one warning before the rest are counted.
const MAX_REPORTED_DISCARDED_NODES: usize = 3;

/// Pure: a warning when `--enable-streaming` was requested but the plan did not stream.
///
/// The run prints its `[STREAMING] Processing in chunks` banner as soon as the flag is
/// passed, so a plan that fell back to chunked-output compatibility (input and result
/// materialized in memory) or to plain in-memory execution looked streamed. The planner's
/// reason names the cause.
pub fn streaming_mode_warning(
    requested: bool,
    mode: seaglass_runtime::executor_compat::StreamingModeCode,
    reason: &str,
) -> Option<String> {
    if !requested || mode == seaglass_runtime::executor_compat::StreamingModeCode::SourceBounded {
        return None;
    }
    Some(format!(
        "--enable-streaming did not stream this run: {reason}"
    ))
}

/// Pure: a warning naming the nodes whose rows no step uses. Only the last node's rows
/// reach the output file, so a node that no later node reads, that has no enabled
/// `Export`, and that has no rule to report on (when validation is enabled) runs for
/// nothing; a pipeline with two independent branches publishes only the second.
fn discarded_branches_warning(pipeline: &seaglass_types::pipeline::Pipeline) -> Option<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let (last, earlier) = pipeline.pipeline.split_last()?;
    let dag = seaglass_types::pipeline::dag::PipelineDag::from_pipeline(pipeline);
    let discarded: Vec<&str> = earlier
        .iter()
        .filter(|node| {
            let exports = node.transformations.iter().any(|transformation| {
                transformation.enabled && transformation.type_name == TransformationType::Export
            });
            let reports = pipeline.validation.enabled && node.validations.iter().any(rule_runs);
            !exports && !reports && dag.get_dependents(node.id.as_str()).is_empty()
        })
        .map(|node| node.id.as_str())
        .collect();
    if discarded.is_empty() {
        return None;
    }
    let shown = discarded
        .iter()
        .take(MAX_REPORTED_DISCARDED_NODES)
        .map(|id| format!("'{id}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let more = match discarded.len().saturating_sub(MAX_REPORTED_DISCARDED_NODES) {
        0 => String::new(),
        rest => format!(" and {rest} more"),
    };
    let (it_has, its, it) = if discarded.len() == 1 {
        ("it has", "its", "it")
    } else {
        ("they have", "their", "them")
    };
    Some(format!(
        "no node reads {shown}{more}; {it_has} no Export, so {its} rows are discarded: the \
         output file receives only the last node, '{}'. Read {it} from a later node, add an \
         Export, or remove {it}",
        last.id
    ))
}

/// Pure: a warning naming nodes that set `join_source` without an enabled `Join`.
///
/// The executor reads `join_source` only when the node has an enabled Join, so the value is
/// ignored: the node reads its `input_source` and the join never runs. Authored Nickel and JSON
/// pipelines both load the field on any node, so this reports the dead setting rather than
/// rejecting the pipeline.
pub fn unused_join_source_warning(pipeline: &seaglass_types::pipeline::Pipeline) -> Option<String> {
    let nodes: Vec<&str> = pipeline
        .pipeline
        .iter()
        .filter(|node| node.join_source.is_some() && !node.has_enabled_join())
        .map(|node| node.id.as_str())
        .collect();
    let (first, more) = nodes.split_first()?;
    let mut message = format!(
        "node '{first}' sets join_source but has no enabled Join transformation, so the join \
         source is ignored; add the Join or clear join_source"
    );
    for id in more {
        message.push_str(&format!("; node '{id}' does the same"));
    }
    Some(message)
}

/// Pure: a warning when `--save-sg` names a file the loader would read as another format.
///
/// `--save-sg` always writes packed Preserves, whatever the extension says; `saved.ncl`
/// then fails to load as Nickel and `saved.json` fails to parse as JSON.
pub fn save_sg_extension_warning(sg_path: &str) -> Option<String> {
    if sg_path == "-" {
        return None;
    }
    let extension = std::path::Path::new(sg_path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)?;
    if extension.eq_ignore_ascii_case("sg") {
        return None;
    }
    Some(format!(
        "--save-sg '{sg_path}' writes an Automerge .sg document, but the loader reads '.{extension}' \
         as another format; name the file '{sg_path}.sg' or end it in '.sg'"
    ))
}

/// Imperative shell: a warning naming the keys of a `.json` pipeline file that its loader
/// ignores, or `None` when there are none.
///
/// The JSON loader ignores unknown keys outside `io`, so a misspelled key (`pipline`,
/// `transformation`, `enable`) loads as if it were absent and the run silently does less.
/// Authored Nickel pipelines reject unknown keys and are not re-read. A file that cannot be
/// read or parsed yields no warning, because loading the same file reports that failure.
pub fn ignored_json_keys_warning(pipeline_path: &std::path::Path) -> Option<String> {
    use seaglass_pipeline_io::interchange::PipelineFormat;

    let format = pipeline_path
        .to_str()
        .and_then(PipelineFormat::from_extension);
    if format != Some(PipelineFormat::Json) {
        return None;
    }
    let Ok(text) = std::fs::read_to_string(pipeline_path) else {
        return None;
    };
    ignored_json_keys_warning_for_text(pipeline_path, &text)
}

/// Imperative shell: the same warning for JSON already read by the caller.
///
/// `convert - --from json` reads stdin into memory, so it has no file to point at; the
/// label is the caller's display name (`<stdin>`), not a filesystem path.
pub fn ignored_json_keys_warning_for_text(label: &std::path::Path, text: &str) -> Option<String> {
    use seaglass_pipeline_io::interchange::ignored_pipeline_json_keys;

    match ignored_pipeline_json_keys(text) {
        Ok(ignored) => ignored_keys_message(label, &ignored),
        Err(_) => None,
    }
}

/// Pure: the warning text for keys a JSON pipeline loader ignored, `None` for no keys.
fn ignored_keys_message(pipeline_path: &std::path::Path, ignored: &[String]) -> Option<String> {
    if ignored.is_empty() {
        return None;
    }
    debug_assert_ne!(ignored.len(), 0);
    debug_assert!(MAX_REPORTED_IGNORED_KEYS > 0);
    let shown = ignored
        .iter()
        .take(MAX_REPORTED_IGNORED_KEYS)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let hidden = ignored.len().saturating_sub(MAX_REPORTED_IGNORED_KEYS);
    let more = if hidden > 0 {
        format!(" and {hidden} more")
    } else {
        String::new()
    };
    Some(format!(
        "pipeline file '{}' has keys the JSON loader ignores, so they change nothing: \
         {shown}{more}; check their spelling",
        pipeline_path.display()
    ))
}

/// Pure: the data format an output file extension names, when it names one.
fn format_for_extension(extension: &str) -> Option<ParsedFileFormat> {
    debug_assert_ne!(extension, "");
    match extension.to_ascii_lowercase().as_str() {
        "csv" => Some(ParsedFileFormat::Csv),
        "xlsx" | "xls" => Some(ParsedFileFormat::Excel),
        "parquet" => Some(ParsedFileFormat::Parquet),
        "json" => Some(ParsedFileFormat::Json),
        "arrow" | "ipc" => Some(ParsedFileFormat::Arrow),
        "xml" => Some(ParsedFileFormat::Xml),
        _ => None,
    }
}

/// Pipeline-document extensions: a data sink that writes one produces a data file under a
/// name the tool uses for pipeline documents (`.sg`, `.pr`, `.prb`, `.ncl`).
const PIPELINE_DOCUMENT_EXTENSIONS: &[&str] = &["sg", "pr", "prb", "ncl"];

/// Pure: the pipeline-document extension `path` names, when it names one.
fn pipeline_document_extension(path: &str) -> Option<&str> {
    debug_assert_ne!(path, "");

    std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| {
            PIPELINE_DOCUMENT_EXTENSIONS
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
}

/// Pure: detect a declared format that disagrees with a recognized extension.
fn path_format_conflict(
    path: &str,
    declared: ParsedFileFormat,
) -> Option<(ParsedFileFormat, &str)> {
    debug_assert_ne!(path, "");

    let extension = std::path::Path::new(path).extension()?.to_str()?;
    let detected = format_for_extension(extension)?;
    (detected != declared).then_some((detected, extension))
}

/// Pure: format/extension disagreements, capped the same way for both binaries.
fn format_mismatch_warnings(
    pipeline: &seaglass_types::pipeline::Pipeline,
    output_override: Option<&str>,
) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let mut warnings = Vec::new();
    let mut reported = 0_usize;
    let mut total = 0_usize;
    // The run writes the `-o` path when one is given, so that path's extension is the one that
    // can disagree; the declared path is then never written and is not worth a warning.
    let output_file = output_override
        .filter(|path| !path.is_empty())
        .or_else(|| pipeline.io.output_file().filter(|path| !path.is_empty()));
    if let Some((detected, extension)) =
        output_file.and_then(|file| path_format_conflict(file, pipeline.io.output_format))
    {
        total += 1;
        reported += 1;
        let declared = pipeline.io.output_format.as_str();
        warnings.push(match output_override {
            Some(path) => format!(
                "output_format '{declared}' disagrees with the '-o' output file '{path}', which names {}; writing {declared} data",
                detected.as_str()
            ),
            None => format!(
                "output_format '{declared}' disagrees with the '.{extension}' output file, which names {}; writing {declared} data",
                detected.as_str()
            ),
        });
    }
    for file in pipeline.io.input_files() {
        let Some((detected, extension)) = path_format_conflict(file, pipeline.io.input_format)
        else {
            continue;
        };
        total += 1;
        if reported < MAX_REPORTED_FORMAT_MISMATCHES {
            reported += 1;
            warnings.push(format!(
                "input_format '{}' disagrees with the '.{extension}' input file '{file}', which names {}; reading {} data",
                pipeline.io.input_format.as_str(),
                detected.as_str(),
                pipeline.io.input_format.as_str()
            ));
        }
    }
    if total > reported {
        warnings.push(format!(
            "{} more input files disagree with input_format '{}'",
            total - reported,
            pipeline.io.input_format.as_str()
        ));
    }
    if let Some(extension) = output_file.and_then(pipeline_document_extension) {
        warnings.push(format!(
            "the '.{extension}' output file names a Seaglass pipeline document, not a data format; writing {} data (use --save-sg to save the pipeline)",
            pipeline.io.output_format.as_str()
        ));
    }
    warnings.extend(export_format_conflicts(pipeline));
    warnings
}

/// Pure: one message per enabled `Export` whose `format` (CSV when absent, as the executor
/// reads it) disagrees with the extension of its `output_path`. The executor writes the
/// declared format whatever the extension says.
fn export_format_conflicts(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let mut conflicts = Vec::new();
    for node in &pipeline.pipeline {
        let exports = node.transformations.iter().filter(|transformation| {
            transformation.enabled
                && transformation.type_name == seaglass_types::parsed::TransformationType::Export
        });
        for params in exports.filter_map(|export| export.params.as_ref()) {
            let Some(path) = params.get("output_path").filter(|path| !path.is_empty()) else {
                continue;
            };
            let declared = match params.get("format") {
                None => ParsedFileFormat::Csv,
                Some(format) => match format.parse::<ParsedFileFormat>() {
                    Ok(declared) => declared,
                    Err(_) => continue,
                },
            };
            if let Some(extension) = pipeline_document_extension(path) {
                conflicts.push(format!(
                    "Export on node '{}' writes {} data to the '.{extension}' file '{path}', which names a Seaglass pipeline document; set its format parameter or rename the file",
                    node.id,
                    declared.as_str()
                ));
                continue;
            }
            if let Some((detected, extension)) = path_format_conflict(path, declared) {
                conflicts.push(format!(
                    "Export on node '{}' writes {} data to the '.{extension}' file '{path}', \
                     which names {}; set its format parameter or rename the file",
                    node.id,
                    declared.as_str(),
                    detected.as_str()
                ));
            }
        }
    }
    conflicts
}

/// Pure: execution-block settings that differ from their defaults, each paired
/// with the run option that does the job. The block is stored with the
/// pipeline, but no runtime reads it. `validate_input` and `validate_output`
/// have no intended meaning, so their note says so instead of naming an option.
fn unapplied_execution_settings(
    execution: &seaglass_types::pipeline::config::ExecutionConfig,
) -> Vec<String> {
    let default = seaglass_types::pipeline::config::ExecutionConfig::default();
    debug_assert_eq!(default.parallel, false);
    let mut notes = Vec::new();
    debug_assert_eq!(notes.len(), 0);
    if execution.parallel != default.parallel {
        notes.push(format!(
            "parallel = {} (use --enable-parallel)",
            execution.parallel
        ));
    }
    if execution.batch_size_rows != default.batch_size_rows {
        notes.push(format!(
            "batch_size_rows = {} (no run option applies it)",
            execution.batch_size_rows
        ));
    }
    if execution.log_level != default.log_level {
        notes.push(format!(
            "log_level = \"{}\" (use -v or RUST_LOG)",
            execution.log_level
        ));
    }
    if execution.cache_enabled != default.cache_enabled {
        notes.push(format!(
            "cache_enabled = {} (use --enable-cache)",
            execution.cache_enabled
        ));
    }
    if execution.memory_limit_mb != default.memory_limit_mb {
        notes.push(format!(
            "memory_limit_mb = {} (use --enable-memory-budget --memory-budget-mb)",
            execution.memory_limit_mb
        ));
    }
    if execution.timeout_secs != default.timeout_secs {
        notes.push(format!(
            "timeout_secs = {} (a run has no timeout)",
            execution.timeout_secs
        ));
    }
    if execution.enable_type_inference != default.enable_type_inference {
        notes.push(format!(
            "enable_type_inference = {} (use --enable-type-inference)",
            execution.enable_type_inference
        ));
    }
    for (name, value, default_value) in [
        (
            "validate_input",
            execution.validate_input,
            default.validate_input,
        ),
        (
            "validate_output",
            execution.validate_output,
            default.validate_output,
        ),
    ] {
        if value != default_value {
            notes.push(format!(
                "{name} = {value} (no run option applies it, and no defined behavior reads it)"
            ));
        }
    }
    notes
}

/// Pure: one note per enabled transformation that sets a `validate` block. The pipeline
/// contract accepts `validate { pattern, message, custom }` and preflight checks that the
/// pattern compiles, but no runtime checks the output against it.
fn unapplied_transformation_checks(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            let Some(check) = transformation.validate.as_ref() else {
                continue;
            };
            let replacement = match (check.pattern.as_deref(), check.custom.as_deref()) {
                (Some(pattern), _) => format!(
                    "pattern '{pattern}'; use a rule such as V.matches \"{}\" \"{pattern}\" \"...\"",
                    transformation.column
                ),
                (None, Some(custom)) => format!("custom '{custom}'; use a V.rule"),
                (None, None) => "empty".to_string(),
            };
            notes.push(format!(
                "{} on node '{}' ({replacement})",
                transformation.type_name, node.id
            ));
        }
    }
    notes
}

/// Pure: one note per enabled transformation whose `output_mode` it cannot honor.
///
/// The transformations guide says every transformation can replace its column, add a new
/// one, or add a named one, but the dataset-scoped transformations take their inputs from
/// `params` and never write the requested column, so `output_mode = "newcolumn"` on a
/// `Filter` or a `Sort` changed nothing. The registry metadata's `output_modes` cannot
/// decide this (it lists only `Replace` for `UpperCase`, which honors `newcolumn`), so the
/// dataset-scoped set is named here.
fn ignored_output_modes(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::transformation::OutputMode;

    fn is_dataset_scoped(type_name: &TransformationType) -> bool {
        matches!(
            type_name,
            TransformationType::Filter
                | TransformationType::Sort
                | TransformationType::Deduplicate
                | TransformationType::Aggregate
                | TransformationType::GroupBy
                | TransformationType::Join
                | TransformationType::SqlQuery
        ) || type_name.is_executor_managed()
    }

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            let requested = match &transformation.output_mode {
                OutputMode::Replace => continue,
                OutputMode::NewColumn => "newcolumn",
                OutputMode::CustomColumn(_) => "a custom column",
            };
            if !is_dataset_scoped(&transformation.type_name) {
                continue;
            }
            notes.push(format!(
                "{} on node '{}' requests {requested}, which it does not write",
                transformation.type_name, node.id
            ));
        }
    }
    notes
}

/// Pure: one note per `io` setting the configured formats never read.
///
/// `io.excel_sheet_name` and `io.parquet_options` only reach an Excel or Parquet load/save, and
/// `io.delimiter` only a CSV one, so a pipeline that sets them beside other formats runs as if
/// they were absent.
fn unapplied_io_setting_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_kernel::pipeline::ParsedFileFormat;

    let io = &pipeline.io;
    let uses = |formats: &[ParsedFileFormat]| {
        formats.contains(&io.input_format) || formats.contains(&io.output_format)
    };
    let mut notes = Vec::new();
    if io
        .excel_sheet_name
        .as_deref()
        .is_some_and(|name| !name.trim().is_empty())
        && !uses(&[ParsedFileFormat::Excel])
    {
        notes.push(
            "io.excel_sheet_name is ignored because neither the input nor the output format is Excel"
                .to_string(),
        );
    }
    if io.parquet_options.is_some() && !uses(&[ParsedFileFormat::Parquet]) {
        notes.push(
            "io.parquet_options is ignored because neither the input nor the output format is Parquet"
                .to_string(),
        );
    }
    if io.delimiter != "," && !uses(&[ParsedFileFormat::Csv]) {
        notes.push(format!(
            "io.delimiter '{}' is ignored because neither the input nor the output format is CSV",
            io.delimiter
        ));
    }
    // `has_header` is a reading setting; the CSV sink always writes a header.
    if !io.has_header && io.input_format != ParsedFileFormat::Csv {
        let sink_note = if io.output_format == ParsedFileFormat::Csv {
            "; the CSV sink always writes a header anyway"
        } else {
            ""
        };
        notes.push(format!(
            "io.has_header = false is ignored because the input format is not CSV{sink_note}"
        ));
    }
    notes
}

/// Pure: one note per enabled `Export` that sets `csv_delimiter` for another format.
///
/// The delimiter is read only by the CSV writer, so `format = "json"` beside
/// `csv_delimiter = "tab"` ran as if the parameter were absent.
fn ignored_export_param_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(params) = transformation.params.as_ref() else {
                continue;
            };
            if !params.contains_key("csv_delimiter") {
                continue;
            }
            let format = params
                .get("format")
                .map_or("csv", String::as_str)
                .to_ascii_lowercase();
            if matches!(format.as_str(), "csv" | "") {
                continue;
            }
            notes.push(format!(
                "Export on node '{}' sets csv_delimiter, which only applies to format = \"csv\" \
                 (the format is '{format}')",
                node.id
            ));
        }
    }
    notes
}

/// Pure: one note per enabled transformation that sets a top-level `where_clause` only
/// `Filter` reads.
///
/// The JSON and `.sg` loaders accept the field on any step and the executor ignores it there, so
/// `Replace` with `where_clause = "age > 18"` replaced every row.
fn ignored_where_clause_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name == TransformationType::Filter {
                continue;
            }
            let Some(clause) = transformation
                .where_clause
                .as_deref()
                .filter(|text| !text.trim().is_empty())
            else {
                continue;
            };
            notes.push(format!(
                "{} on node '{}' sets a top-level where_clause ('{clause}') that only Filter reads; use params.condition for a Conditional* step or filter the rows in an earlier node",
                transformation.type_name, node.id
            ));
        }
    }
    notes
}

/// Pure: one note per `Count` that names a column while counting rows.
///
/// `Count` reads `column` only when `count_nulls = false`; with the default it counts rows, so
/// `{ "type": "Count", "column": "amount" }` silently counted every row instead of that column.
fn count_column_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Count {
                continue;
            }
            let column = transformation.column.trim();
            if column.is_empty() || column == "*" {
                continue;
            }
            let counts_rows = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("count_nulls"))
                .is_none_or(|value| value == "true");
            if !counts_rows {
                continue;
            }
            notes.push(format!(
                "Count on node '{}' names column '{column}' but counts rows; set count_nulls = false to count that column's non-null values",
                node.id
            ));
        }
    }
    notes
}

/// Pure: one note per enabled `Sum`/`Count`/`Average`/`Min`/`Max` that requests an output mode.
///
/// Those steps write a fixed name (`amount_sum`, `count`, ...) and ignore `output_mode`, so a
/// requested custom column silently did nothing.
fn fixed_output_column_modes(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::transformation::OutputMode;

    fn names_its_output(type_name: &TransformationType) -> bool {
        matches!(
            type_name,
            TransformationType::Sum
                | TransformationType::Count
                | TransformationType::Average
                | TransformationType::Min
                | TransformationType::Max
        )
    }

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            let requested = match &transformation.output_mode {
                OutputMode::Replace => continue,
                OutputMode::NewColumn => "newcolumn",
                OutputMode::CustomColumn(_) => "a custom column",
            };
            if !names_its_output(&transformation.type_name) {
                continue;
            }
            notes.push(format!(
                "{} on node '{}' requests {requested}, but it names its own output column",
                transformation.type_name, node.id
            ));
        }
    }
    notes
}

/// Pure: the `output_mode` requests this run cannot honor, one message per group.
///
/// `seaglass-cli` logs these through tracing and `seaglass-run` prints them to stderr.
pub fn ignored_output_mode_warnings(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    let mut warnings = Vec::new();
    let fixed = fixed_output_column_modes(pipeline);
    if !fixed.is_empty() {
        warnings.push(format!(
            "output_mode is ignored by these transformations, which name their own output column: {}",
            fixed.join("; ")
        ));
    }
    let notes = ignored_output_modes(pipeline);
    if !notes.is_empty() {
        warnings.push(format!(
            "output_mode is ignored by these transformations, which write no column: {}",
            notes.join("; ")
        ));
    }
    warnings
}

/// Pure: one note per enabled transformation whose `column` field it does not read.
///
/// Only column-scoped transformations read `column`; the dataset-scoped ones take their
/// input from `params`, so `{ "type": "Deduplicate", "column": "id" }` deduplicated on
/// every column instead of `id`. `Sort` reads `column` as a fallback when `params.columns`
/// is absent and `RenameColumn` uses it as the source name, so neither is listed.
fn ignored_column_selections(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    fn ignores_column(type_name: &TransformationType) -> bool {
        matches!(
            type_name,
            TransformationType::Filter
                | TransformationType::Deduplicate
                | TransformationType::Aggregate
                | TransformationType::GroupBy
                | TransformationType::Join
                | TransformationType::SqlQuery
                | TransformationType::Export
                | TransformationType::ConditionalSplit
                | TransformationType::RemoveColumn
                | TransformationType::ReorderColumns
        )
    }

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            let column = transformation.column.trim();
            // `""` and `"*"` are the canonical "whole row set" placeholders.
            if column.is_empty() || column == "*" {
                continue;
            }
            // Sort reads `column` only when no list form supplies the keys; with
            // `params.columns` or the legacy `by`, the field is ignored.
            let sort_uses_params = transformation.type_name == TransformationType::Sort
                && transformation.params.as_ref().is_some_and(|params| {
                    params.contains_key("columns") || params.contains_key("by")
                });
            if !ignores_column(&transformation.type_name) && !sort_uses_params {
                continue;
            }
            notes.push(format!(
                "{} on node '{}' names column '{column}'",
                transformation.type_name, node.id
            ));
        }
    }
    notes
}

/// Pure: one note per later `Export` that writes a path another export already wrote.
fn exports_over_each_other(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let mut first_write = std::collections::BTreeMap::<std::path::PathBuf, (String, String)>::new();
    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|transformation| {
            transformation.enabled && transformation.type_name == TransformationType::Export
        }) {
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
                .filter(|path| !path.is_empty())
            else {
                continue;
            };
            let key = path_identity(std::path::Path::new(path));
            if let Some((first_node, _)) = first_write.get(&key) {
                if first_node == &node.id.to_string() {
                    notes.push(format!(
                        "another Export on node '{}' writes the same path '{path}'; the later export replaces the earlier file",
                        node.id
                    ));
                } else {
                    notes.push(format!(
                        "Export on node '{}' writes the same path '{path}' as node '{first_node}'; the later export replaces the earlier file",
                        node.id
                    ));
                }
            } else {
                first_write.insert(key, (node.id.to_string(), path.clone()));
            }
        }
    }
    notes
}

/// Pure: one note per enabled `Export` whose path is the pipeline's own output file.
///
/// The export runs with its node's transformations and the primary sink writes the same
/// path after it, so the exported copy is replaced (an earlier node's rows disappear).
pub(crate) fn exports_over_output(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;

    let Some(output) = pipeline.io.output_file() else {
        return Vec::new();
    };
    let output = path_identity(std::path::Path::new(output));
    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
            else {
                continue;
            };
            if path_identity(std::path::Path::new(path)) == output {
                notes.push(format!(
                    "Export on node '{}' writes to the pipeline output file '{path}', which the primary sink writes after the export; the exported copy is replaced",
                    node.id
                ));
            }
        }
    }
    notes
}

/// Pure: one note per node that exports before a `fail`/`strict` rule can stop the run.
///
/// Transformations run before the node's validations, so the exported file is published
/// even when the rule then fails the run.
fn exports_before_stop_rules(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::validation::ValidationMode;

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        let stopping_rule = node.validations.iter().find(|validation| {
            validation.enabled
                && matches!(
                    validation.mode,
                    ValidationMode::Fail | ValidationMode::Strict
                )
        });
        let Some(rule) = stopping_rule else {
            continue;
        };
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
            else {
                continue;
            };
            notes.push(format!(
                "node '{}' exports to '{path}' before its {} rule '{}' runs, so a run that stops on that rule still publishes the file",
                node.id,
                match rule.mode {
                    ValidationMode::Strict => "strict",
                    _ => "fail",
                },
                rule.name
            ));
        }
    }
    notes
}

/// Stable identity for comparing a configured path with a file this run reads or writes.
///
/// Existing files resolve through symlinks and `..`, so a relative input matches an absolute
/// output for the same file. Paths that do not exist yet fall back to their lexical form,
/// skipping `.` components so `./in.csv` and `in.csv` stay equal.
pub(crate) fn path_identity(path: &std::path::Path) -> std::path::PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let mut normalized = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if normalized.file_name().is_some() => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// Pure: the warning for a primary output that is also one of this run's inputs.
///
/// `--overwrite` intentionally permits replacing an input data file, but the run reads and
/// then destroys the source, so a rerun cannot reproduce the result.
fn output_over_input_warning(
    pipeline: &seaglass_types::pipeline::Pipeline,
    output_override: Option<&str>,
) -> Vec<String> {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let Some(output_text) = output_override
        .filter(|path| !path.trim().is_empty())
        .or_else(|| pipeline.io.output_file())
    else {
        return Vec::new();
    };
    let output = path_identity(std::path::Path::new(output_text));
    if !pipeline
        .io
        .input_files()
        .iter()
        .any(|input| path_identity(std::path::Path::new(input)) == output)
    {
        return Vec::new();
    }
    vec![format!(
        "the output path '{output_text}' is also an input file; this run replaces the source data, so keep a copy or write to a different path"
    )]
}

/// Refuse an enabled `Export` whose destination is another published artifact.
///
/// The export runs before reports, receipts, `.sg` documents, or the log file are written, so
/// a shared path silently loses one artifact. `--output` is handled separately because an
/// Export may intentionally write the primary output.
pub(crate) fn export_over_artifact_violation(
    pipeline: &seaglass_types::pipeline::Pipeline,
    artifacts: &[(&str, &str)],
) -> Option<String> {
    use seaglass_types::parsed::TransformationType;
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert!(artifacts.len() <= 64);

    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
            else {
                continue;
            };
            let export = path_identity(std::path::Path::new(path));
            for (label, artifact) in artifacts {
                if path_identity(std::path::Path::new(artifact)) == export {
                    return Some(format!(
                        "Export on node '{}' writes to {label} path '{artifact}'; choose a different output path",
                        node.id
                    ));
                }
            }
        }
    }
    None
}

/// Refuse an enabled `Export` whose destination is the pipeline definition itself.
///
/// The execution cache keeps the loaded definition in memory, but replacing the file on disk
/// destroys the authored pipeline and any later rerun; the command-level artifact admission
/// protects the definition for `--output`/reports but cannot see transformation parameters.
pub(crate) fn export_over_pipeline_violation(
    pipeline: &seaglass_types::pipeline::Pipeline,
    pipeline_path: &std::path::Path,
) -> Option<String> {
    use seaglass_types::parsed::TransformationType;
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline_path.as_os_str(), "");

    let definition = path_identity(pipeline_path);
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
            else {
                continue;
            };
            if path_identity(std::path::Path::new(path)) == definition {
                return Some(format!(
                    "Export on node '{}' writes to the pipeline definition '{}'; choose a different output path",
                    node.id,
                    pipeline_path.display()
                ));
            }
        }
    }
    None
}

/// Pure: one note per enabled `Export` whose path is a file this run reads.
///
/// An `Export` writes inside the output policy root, so `output_path = "in.csv"` replaces
/// the pipeline's own input after the rows were loaded; with `overwrite = "true"` that
/// destroys the source file, and with the default it fails on the existing file.
fn exports_over_inputs(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
    use seaglass_types::parsed::TransformationType;
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");

    let inputs: Vec<std::path::PathBuf> = pipeline
        .io
        .input_files()
        .iter()
        .map(|path| path_identity(std::path::Path::new(path)))
        .collect();

    let mut notes = Vec::new();
    for node in &pipeline.pipeline {
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            if transformation.type_name != TransformationType::Export {
                continue;
            }
            let Some(path) = transformation
                .params
                .as_ref()
                .and_then(|params| params.get("output_path"))
            else {
                continue;
            };
            let export_path = path_identity(std::path::Path::new(path));
            if inputs.contains(&export_path) {
                notes.push(format!(
                    "Export on node '{}' writes to the pipeline input file '{path}', which this run already read; the export replaces it",
                    node.id
                ));
            }
        }
    }
    notes
}

/// Imperative shell: logs details for a single node.
/// Metadata can carry control characters (a JSON/`.sg` node name or column), and a raw
/// newline would forge a log line in the console and `--log-file`.
fn log_safe(text: &str) -> std::borrow::Cow<'_, str> {
    crate::cli::results::console::escape_control_chars(text)
}

/// The `Display` form of a small metadata value (an input source), escaped for logging.
fn log_safe_display(text: impl std::fmt::Display) -> String {
    log_safe(&text.to_string()).into_owned()
}

fn node_details(index: usize, node: &seaglass_types::pipeline::Node) {
    debug_assert_ne!(node.id.as_str(), "");
    debug_assert_ne!(node.name, "");

    tracing::info!(
        "Node {}: {} (source: {})",
        index,
        log_safe(&node.name),
        log_safe_display(&node.input_source)
    );

    if !node.validations.is_empty() {
        tracing::info!("  Has {} validation rules", node.validations.len());
        for (validation_index, validation) in node.validations.iter().enumerate() {
            tracing::info!(
                "    Validation {}: {} (enabled: {})",
                validation_index,
                log_safe(&validation.name),
                validation.enabled
            );
        }
    } else {
        tracing::info!("  No validation rules");
    }

    transforms(&node.transformations);
}

/// Imperative shell: logs transformation details for a node.
fn transforms(transformations: &[seaglass_types::pipeline::Transformation]) {
    tracing::info!("  Transformations: {}", transformations.len());
    for (transform_index, transform) in transformations.iter().enumerate() {
        tracing::info!(
            "    Transform {}: {} on column '{}'",
            transform_index,
            log_safe(transform.type_name.as_str()),
            log_safe(&transform.column)
        );
    }
}

/// Imperative shell: logs execution results and statistics.
pub fn results(
    pipeline: &seaglass_types::pipeline::Pipeline,
    metadata: &seaglass_runtime::RuntimeExecutionMetadata,
    result_table: &seaglass_runtime::RuntimeTable,
    findings: &seaglass_runtime::RuntimeValidationReport,
    matches: &clap::ArgMatches,
) {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let is_verbose = matches.get_flag("verbose");
    // Only source-bounded streaming writes chunks straight to the file, so only that mode
    // leaves the returned table empty. Chunked-output compatibility also plans a streaming
    // sink, but it materializes the complete result, so its table still has the rows.
    let source_bounded = metadata.decision_report.plan.streaming_mode.mode
        == seaglass_runtime::executor_compat::StreamingModeCode::SourceBounded;
    // In source-bounded streaming `input_rows` counts the first chunk (the only input frame
    // the executor materializes), so it is not the file's row count.
    let input_rows = if source_bounded {
        None
    } else {
        metadata.input_rows
    };

    tracing::info!("Pipeline execution complete:");
    match input_rows {
        Some(rows) => tracing::info!("  Original rows: {rows}"),
        None if source_bounded => {
            tracing::info!("  Original rows: unknown (streaming reads the input in chunks)");
        }
        None => tracing::info!("  Original rows: unknown (input was not materialized)"),
    }
    if source_bounded {
        tracing::info!("  Final rows: unknown (streaming sink wrote rows incrementally)");
    } else {
        tracing::info!("  Final rows: {}", result_table.row_count());
    }
    let cache_lookups = metadata.cache_hits.saturating_add(metadata.cache_misses);
    if cache_lookups > 0 {
        tracing::info!(
            "  Cache: {} hit(s), {} miss(es)",
            metadata.cache_hits,
            metadata.cache_misses
        );
    }

    let known_input_rows = if source_bounded { None } else { input_rows };
    filtering(pipeline, known_input_rows, result_table, findings);
    if !source_bounded {
        sample(result_table);
    }

    if is_verbose {
        print_verbose_results(pipeline, result_table, source_bounded);
    }
}

/// Imperative shell: logs how many rows transformations removed and what the rules found.
fn filtering(
    pipeline: &seaglass_types::pipeline::Pipeline,
    input_rows: Option<usize>,
    result_table: &seaglass_runtime::RuntimeTable,
    findings: &seaglass_runtime::RuntimeValidationReport,
) {
    debug_assert_ne!(pipeline.io.input_format.as_str(), "");
    debug_assert_ne!(pipeline.io.output_format.as_str(), "");
    let removed = input_rows
        .and_then(|rows| u64::try_from(rows).ok())
        .map(|original_rows| original_rows.saturating_sub(u64::from(result_table.row_count())))
        .filter(|removed| *removed > 0);
    // No validation mode removes rows (`collect` and `warn` keep them, `fail` publishes
    // nothing), so a smaller output always comes from transformations.
    if let Some(removed) = removed {
        tracing::info!("Transformations reduced rows by {removed}");
    }

    if !has_configured_validation(pipeline) {
        return;
    }

    let counts = findings.issue_counts();
    if counts.has_violations() {
        tracing::info!(
            "Validation reported {} error(s) and {} warning(s) without filtering rows",
            counts.errors,
            counts.warnings
        );
    } else {
        tracing::info!("Validation rules passed without filtering rows");
    }
}

/// Pure: whether the executor evaluates this rule. `active` does not gate execution;
/// a disabled rule and a `skip`-mode rule are not evaluated.
fn rule_runs(validation: &seaglass_types::pipeline::Validation) -> bool {
    validation.enabled && validation.mode != seaglass_types::validation::ValidationMode::Skip
}

/// Functional core: report validation outcome only when the pipeline evaluates rules.
fn has_configured_validation(pipeline: &seaglass_types::pipeline::Pipeline) -> bool {
    pipeline.validation.enabled
        && pipeline
            .pipeline
            .iter()
            .any(|node| node.validations.iter().any(rule_runs))
}

/// Functional core: one sampled row as `name=value` pairs, with the cells of
/// sensitive columns redacted like every other console surface.
fn sample_row(columns: &[seaglass_runtime::RuntimeColumn], storage_index: usize) -> String {
    columns
        .iter()
        .map(|column| {
            let value = crate::cli::results::preview_cell_text(
                column.name(),
                column.values().get(storage_index),
            );
            let name = crate::cli::results::console::escape_control_chars(column.name());
            format!("{name}={value}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Imperative shell: logs a sample of the output data.
fn sample(result_table: &seaglass_runtime::RuntimeTable) {
    const SAMPLE_ROWS: usize = 3;

    tracing::info!("Output data sample (first {SAMPLE_ROWS} rows):");
    // Convert only the sampled rows; the full output stays in backend form.
    let preview = result_table.head(SAMPLE_ROWS);
    let columns = preview.columns();
    for row_index in 0..preview.row_count() {
        let Ok(storage_index) = usize::try_from(row_index) else {
            tracing::error!("runtime row index exceeds platform range: {row_index}");
            continue;
        };
        tracing::info!("{}", sample_row(columns, storage_index));
    }
}

/// Imperative shell: prints verbose results to stdout.
fn print_verbose_results(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: &seaglass_runtime::RuntimeTable,
    source_bounded: bool,
) {
    // The trace summary already reports rows; add the shape and sink destination
    // that only verbose callers ask for. Source-bounded streaming leaves the
    // returned table empty, so its shape is not observable here.
    let (rows, columns) = if source_bounded {
        ("unknown".to_string(), "unknown".to_string())
    } else {
        (
            result_table.row_count().to_string(),
            result_table.column_count().to_string(),
        )
    };
    match &pipeline.io.output {
        seaglass_kernel::pipeline::OutputEndpoint::File(output_file) => {
            println!("Output shape: {rows} rows x {columns} columns -> {output_file}");
        }
        _ => println!("Output shape: {rows} rows x {columns} columns -> memory (no file sink)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_kernel::pipeline::{IoConfig, OutputEndpoint};
    use seaglass_types::pipeline::{InputSource, Node, Pipeline, Validation};

    #[test]
    fn rejected_output_without_rules_warns_that_nothing_will_be_written() {
        let mut pipeline = Pipeline::new();
        pipeline.validation.rejected_output = Some("rejects.csv".to_string());
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "N");
        node.input_source = InputSource::Original;
        pipeline.pipeline.push(node);
        let warnings = pipeline_warnings_with_output(&pipeline, None);
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("no rejected rows will be written")),
            "{warnings:?}"
        );

        // A disabled pipeline validation switch also stops every rule.
        pipeline.pipeline[0].validations =
            vec![Validation::new("positive", "v > 0", "v must be positive")];
        pipeline.validation.rejected_output = Some("rejects.csv".to_string());
        pipeline.validation.enabled = false;
        let warnings = pipeline_warnings_with_output(&pipeline, None);
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("no rejected rows will be written")),
            "{warnings:?}"
        );

        pipeline.validation.enabled = true;
        let warnings = pipeline_warnings_with_output(&pipeline, None);
        assert!(
            warnings
                .iter()
                .all(|warning| !warning.contains("no rejected rows will be written")),
            "{warnings:?}"
        );
    }

    fn io_with(output_file: &str, output_format: ParsedFileFormat) -> IoConfig {
        let mut io = IoConfig::default();
        io.output = OutputEndpoint::File(output_file.to_string());
        io.output_format = output_format;
        io
    }

    #[test]
    fn streaming_mode_warning_names_runs_that_did_not_stream() {
        use seaglass_runtime::executor_compat::StreamingModeCode;

        assert_eq!(
            streaming_mode_warning(true, StreamingModeCode::SourceBounded, "supported"),
            None
        );
        assert_eq!(
            streaming_mode_warning(false, StreamingModeCode::Memory, "not requested"),
            None
        );
        assert_eq!(
            streaming_mode_warning(
                true,
                StreamingModeCode::ChunkedOutputCompatibility,
                "source-bounded streaming does not yet support cache replay"
            ),
            Some(
                "--enable-streaming did not stream this run: source-bounded streaming does not yet support cache replay"
                    .to_string()
            )
        );
        assert_eq!(
            streaming_mode_warning(
                true,
                StreamingModeCode::Memory,
                "streaming execution is not supported for Excel source files"
            ),
            Some(
                "--enable-streaming did not stream this run: streaming execution is not supported for Excel source files"
                    .to_string()
            )
        );
    }

    #[test]
    fn path_format_conflict_reports_recognized_mismatches() {
        assert_eq!(
            path_format_conflict("out.xlsx", ParsedFileFormat::Csv),
            Some((ParsedFileFormat::Excel, "xlsx"))
        );
        assert_eq!(
            path_format_conflict("out.parquet", ParsedFileFormat::Json),
            Some((ParsedFileFormat::Parquet, "parquet"))
        );
        assert_eq!(
            path_format_conflict("sensor.parquet", ParsedFileFormat::Csv),
            Some((ParsedFileFormat::Parquet, "parquet"))
        );
        assert_eq!(path_format_conflict("out.csv", ParsedFileFormat::Csv), None);
        assert_eq!(
            path_format_conflict("report.txt", ParsedFileFormat::Csv),
            None
        );
        assert_eq!(path_format_conflict("out", ParsedFileFormat::Csv), None);
    }

    #[test]
    fn an_output_override_is_the_path_the_format_check_uses() {
        // `-o` replaces the declared path but not `io.output_format`, so the declared file is
        // never written; checking it reported nothing while JSON went into a `.csv` name.
        let mut pipeline = Pipeline::new();
        let mut io = IoConfig::default();
        io.output = OutputEndpoint::File("declared.json".to_string());
        io.output_format = ParsedFileFormat::Json;
        pipeline.io = io;
        let mismatches = |warnings: Vec<String>| {
            warnings
                .into_iter()
                .filter(|warning| warning.contains("disagrees"))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            mismatches(pipeline_warnings(&pipeline)).len(),
            0,
            "the declared path matches its format"
        );
        assert_eq!(
            mismatches(pipeline_warnings_with_output(&pipeline, Some("override.csv"))),
            vec![
                "output_format 'json' disagrees with the '-o' output file 'override.csv', which names csv; writing json data"
                    .to_string()
            ]
        );
        assert_eq!(
            mismatches(pipeline_warnings_with_output(
                &pipeline,
                Some("override.json")
            ))
            .len(),
            0,
            "a matching override stays quiet"
        );
        assert!(
            pipeline_warnings_with_output(&pipeline, Some("out.sg"))
                .iter()
                .any(|warning| warning
                    .contains("the '.sg' output file names a Seaglass pipeline document")),
            "a document-named override is reported"
        );
    }

    #[test]
    fn discarded_branches_are_unread_nodes_without_exports_or_rules() {
        let node = |id: &str, input: Option<&str>| {
            let mut node = Node::new(id.try_into().expect("valid fixture ID"), id);
            node.input_source = match input {
                Some(source) => InputSource::Node(source.try_into().expect("valid fixture ID")),
                None => InputSource::Original,
            };
            node
        };
        let read = node("read", None);
        let reader = node("reader", Some("read"));
        let mut exporting = node("exporting", None);
        exporting.transformations.push(
            seaglass_types::pipeline::Transformation::new("Export", "*", "")
                .with_params([("output_path".to_string(), "side.csv".to_string())].into()),
        );
        let mut checked = node("checked", None);
        checked
            .validations
            .push(Validation::new("positive", "v > 0", "not positive"));
        let idle = node("idle", None);
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![read, reader, exporting, checked, idle, node("last", None)];

        assert_eq!(
            discarded_branches_warning(&pipeline).as_deref(),
            Some(
                "no node reads 'reader', 'idle'; they have no Export, so their rows are \
                 discarded: the output file receives only the last node, 'last'. Read them \
                 from a later node, add an Export, or remove them"
            )
        );

        pipeline.validation.enabled = false;
        let unchecked = discarded_branches_warning(&pipeline).unwrap_or_default();
        assert!(unchecked.contains("'checked'"), "{unchecked}");

        // The capped form used to read "'n0', 'n1', 'n2' and 1 more and they have no Export".
        let many = (0..5)
            .map(|index| node(&format!("n{index}"), None))
            .collect::<Vec<_>>();
        let mut capped = Pipeline::new();
        capped.pipeline = many;
        let warning = discarded_branches_warning(&capped).unwrap_or_default();
        assert!(
            warning.contains("'n0', 'n1', 'n2' and 1 more; they have no Export"),
            "{warning}"
        );

        pipeline.pipeline.truncate(2);
        assert_eq!(
            discarded_branches_warning(&pipeline),
            None,
            "a chain discards nothing"
        );
    }

    #[test]
    fn io_settings_the_formats_never_read_are_reported() {
        // `io.excel_sheet_name` beside CSV IO ran as if it were absent.
        let mut pipeline = Pipeline::new();
        // `Pipeline::new()` defaults both formats to CSV, which reads the delimiter.
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Json;
        pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Json;
        pipeline.io.excel_sheet_name = Some("Sheet1".to_string());
        pipeline.io.parquet_options = Some(seaglass_kernel::pipeline::ParquetOptions::default());
        pipeline.io.delimiter = ";".to_string();

        pipeline.io.has_header = false;

        let notes = unapplied_io_setting_warnings(&pipeline);

        assert_eq!(notes.len(), 4, "{notes:?}");
        assert!(
            notes.iter().any(|note| note.contains("excel_sheet_name")),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|note| note.contains("parquet_options")),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|note| note.contains("io.delimiter ';'")),
            "{notes:?}"
        );
        let header_note = notes
            .iter()
            .find(|note| note.contains("io.has_header = false"))
            .unwrap_or_else(|| panic!("has_header is named: {notes:?}"));
        assert!(
            header_note.contains("the input format is not CSV"),
            "{header_note}"
        );

        let mut excel = Pipeline::new();
        excel.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Excel;
        excel.io.excel_sheet_name = Some("Sheet1".to_string());
        assert_eq!(unapplied_io_setting_warnings(&excel).len(), 0);

        // A CSV input reads `has_header`; a JSON input beside a CSV output does not.
        let mut csv_input = Pipeline::new();
        csv_input.io.has_header = false;
        assert_eq!(unapplied_io_setting_warnings(&csv_input).len(), 0);
        let mut json_input = Pipeline::new();
        json_input.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Json;
        json_input.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Json;
        json_input.io.has_header = false;
        assert_eq!(
            unapplied_io_setting_warnings(&json_input),
            vec![
                "io.has_header = false is ignored because the input format is not CSV".to_string()
            ]
        );
        json_input.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        assert_eq!(
            unapplied_io_setting_warnings(&json_input),
            vec![
                "io.has_header = false is ignored because the input format is not CSV; the CSV \
                 sink always writes a header anyway"
                    .to_string()
            ]
        );
    }

    #[test]
    fn an_export_delimiter_for_another_format_is_reported() {
        // `format = "json"` beside `csv_delimiter` ran as if the parameter were absent.
        let export_with = |format: &str, delimiter: Option<&str>| {
            let mut node = Node::new(("n0").try_into().expect("valid fixture ID"), "N");
            node.input_source = InputSource::Original;
            let mut transformation =
                seaglass_types::pipeline::Transformation::new("Export", "*", "write rows");
            transformation.set_param("output_path".to_string(), "side.json".to_string());
            transformation.set_param("format".to_string(), format.to_string());
            if let Some(delimiter) = delimiter {
                transformation.set_param("csv_delimiter".to_string(), delimiter.to_string());
            }
            node.transformations.push(transformation);
            let mut pipeline = Pipeline::new();
            pipeline.pipeline.push(node);
            pipeline
        };

        let json = export_with("json", Some("tab"));
        assert_eq!(
            ignored_export_param_warnings(&json),
            vec![
                "Export on node 'n0' sets csv_delimiter, which only applies to format = \"csv\" \
                 (the format is 'json')"
                    .to_string()
            ]
        );
        assert_eq!(
            ignored_export_param_warnings(&export_with("csv", Some("tab"))).len(),
            0
        );
        assert_eq!(
            ignored_export_param_warnings(&export_with("csv", None)).len(),
            0
        );
        assert_eq!(
            ignored_export_param_warnings(&export_with("JSON", Some("tab"))).len(),
            1
        );
    }

    #[test]
    fn a_where_clause_only_filter_reads_is_reported() {
        // `Replace` with a top-level `where_clause` replaced every row, silently.
        let node_with = |type_name: &str, clause: Option<&str>| {
            let mut node = Node::new("a".try_into().expect("valid fixture ID"), "A");
            node.input_source = InputSource::Original;
            let mut transformation =
                seaglass_types::pipeline::Transformation::new(type_name, "name", "step");
            transformation.where_clause = clause.map(str::to_string);
            node.transformations.push(transformation);
            node
        };
        let mut pipeline = Pipeline::new();
        pipeline
            .pipeline
            .push(node_with("Replace", Some("age > 18")));
        let notes = ignored_where_clause_warnings(&pipeline);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("only Filter reads"), "{notes:?}");

        let mut filter = Pipeline::new();
        filter.pipeline.push(node_with("Filter", Some("age > 18")));
        assert_eq!(ignored_where_clause_warnings(&filter).len(), 0);

        let mut blank = Pipeline::new();
        blank.pipeline.push(node_with("Replace", Some("   ")));
        assert_eq!(ignored_where_clause_warnings(&blank).len(), 0);
    }

    #[test]
    fn a_count_that_names_a_column_while_counting_rows_is_reported() {
        // `{ "type": "Count", "column": "amount" }` counted every row (3), not the column.
        let node_with = |params: Option<std::collections::HashMap<String, String>>| {
            let mut node = Node::new("a".try_into().expect("valid fixture ID"), "A");
            node.input_source = InputSource::Original;
            let mut count =
                seaglass_types::pipeline::Transformation::new("Count", "amount", "count");
            count.params = params;
            node.transformations.push(count);
            node
        };
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node_with(None));
        let notes = count_column_warnings(&pipeline);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("count_nulls = false"), "{notes:?}");

        let mut counting_values = Pipeline::new();
        counting_values
            .pipeline
            .push(node_with(Some(std::collections::HashMap::from([(
                "count_nulls".to_string(),
                "false".to_string(),
            )]))));
        assert_eq!(count_column_warnings(&counting_values).len(), 0);
    }

    #[test]
    fn pipeline_warnings_cover_the_headless_runner_surface() {
        // `seaglass-run` printed none of these before: a discarded branch, an unapplied
        // transformation `validate`, an ignored column, and a format mismatch.
        let mut pipeline = Pipeline::new();
        let mut io = IoConfig::default();
        io.output = OutputEndpoint::File("out.parquet".to_string());
        io.output_format = ParsedFileFormat::Csv;
        pipeline.io = io;
        let mut first = Node::new("a".try_into().expect("valid fixture ID"), "A");
        first.input_source = InputSource::Original;
        let mut dedup =
            seaglass_types::pipeline::Transformation::new("Deduplicate", "name", "dedupe");
        dedup.params = Some(std::collections::HashMap::from([(
            "columns".to_string(),
            r#"["amount"]"#.to_string(),
        )]));
        first.transformations.push(dedup);
        let mut second = Node::new("b".try_into().expect("valid fixture ID"), "B");
        second.input_source = InputSource::Original;
        pipeline.pipeline.push(first);
        pipeline.pipeline.push(second);

        let warnings = pipeline_warnings(&pipeline);

        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("output_format 'csv' disagrees")),
            "{warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("no node reads 'a'")),
            "{warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("column is ignored")),
            "{warnings:?}"
        );
    }

    #[test]
    fn aggregate_column_steps_say_their_output_mode_is_ignored() {
        // `Sum` with `output_mode = { customcolumn = "total" }` still wrote `amount_sum`.
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("n1".try_into().expect("valid fixture ID"), "N");
        node.input_source = InputSource::Original;
        let mut sum = seaglass_types::pipeline::Transformation::new("Sum", "amount", "sum");
        sum.output_mode =
            seaglass_types::pipeline::transformation::OutputMode::CustomColumn("total".to_string());
        node.transformations.push(sum);
        pipeline.pipeline.push(node);

        let notes = fixed_output_column_modes(&pipeline);

        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("Sum on node 'n1'"), "{notes:?}");
        assert!(notes[0].contains("a custom column"), "{notes:?}");
        assert_eq!(ignored_output_modes(&pipeline).len(), 0, "{notes:?}");
    }

    #[test]
    fn ignored_output_modes_name_only_the_transformations_that_write_no_column() {
        let with_mode = |type_name: &str,
                         mode: seaglass_types::pipeline::transformation::OutputMode,
                         enabled: bool| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new(type_name, "v", "");
            transformation.output_mode = mode;
            transformation.enabled = enabled;
            transformation
        };
        let custom =
            seaglass_types::pipeline::transformation::OutputMode::CustomColumn("named".into());
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "N");
        node.transformations = vec![
            with_mode(
                "Filter",
                seaglass_types::pipeline::transformation::OutputMode::NewColumn,
                true,
            ),
            with_mode("Sort", custom.clone(), true),
            // A column-scoped transformation honors `newcolumn`, whatever its metadata says.
            with_mode(
                "UpperCase",
                seaglass_types::pipeline::transformation::OutputMode::NewColumn,
                true,
            ),
            // A disabled transformation runs nothing.
            with_mode(
                "Deduplicate",
                seaglass_types::pipeline::transformation::OutputMode::NewColumn,
                false,
            ),
            // The default mode asks for nothing.
            with_mode(
                "Join",
                seaglass_types::pipeline::transformation::OutputMode::Replace,
                true,
            ),
        ];
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);

        assert_eq!(
            ignored_output_modes(&pipeline),
            [
                "Filter on node 'n1' requests newcolumn, which it does not write",
                "Sort on node 'n1' requests a custom column, which it does not write",
            ]
        );
    }

    #[test]
    fn a_primary_output_that_is_an_input_is_reported() {
        let mut pipeline = Pipeline::new();
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("out.csv".to_string());

        assert_eq!(output_over_input_warning(&pipeline, None).len(), 0);
        assert_eq!(
            output_over_input_warning(&pipeline, Some("./in.csv")),
            ["the output path './in.csv' is also an input file; this run replaces the source data, so keep a copy or write to a different path"]
        );

        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("in.csv".to_string());
        assert_eq!(
            output_over_input_warning(&pipeline, None),
            ["the output path 'in.csv' is also an input file; this run replaces the source data, so keep a copy or write to a different path"]
        );
    }

    #[test]
    fn output_identity_resolves_a_parent_dir_output_to_the_input() {
        let working = std::env::current_dir().expect("current directory");
        let directory = tempfile::Builder::new()
            .prefix("output-identity-")
            .tempdir_in(&working)
            .expect("temporary directory under the working directory");
        let input = directory.path().join("in.csv");
        std::fs::write(&input, "a\n1\n").expect("write input");
        std::fs::create_dir(directory.path().join("sub")).expect("create subdirectory");
        let relative = input
            .strip_prefix(&working)
            .expect("input under the working directory");
        let output = relative
            .parent()
            .expect("input has a parent")
            .join("sub")
            .join("..")
            .join("in.csv");
        let output_text = output.to_string_lossy().into_owned();

        let mut pipeline = Pipeline::new();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(vec![relative
            .to_string_lossy()
            .into_owned()]);
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("out.csv".to_string());

        let warning = output_over_input_warning(&pipeline, Some(&output_text));
        assert_eq!(warning.len(), 1, "{warning:?}");
        assert!(
            warning[0].contains("replaces the source data"),
            "{warning:?}"
        );
    }

    #[test]
    fn exports_over_inputs_name_only_exports_that_replace_a_read_file() {
        let export = |node_id: &str, path: &str| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new("Export", "*", "").with_params(
                    [("output_path".to_string(), path.to_string())]
                        .into_iter()
                        .collect(),
                );
            transformation.enabled = true;
            let mut node = Node::new(node_id.try_into().expect("valid fixture ID"), "N");
            node.transformations = vec![transformation];
            node
        };
        let mut pipeline = Pipeline::new();
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(vec!["in.csv".to_string()]);
        pipeline.pipeline = vec![
            // A plain relative name matches.
            export("n1", "in.csv"),
            // `./` is the same entry.
            export("n2", "./in.csv"),
            // A different file is not the input.
            export("n3", "side.csv"),
        ];

        assert_eq!(
            exports_over_inputs(&pipeline),
            [
                "Export on node 'n1' writes to the pipeline input file 'in.csv', which this run already read; the export replaces it",
                "Export on node 'n2' writes to the pipeline input file './in.csv', which this run already read; the export replaces it",
            ]
        );
    }

    #[test]
    fn exports_over_output_name_only_an_export_that_targets_the_primary_output() {
        let export = |node_id: &str, path: &str| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new("Export", "*", "").with_params(
                    [("output_path".to_string(), path.to_string())]
                        .into_iter()
                        .collect(),
                );
            transformation.enabled = true;
            let mut node = Node::new(node_id.try_into().expect("valid fixture ID"), "N");
            node.transformations = vec![transformation];
            node
        };
        let mut pipeline = Pipeline::new();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("o.csv".to_string());
        pipeline.pipeline = vec![
            export("n1", "o.csv"),
            export("n2", "./o.csv"),
            export("n3", "side.csv"),
        ];

        assert_eq!(
            exports_over_output(&pipeline),
            [
                "Export on node 'n1' writes to the pipeline output file 'o.csv', which the primary sink writes after the export; the exported copy is replaced",
                "Export on node 'n2' writes to the pipeline output file './o.csv', which the primary sink writes after the export; the exported copy is replaced",
            ]
        );
    }

    #[test]
    fn exports_before_stop_rules_name_the_rule_and_the_file() {
        let node = |mode: seaglass_types::validation::ValidationMode, enabled: bool| {
            let mut export = seaglass_types::pipeline::Transformation::new("Export", "*", "")
                .with_params(
                    [("output_path".to_string(), "side.csv".to_string())]
                        .into_iter()
                        .collect(),
                );
            export.enabled = true;
            let mut validation =
                seaglass_types::pipeline::validation_item::Validation::new("r", "s == 'a'", "bad");
            validation.mode = mode;
            validation.enabled = enabled;
            let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "N");
            node.transformations = vec![export];
            node.validations = vec![validation];
            node
        };
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![node(seaglass_types::validation::ValidationMode::Fail, true)];
        assert_eq!(
            exports_before_stop_rules(&pipeline),
            [
                "node 'n1' exports to 'side.csv' before its fail rule 'r' runs, so a run that stops on that rule still publishes the file"
            ]
        );

        pipeline.pipeline = vec![node(
            seaglass_types::validation::ValidationMode::Strict,
            true,
        )];
        assert!(exports_before_stop_rules(&pipeline)[0].contains("before its strict rule 'r' runs"));

        // A `warn` rule never stops the run, so the export order is not surprising.
        pipeline.pipeline = vec![node(seaglass_types::validation::ValidationMode::Warn, true)];
        assert_eq!(exports_before_stop_rules(&pipeline).len(), 0);

        // A disabled stop rule does not stop the run either.
        pipeline.pipeline = vec![node(
            seaglass_types::validation::ValidationMode::Fail,
            false,
        )];
        assert_eq!(exports_before_stop_rules(&pipeline).len(), 0);
    }

    #[test]
    fn ignored_column_selections_name_only_the_transformations_that_ignore_it() {
        let with_column = |type_name: &str, column: &str, enabled: bool| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new(type_name, column, "");
            transformation.enabled = enabled;
            transformation
        };
        let mut sort_with_keys = with_column("Sort", "id", true);
        sort_with_keys.params = Some(std::collections::HashMap::from([(
            "columns".to_string(),
            r#"["id","name"]"#.to_string(),
        )]));
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "N");
        node.transformations = vec![
            // `Deduplicate` reads `params.columns`, so this deduplicated on every column.
            with_column("Deduplicate", "id", true),
            // `Filter` reads `where_clause`, so this filtered on whatever that names.
            with_column("Filter", "amount", true),
            // `Sort` reads `column` as a fallback when `params.columns` is absent.
            with_column("Sort", "id", true),
            // With a list form, Sort ignores the fallback column.
            sort_with_keys,
            // `RenameColumn` uses `column` as the source name.
            with_column("RenameColumn", "s", true),
            // Column-scoped transformations read `column`.
            with_column("UpperCase", "s", true),
            // The canonical whole-row placeholders select nothing.
            with_column("Deduplicate", "*", true),
            with_column("Deduplicate", "", true),
            // A disabled transformation runs nothing.
            with_column("SqlQuery", "x", false),
        ];
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);

        assert_eq!(
            ignored_column_selections(&pipeline),
            [
                "Deduplicate on node 'n1' names column 'id'",
                "Filter on node 'n1' names column 'amount'",
                "Sort on node 'n1' names column 'id'",
            ]
        );
    }

    #[test]
    fn pipeline_document_extensions_are_not_data_formats() {
        assert_eq!(pipeline_document_extension("out.sg"), Some("sg"));
        assert_eq!(pipeline_document_extension("out.NCL"), Some("NCL"));
        assert_eq!(pipeline_document_extension("out.prb"), Some("prb"));
        assert_eq!(pipeline_document_extension("out.csv"), None);
        assert_eq!(pipeline_document_extension("out"), None);

        let mut pipeline = seaglass_types::pipeline::Pipeline::new();
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File("out.sg".to_string());
        let mut transformation = seaglass_types::pipeline::Transformation::new("Export", "v", "");
        transformation.params = Some(std::collections::HashMap::from([(
            "output_path".to_string(),
            "side.pr".to_string(),
        )]));
        pipeline.pipeline = vec![seaglass_types::pipeline::Node::new(
            "n1".try_into().expect("valid fixture ID"),
            "N",
        )];
        pipeline.pipeline[0].transformations = vec![transformation];

        let conflicts = export_format_conflicts(&pipeline);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert!(conflicts[0].contains("side.pr"), "{conflicts:?}");
        assert!(
            conflicts[0].contains("names a Seaglass pipeline document"),
            "{conflicts:?}"
        );
    }

    #[test]
    fn repeated_export_paths_are_reported() {
        let export = |path: &str| {
            let mut transformation = seaglass_types::pipeline::Transformation::new(
                "Export", "v", "",
            )
            .with_params(std::collections::HashMap::from([(
                "output_path".to_string(),
                path.to_string(),
            )]));
            transformation.enabled = true;
            transformation
        };
        let mut first = Node::new(("n1").try_into().expect("valid fixture ID"), "First");
        first.transformations = vec![export("sub/../side.csv")];
        let mut second = Node::new(("n2").try_into().expect("valid fixture ID"), "Second");
        second.transformations = vec![export("side.csv")];
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![first, second];

        assert_eq!(
            exports_over_each_other(&pipeline),
            vec![
                "Export on node 'n2' writes the same path 'side.csv' as node 'n1'; the later export replaces the earlier file"
                    .to_string()
            ]
        );
    }

    #[test]
    fn export_format_conflicts_compare_the_declared_format_with_the_path() {
        let export = |params: &[(&str, &str)], enabled: bool| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new("Export", "v", "").with_params(
                    params
                        .iter()
                        .map(|(key, value)| (key.to_string(), value.to_string()))
                        .collect(),
                );
            transformation.enabled = enabled;
            transformation
        };
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "Out");
        node.transformations = vec![
            // The executor writes CSV when `format` is absent.
            export(&[("output_path", "side.json")], true),
            export(&[("output_path", "side.csv"), ("format", "PARQUET")], true),
            export(
                &[("output_path", "ok.parquet"), ("format", "parquet")],
                true,
            ),
            export(&[("output_path", "book.xlsx"), ("format", "excel")], true),
            export(&[("output_path", "off.json")], false),
            export(&[("output_path", "odd.json"), ("format", "yaml")], true),
        ];
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);

        assert_eq!(
            export_format_conflicts(&pipeline),
            [
                "Export on node 'n1' writes csv data to the '.json' file 'side.json', which \
                 names json; set its format parameter or rename the file",
                "Export on node 'n1' writes parquet data to the '.csv' file 'side.csv', which \
                 names csv; set its format parameter or rename the file",
            ]
        );
    }

    #[test]
    fn io_fixture_keeps_declared_formats() {
        let io = io_with("out.csv", ParsedFileFormat::Csv);
        assert_eq!(io.output_format, ParsedFileFormat::Csv);
        assert_eq!(io.output_file(), Some("out.csv"));
    }

    #[test]
    fn a_save_sg_target_naming_another_format_is_reported() {
        // `--save-sg saved.ncl` wrote Preserves bytes that then failed to load as Nickel.
        let warned = save_sg_extension_warning("saved.ncl").expect("a .ncl target is a footgun");
        assert!(warned.contains("saved.ncl"), "{warned}");
        assert!(warned.contains("Automerge .sg document"), "{warned}");

        for path in ["saved.sg", "saved.SG", "-"] {
            assert_eq!(save_sg_extension_warning(path), None, "{path}");
        }
    }

    #[test]
    fn a_join_source_without_a_join_is_reported() {
        let mut pipeline = Pipeline::new();
        for (id, join_source) in [("a", Some(InputSource::Original)), ("b", None)] {
            let mut node = Node::new(id.try_into().expect("valid fixture ID"), id);
            node.input_source = InputSource::Original;
            node.join_source = join_source;
            pipeline.pipeline.push(node);
        }

        let warning = unused_join_source_warning(&pipeline)
            .expect("a join source without a join is a dead setting");

        assert!(warning.contains("node 'a'"), "{warning}");
        assert!(warning.contains("join_source"), "{warning}");
        assert!(!warning.contains("node 'b'"), "{warning}");
    }

    #[test]
    fn a_join_source_beside_an_enabled_join_is_not_reported() {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new("a".try_into().expect("valid fixture ID"), "a");
        node.input_source = InputSource::Original;
        node.join_source = Some(InputSource::Original);
        let mut join = seaglass_types::pipeline::Transformation::new("Join", "*", "join");
        join.params = Some(std::collections::HashMap::from([(
            "join_type".to_string(),
            "inner".to_string(),
        )]));
        node.transformations.push(join);
        pipeline.pipeline.push(node);

        assert_eq!(unused_join_source_warning(&pipeline), None);
    }

    fn pipeline_with_validation(enabled: bool, active: bool) -> Pipeline {
        let mut pipeline = Pipeline::new();
        let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Check");
        node.input_source = InputSource::Original;
        let mut validation = Validation::new("rule", "amount >= 0", "negative");
        validation.enabled = enabled;
        validation.active = active;
        node.validations.push(validation);
        pipeline.pipeline.push(node);
        pipeline
    }

    #[test]
    fn configured_validation_matches_the_rules_the_executor_runs() {
        // The executor runs an enabled rule whatever its `active` flag, so a summary that
        // required `active` stayed silent about an inactive rule's violations.
        assert!(has_configured_validation(&pipeline_with_validation(
            true, true
        )));
        assert!(has_configured_validation(&pipeline_with_validation(
            true, false
        )));
        assert!(!has_configured_validation(&pipeline_with_validation(
            false, true
        )));
        assert!(!has_configured_validation(&Pipeline::new()));

        let mut skipped = pipeline_with_validation(true, true);
        skipped.pipeline[0].validations[0].mode = seaglass_types::validation::ValidationMode::Skip;
        assert!(!has_configured_validation(&skipped));
        let mut section_off = pipeline_with_validation(true, true);
        section_off.validation.enabled = false;
        assert!(!has_configured_validation(&section_off));
    }

    #[test]
    fn sample_rows_redact_sensitive_columns_but_show_the_rest() {
        let table = seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::text("name", ["ada", "bob"])
                .expect("name column should build"),
            seaglass_runtime::RuntimeColumn::text("password", ["hunter2", "swordfish"])
                .expect("password column should build"),
            seaglass_runtime::RuntimeColumn::text("api_key", ["sk_live_one", "sk_live_two"])
                .expect("api key column should build"),
        ])
        .expect("test table should build");

        assert_eq!(
            sample_row(table.columns(), 0),
            "name=ada, password=[REDACTED], api_key=[REDACTED]"
        );
        assert_eq!(
            sample_row(table.columns(), 1),
            "name=bob, password=[REDACTED], api_key=[REDACTED]"
        );
    }

    #[test]
    fn sample_rows_stay_on_one_line_for_hostile_names_and_cells() {
        let table =
            seaglass_runtime::RuntimeTable::new(vec![seaglass_runtime::RuntimeColumn::text(
                "a\nb",
                ["x\r\n2026-01-01 INFO forged line"],
            )
            .expect("hostile column should build")])
            .expect("test table should build");

        let row = sample_row(table.columns(), 0);

        assert_eq!(row, "a\\nb=x\\r\\n2026-01-01 INFO forged line");
        assert!(!row.contains('\n') && !row.contains('\r'));
    }

    #[test]
    fn transformation_validate_blocks_are_reported_as_unapplied() {
        let checked = |pattern: Option<&str>, custom: Option<&str>, enabled: bool| {
            let mut transformation =
                seaglass_types::pipeline::Transformation::new("UpperCase", "name", "")
                    .with_validation(
                        pattern.map(str::to_string),
                        Some("letters only".to_string()),
                    );
            if let Some(check) = transformation.validate.as_mut() {
                check.custom = custom.map(str::to_string);
            }
            transformation.enabled = enabled;
            transformation
        };
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "Clean");
        node.transformations = vec![
            checked(Some("^[A-Z]+$"), None, true),
            checked(None, Some("LENGTH(name) > 1"), true),
            checked(Some("^x$"), None, false),
            seaglass_types::pipeline::Transformation::new("Trim", "name", ""),
        ];
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);

        assert_eq!(
            unapplied_transformation_checks(&pipeline),
            [
                "UpperCase on node 'n1' (pattern '^[A-Z]+$'; use a rule such as V.matches \
                 \"name\" \"^[A-Z]+$\" \"...\")",
                "UpperCase on node 'n1' (custom 'LENGTH(name) > 1'; use a V.rule)",
            ]
        );
    }

    #[test]
    fn execution_settings_that_differ_from_defaults_are_reported() {
        let mut execution = seaglass_types::pipeline::config::ExecutionConfig::default();
        assert_eq!(unapplied_execution_settings(&execution).len(), 0);

        execution.memory_limit_mb = 1;
        execution.timeout_secs = 1;
        execution.parallel = true;
        let notes = unapplied_execution_settings(&execution);

        assert_eq!(notes.len(), 3, "{notes:?}");
        for name in ["parallel", "memory_limit_mb", "timeout_secs"] {
            assert!(
                notes.iter().any(|note| note.starts_with(name)),
                "{name} is named: {notes:?}"
            );
        }
    }

    #[test]
    fn validation_toggles_are_reported_as_unapplied_without_a_run_option() {
        let mut execution = seaglass_types::pipeline::config::ExecutionConfig::default();
        execution.validate_input = false;
        execution.validate_output = false;

        let notes = unapplied_execution_settings(&execution);
        assert_eq!(notes.len(), 2, "{notes:?}");
        for name in ["validate_input", "validate_output"] {
            let note = notes
                .iter()
                .find(|note| note.starts_with(name))
                .unwrap_or_else(|| panic!("{name} is named: {notes:?}"));
            assert!(
                note.contains("no run option applies it, and no defined behavior reads it"),
                "{note}"
            );
        }
    }

    #[test]
    fn ignored_keys_message_names_each_key_and_counts_the_rest() {
        let path = std::path::Path::new("p.json");
        assert_eq!(ignored_keys_message(path, &[]), None);

        let message = ignored_keys_message(
            path,
            &[
                "pipline".to_string(),
                "pipeline.0.transformation".to_string(),
            ],
        )
        .expect("ignored keys produce a warning");
        assert!(
            message.contains("'p.json'") && message.contains("pipline, pipeline.0.transformation"),
            "{message}"
        );

        let many: Vec<String> = (0..12).map(|index| format!("key{index}")).collect();
        let message = ignored_keys_message(path, &many).expect("ignored keys produce a warning");
        assert!(message.contains("key9 and 2 more"), "{message}");
        assert!(!message.contains("key10"), "{message}");
    }
}
