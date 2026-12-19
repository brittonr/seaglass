//! Imperative shell for one admitted benchmark scale profile.

use polars::prelude::SerReader;

const PROFILE_PATH: &str = "docs/benchmark-scale-profiles.ncl";
const DEFAULT_CACHE_ROOT: &str = "target/benchmark-data";
const CACHE_DIRECTORY_NAME: &str = "benchmark-scale-executor-cache";
const CACHE_EXPIRATION_SECONDS: u64 = 3_600;
const CACHE_MAX_SIZE_MB: u64 = 512;
const SCALE_NODE_ID: &str = "benchmark-scale-node";
const SCALE_NODE_NAME: &str = "Benchmark scale node";
const SCALE_TRANSFORMATION_DESCRIPTION: &str = "Normalize the first string column";
const TYPE_CONFIDENCE_THRESHOLD: f32 = 0.7;

pub struct RunRequest<'a> {
    pub repo_root: &'a std::path::Path,
    pub profile_id: &'a str,
    pub cache_root: Option<&'a std::path::Path>,
    pub receipt_path: &'a std::path::Path,
}

pub fn load_catalog(
    repo_root: &std::path::Path,
) -> Result<super::core::ProfileCatalog, Box<dyn std::error::Error>> {
    let catalog: super::core::ProfileCatalog =
        seaglass_nickel_eval::evaluate_file(&repo_root.join(PROFILE_PATH))?;
    super::core::validate_catalog(&catalog)?;
    Ok(catalog)
}

pub fn run_profile(request: RunRequest<'_>) -> Result<super::core::ScaleReceipt, String> {
    let catalog = load_catalog(request.repo_root).map_err(|error| error.to_string())?;
    let profile = catalog
        .profiles
        .iter()
        .find(|profile| profile.id == request.profile_id)
        .ok_or_else(|| format!("unknown benchmark scale profile `{}`", request.profile_id))?;
    let cache_root = request
        .cache_root
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| request.repo_root.join(DEFAULT_CACHE_ROOT));
    let artifact_path = cache_root.join(&profile.cache_path);
    let artifact = verify_artifact(profile, &artifact_path)?;
    let dataframe = load_dataframe(profile, &artifact.bytes)?;
    let row_count = u64::try_from(dataframe.height())
        .map_err(|error| format!("row count conversion: {error}"))?;
    if row_count == 0 || row_count > profile.caps.max_rows {
        return Err(format!(
            "profile `{}` row count {row_count} exceeds cap {}",
            profile.id, profile.caps.max_rows
        ));
    }

    let started = std::time::Instant::now();
    let cache_dir = cache_root.join(CACHE_DIRECTORY_NAME).join(&profile.id);
    if cache_dir.exists() {
        std::fs::remove_dir_all(&cache_dir)
            .map_err(|error| format!("reset executor cache {}: {error}", cache_dir.display()))?;
    }
    let mut pipeline = benchmark_pipeline(&dataframe)?;
    let options = execution_options(profile, &cache_dir)?;
    let first = seaglass_pipeline::executor::execute_pipeline_with_options(
        &mut pipeline,
        Some(dataframe.clone()),
        options.clone(),
    )
    .map_err(|error| format!("first executor run: {error}"))?;
    reset_runtime_cache_state(&mut pipeline);
    let replay = seaglass_pipeline::executor::execute_pipeline_with_options(
        &mut pipeline,
        Some(dataframe),
        options,
    )
    .map_err(|error| format!("cache replay executor run: {error}"))?;
    let receipt = build_receipt(ReceiptInput {
        profile,
        artifact,
        rows_observed: row_count,
        elapsed_ms: started.elapsed().as_millis(),
        first: &first,
        replay: &replay,
    })?;
    super::core::validate_receipt(&receipt)?;
    write_receipt(request.receipt_path, &receipt)?;
    Ok(receipt)
}

struct VerifiedArtifact {
    bytes: Vec<u8>,
    byte_count: u64,
    digest: String,
}

