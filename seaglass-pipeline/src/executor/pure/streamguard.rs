//! Pure source-bounded streaming eligibility checks and format path matching.

type ExecOptions = super::super::ExecutionOptions;
type Features = super::super::planner::PipelineFeatures;
type RequestPolicy = super::super::planner::StreamingRequestPolicy;

const SOURCE_BOUNDED_FORMAT_CSV: &str = "csv";
const SOURCE_BOUNDED_STREAMING_SUPPORTED_REASON: &str =
    "csv source to csv sink supports source-bounded streaming";
const SOURCE_BOUNDED_CSV_XML_REASON: &str =
    "csv source to generated XML sink supports source-bounded streaming";
const SOURCE_BOUNDED_CSV_XLSX_REASON: &str =
    "csv source to XLSX sink supports source-bounded streaming";
const SOURCE_BOUNDED_NDJSON_SUPPORTED_REASON: &str =
    "explicit NDJSON source to NDJSON sink supports source-bounded streaming";
const SOURCE_BOUNDED_PARQUET_SUPPORTED_REASON: &str =
    "Parquet source to Parquet sink supports row-group-bounded streaming";

pub(in crate::executor) fn source_bounded_supported_reason(
    io: &crate::schema::IoConfig,
) -> &'static str {
    let input_format = io.input_format.as_str();
    let output_format = io.output_format.as_str();
    if matches!(input_format.as_bytes(), b"json") {
        SOURCE_BOUNDED_NDJSON_SUPPORTED_REASON
    } else if matches!(input_format.as_bytes(), b"parquet") {
        SOURCE_BOUNDED_PARQUET_SUPPORTED_REASON
    } else if matches!(input_format.as_bytes(), b"csv")
        && matches!(output_format.as_bytes(), b"xml")
    {
        SOURCE_BOUNDED_CSV_XML_REASON
    } else if matches!(input_format.as_bytes(), b"csv")
        && matches!(output_format.as_bytes(), b"excel")
    {
        SOURCE_BOUNDED_CSV_XLSX_REASON
    } else {
        SOURCE_BOUNDED_STREAMING_SUPPORTED_REASON
    }
}

pub(in crate::executor) fn source_bounded_streaming_rejection(
    pipeline: &crate::schema::Pipeline,
    options: &ExecOptions,
    request: RequestPolicy,
    features: &Features,
    is_input_data_provided: bool,
) -> Option<String> {
    if let Some(reason) = source_bounded_option_rejection(options, request, is_input_data_provided)
    {
        return Some(reason);
    }
    if let Some(reason) = source_bounded_io_rejection(pipeline) {
        return Some(reason);
    }
    if !features.barrier_node_ids.is_empty() {
        return Some(
            "source-bounded streaming does not yet support barrier transformations".to_string(),
        );
    }
    None
}

pub(super) fn source_bounded_option_rejection(
    options: &ExecOptions,
    request: RequestPolicy,
    is_input_data_provided: bool,
) -> Option<String> {
    if request == RequestPolicy::None {
        return Some(super::routing::STREAMING_NOT_REQUESTED_REASON.to_string());
    }
    if is_input_data_provided {
        return Some(
            "supplied in-memory input cannot use source-bounded file streaming".to_string(),
        );
    }
    if options.enable_cache {
        return Some("source-bounded streaming does not yet support cache replay".to_string());
    }
    if options.track_memory {
        return Some("source-bounded streaming does not yet support memory tracking".to_string());
    }
    None
}

pub(super) fn source_bounded_io_rejection(pipeline: &crate::schema::Pipeline) -> Option<String> {
    let [input_path] = pipeline.io.input_files() else {
        return Some("source-bounded streaming requires exactly one file input".to_string());
    };
    let Some(output_path) = pipeline.io.output_file() else {
        return Some("source-bounded streaming requires a file output sink".to_string());
    };
    let input_format = pipeline.io.input_format.as_str();
    let output_format = pipeline.io.output_format.as_str();
    debug_assert_ne!(input_format.len(), 0);
    debug_assert_ne!(output_format.len(), 0);
    if (input_format == "parquet" || output_format == "parquet")
        && (input_format != "parquet" || output_format != "parquet")
    {
        return Some(
            "source-bounded Parquet requires a matching Parquet source and sink".to_string(),
        );
    }
    if input_format == "json" && output_format == "json" {
        if !is_explicit_ndjson_path(input_path) || !is_explicit_ndjson_path(output_path) {
            return Some(
                "source-bounded JSON requires explicit .jsonl/.ndjson source and sink paths; .json keeps array-document compatibility semantics"
                    .to_string(),
            );
        }
    } else if input_format != "parquet" && input_format != SOURCE_BOUNDED_FORMAT_CSV {
        return Some(
            "source-bounded streaming supports only CSV, Parquet, or explicit .jsonl/.ndjson source files"
                .to_string(),
        );
    } else if input_format == SOURCE_BOUNDED_FORMAT_CSV
        && !matches!(output_format, SOURCE_BOUNDED_FORMAT_CSV | "xml" | "excel")
    {
        return Some("source-bounded CSV requires CSV, generated XML, or XLSX sink".to_string());
    }
    None
}

pub(crate) fn is_explicit_ndjson_path(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("jsonl") || extension.eq_ignore_ascii_case("ndjson")
        })
}