fn verify_artifact(
    profile: &super::core::ScaleProfile,
    path: &std::path::Path,
) -> Result<VerifiedArtifact, String> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "missing hash-verified scale cache `{}`: {error}",
            path.display()
        )
    })?;
    let byte_count = metadata.len();
    if byte_count == 0 || byte_count > profile.caps.max_bytes {
        return Err(format!(
            "profile `{}` byte size {byte_count} exceeds cap {}",
            profile.id, profile.caps.max_bytes
        ));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let digest = match profile.identity.mode {
        super::core::IdentityMode::Pinned => {
            let fingerprint = seaglass_content_identity::fingerprint_canonical_bytes(
                seaglass_content_identity::FingerprintDomain::Artifact,
                &bytes,
            );
            if fingerprint.digest != profile.identity.digest {
                return Err(format!(
                    "profile `{}` pinned BLAKE3 identity mismatch",
                    profile.id
                ));
            }
            fingerprint.digest
        }
        super::core::IdentityMode::Sidecar => verify_sidecar_identity(path, &bytes)?,
    };
    Ok(VerifiedArtifact {
        bytes,
        byte_count,
        digest,
    })
}

fn verify_sidecar_identity(path: &std::path::Path, bytes: &[u8]) -> Result<String, String> {
    let sidecar_path = path.with_extension("blake3");
    let expected = std::fs::read_to_string(&sidecar_path).map_err(|error| {
        format!(
            "missing identity sidecar `{}`: {error}",
            sidecar_path.display()
        )
    })?;
    let expected = expected.trim();
    super::core::validate_digest(expected)?;
    let actual = blake3::hash(bytes).to_hex().to_string();
    if actual != expected {
        return Err(format!("BLAKE3 sidecar mismatch for `{}`", path.display()));
    }
    Ok(actual)
}

fn load_dataframe(
    profile: &super::core::ScaleProfile,
    bytes: &[u8],
) -> Result<polars::prelude::DataFrame, String> {
    match profile.format {
        super::core::DatasetFormat::OneBrcSemicolon => load_one_brc(bytes),
        super::core::DatasetFormat::Parquet => {
            polars_io::prelude::ParquetReader::new(std::io::Cursor::new(bytes))
                .finish()
                .map_err(|error| format!("parse scale Parquet: {error}"))
        }
        super::core::DatasetFormat::Csv => load_csv(bytes),
    }
}

fn load_csv(bytes: &[u8]) -> Result<polars::prelude::DataFrame, String> {
    polars_io::prelude::CsvReadOptions::default()
        .with_has_header(true)
        .into_reader_with_file_handle(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|error| format!("parse scale CSV: {error}"))
}

fn load_one_brc(bytes: &[u8]) -> Result<polars::prelude::DataFrame, String> {
    let input =
        std::str::from_utf8(bytes).map_err(|error| format!("1BRC cache is not UTF-8: {error}"))?;
    let config = seaglass_data_io::csv::CsvConfig {
        separator_byte: b';',
        quote_char: None,
        has_header: false,
        null_values: vec![String::new()],
        truncate_ragged_lines: false,
        schema_inference_rows: None,
        try_parse_dates: false,
        comment_prefix: None,
        enable_type_inference: true,
        type_inference_rows: None,
        type_confidence_threshold: TYPE_CONFIDENCE_THRESHOLD,
    };
    seaglass_data_io::csv::read_csv_to_dataframe_with_config(input, &config)
        .map_err(|error| format!("parse 1BRC scale cache: {error}"))
}

fn benchmark_pipeline(
    dataframe: &polars::prelude::DataFrame,
) -> Result<seaglass_types::pipeline::Pipeline, String> {
    let first_string_column = dataframe
        .get_column_names()
        .iter()
        .find(|name| {
            dataframe
                .column(name)
                .is_ok_and(|column| column.dtype() == &polars::prelude::DataType::String)
        })
        .ok_or_else(|| {
            "scale benchmark pipeline needs at least one String column for the Trim probe"
                .to_string()
        })?
        .to_string();
    let mut pipeline = seaglass_types::pipeline::Pipeline::new();
    pipeline.file_loaded = true;
    let mut node = seaglass_types::pipeline::Node::new((SCALE_NODE_ID).try_into().expect("valid fixture ID"), SCALE_NODE_NAME);
    node.input_source = seaglass_types::pipeline::InputSource::Original;
    node.transformations
        .push(seaglass_types::pipeline::Transformation::new(
            "Trim",
            &first_string_column,
            SCALE_TRANSFORMATION_DESCRIPTION,
        ));
    pipeline.pipeline.push(node);
    Ok(pipeline)
}

fn execution_options(
    profile: &super::core::ScaleProfile,
    cache_dir: &std::path::Path,
) -> Result<seaglass_pipeline::executor::ExecutionOptions, String> {
    let cache =
        seaglass_pipeline::cache::NativeCacheAdapter::new(seaglass_pipeline::cache::CacheConfig {
            cache_dir: cache_dir.to_path_buf(),
            max_size_mb: CACHE_MAX_SIZE_MB,
            expiration_seconds: CACHE_EXPIRATION_SECONDS,
            compress: true,
        })
        .map_err(|error| format!("initialize scale cache: {error}"))?;
    let mut options = seaglass_pipeline::executor::ExecutionOptions::new();
    options.enable_cache = profile.executor.caching;
    options.cache = seaglass_pipeline::cache::port::CacheCapability::enabled(cache);
    options.track_memory = profile.executor.memory_tracking;
    options.enable_memory_budget = true;
    options.memory_budget_mb = Some(profile.caps.memory_mb);
    // Scale profiles run arbitrarily large rows; lift the closed execution-sink
    // row bound to the operator-declared profile cap and drop the byte bound.
    options.max_output_rows = Some(usize::try_from(profile.caps.max_rows).unwrap_or(usize::MAX));
    options.max_output_estimated_bytes = Some(usize::MAX);
    options.fully_lazy_execution = false;
    options.execution_timestamp = Some(chrono::DateTime::UNIX_EPOCH);
    options.require_explicit_execution_timestamp = true;
    Ok(options)
}

fn reset_runtime_cache_state(pipeline: &mut seaglass_types::pipeline::Pipeline) {
    for node in &mut pipeline.pipeline {
        node.output_df = None;
        node.last_input_hash = None;
        node.last_output_hash = None;
        node.dirty = true;
    }
}

struct ReceiptInput<'a> {
    profile: &'a super::core::ScaleProfile,
    artifact: VerifiedArtifact,
    rows_observed: u64,
    elapsed_ms: u128,
    first: &'a seaglass_pipeline::executor::ExecutionResult,
    replay: &'a seaglass_pipeline::executor::ExecutionResult,
}

fn build_receipt(input: ReceiptInput<'_>) -> Result<super::core::ScaleReceipt, String> {
    let tracker = input
        .first
        .memory_stats
        .as_ref()
        .ok_or("executor omitted required memory tracker")?;
    let mut node_memory = tracker
        .node_stats
        .iter()
        .map(|(node_id, stats)| super::core::NodeMemoryReceipt {
            node_id: node_id.clone(),
            peak_memory_bytes: stats.peak_memory_bytes,
            current_memory_bytes: stats.current_memory_bytes,
            rows_processed: stats.rows_processed,
            columns: stats.columns,
        })
        .collect::<Vec<_>>();
    node_memory.sort_unstable_by(|left, right| left.node_id.cmp(&right.node_id));
    Ok(super::core::ScaleReceipt {
        schema: super::core::RECEIPT_SCHEMA.to_string(),
        profile_id: input.profile.id.clone(),
        dataset: input.profile.dataset.clone(),
        source: input.profile.source.clone(),
        revision: input.profile.revision.clone(),
        dataset_digest: input.artifact.digest,
        caps: input.profile.caps.clone(),
        executor: input.profile.executor.clone(),
        outcome: "passed".to_string(),
        rows_observed: input.rows_observed,
        bytes_observed: input.artifact.byte_count,
        elapsed_ms: input.elapsed_ms,
        node_memory,
        cache: super::core::CacheReceipt {
            first_run_hits: input.first.cache_hits,
            first_run_misses: input.first.cache_misses,
            replay_hits: input.replay.cache_hits,
            replay_misses: input.replay.cache_misses,
        },
    })
}

fn write_receipt(
    path: &std::path::Path,
    receipt: &super::core::ScaleReceipt,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create receipt directory: {error}"))?;
    }
    let bytes = serde_json::to_vec_pretty(receipt)
        .map_err(|error| format!("serialize scale receipt: {error}"))?;
    std::fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}
