//! Integration tests for out-of-core chunked streaming, rolling BLAKE3 parity,
//! spill telemetry, explicit eager-operator fallback, and audit receipt wiring.

use polars::prelude::{
    DataFrame, IntoLazy, NamedFrom, ParquetCompression, ParquetReader, ParquetWriter, Series,
};
use polars_io::SerReader;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_pipeline::executor::audit_receipt::{
    attach_out_of_core_telemetry, empty_execution_receipt, ExecutionReceipt,
};
use seaglass_pipeline::executor::ooc::{
    execute_chunked_parquet_to_parquet, plan_out_of_core_execution, rolling_dataframe_blake3,
    stream_lazy_frame_with_budget, LazyStreamRequest, OutOfCorePlanRequest, OutOfCoreTelemetry,
    ParquetChunkRunRequest, StreamingMemoryBudget,
};
use seaglass_pipeline::transformation::{OutputMode, Transformation};
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

const TOTAL_ROWS: usize = 50_000;
const CHUNK_ROWS: usize = 5_000;

fn build_large_test_dataframe(row_count: usize) -> DataFrame {
    let ids: Vec<i64> = (0..row_count).map(|idx| idx as i64).collect();
    let labels: Vec<String> = (0..row_count)
        .map(|idx| format!("record_{:05}", idx))
        .collect();
    let amounts: Vec<f64> = (0..row_count)
        .map(|idx| ((idx % 1_000) as f64) * 1.25)
        .collect();
    let flags: Vec<bool> = (0..row_count).map(|idx| idx % 2 == 0).collect();

    DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids).into(),
            Series::new("label".into(), labels).into(),
            Series::new("amount".into(), amounts).into(),
            Series::new("active".into(), flags).into(),
        ],
    )
    .expect("large synthetic dataframe should construct")
}

fn write_parquet_fixture(path: &Path, frame: &DataFrame) {
    let mut file = File::create(path).expect("fixture parquet file should create");
    let mut owned = frame.clone();
    ParquetWriter::new(&mut file)
        .with_compression(ParquetCompression::Snappy)
        .finish(&mut owned)
        .expect("fixture parquet should write");
}

fn read_parquet_full(path: &Path) -> DataFrame {
    let file = File::open(path).expect("output parquet file should open");
    ParquetReader::new(file)
        .finish()
        .expect("output parquet should read")
}

fn uppercase_label_transform() -> Transformation {
    Transformation {
        index: 0,
        type_name: "UpperCase".parse().expect("UpperCase should parse"),
        column: "label".to_string(),
        params: None,
        where_clause: None,
        enabled: true,
        output_mode: OutputMode::Replace,
        description: String::new(),
        validate: None,
    }
}

fn sort_by_id_desc_transform() -> Transformation {
    let mut params = HashMap::new();
    params.insert("ascending".to_string(), "false".to_string());
    Transformation {
        index: 0,
        type_name: "Sort".parse().expect("Sort should parse"),
        column: "id".to_string(),
        params: Some(params),
        where_clause: None,
        enabled: true,
        output_mode: OutputMode::Replace,
        description: String::new(),
        validate: None,
    }
}

#[test]
fn chunked_parquet_streaming_50k_rows_matches_single_shot_blake3() {
    let temp = tempfile::tempdir().expect("tempdir should create");
    let input_path = temp.path().join("input_50k.parquet");
    let output_path = temp.path().join("output_50k.parquet");

    let source_df = build_large_test_dataframe(TOTAL_ROWS);
    write_parquet_fixture(&input_path, &source_df);

    let transform = uppercase_label_transform();
    let streaming_exec =
        seaglass_pipeline::streaming::transformations::StreamingTransformationExecutor::try_new()
            .expect("streaming executor should init");
    let single_shot_df = streaming_exec
        .apply_transformations(source_df.clone().lazy(), std::slice::from_ref(&transform))
        .expect("single-shot transform should build")
        .collect_in_memory()
        .expect("single-shot transform should collect");
    let single_shot_digest =
        rolling_dataframe_blake3(&single_shot_df).expect("single-shot digest should compute");

    let budget = StreamingMemoryBudget {
        max_memory_bytes: 64 * 1024 * 1024,
        target_chunk_rows: CHUNK_ROWS,
        spill_enabled: true,
    };
    let run = execute_chunked_parquet_to_parquet(&ParquetChunkRunRequest {
        input_path: &input_path,
        output_path: &output_path,
        budget: &budget,
        transformations: std::slice::from_ref(&transform),
        spill_dir: Some(temp.path()),
    })
    .expect("chunked parquet streaming should succeed");

    assert!(run.plan.out_of_core_active);
    assert_eq!(run.plan.estimated_chunks, 10);
    assert_eq!(run.plan.max_chunk_rows, CHUNK_ROWS);
    assert_eq!(run.plan.fallback_reason, None);

    assert!(run.telemetry.out_of_core_active);
    assert_eq!(run.telemetry.chunks_processed, 10);
    assert_eq!(run.telemetry.total_rows_streamed, TOTAL_ROWS as u64);
    assert_eq!(run.telemetry.peak_batch_rows, CHUNK_ROWS);
    assert_eq!(run.telemetry.fallback_reason, None);
    assert_eq!(run.rolling_blake3_hex, single_shot_digest);

    let read_back_df = read_parquet_full(&output_path);
    assert_eq!(read_back_df.height(), TOTAL_ROWS);
    let read_back_digest =
        rolling_dataframe_blake3(&read_back_df).expect("read-back digest should compute");
    assert_eq!(read_back_digest, single_shot_digest);
}

#[test]
fn lazy_frame_streaming_with_tight_memory_budget_spills_and_matches_blake3() {
    let temp = tempfile::tempdir().expect("tempdir should create");
    let spill_dir = temp.path().join("spill");
    let source_df = build_large_test_dataframe(TOTAL_ROWS);
    let single_shot_digest =
        rolling_dataframe_blake3(&source_df).expect("single-shot digest should compute");

    // 256 KiB budget triggers spill across 50,000 rows while keeping chunks bounded.
    let budget = StreamingMemoryBudget {
        max_memory_bytes: 256 * 1024,
        target_chunk_rows: CHUNK_ROWS,
        spill_enabled: true,
    };
    let mut observed_rows: usize = 0;
    let mut max_observed_batch: usize = 0;

    let result = stream_lazy_frame_with_budget(
        LazyStreamRequest {
            lazy_frame: source_df.lazy(),
            estimated_total_rows: Some(TOTAL_ROWS as u64),
            estimated_row_bytes: Some(32),
            operator_names: &["UpperCase", "Filter"],
            budget: &budget,
            spill_dir: Some(&spill_dir),
        },
        &mut |chunk| {
            observed_rows += chunk.height();
            max_observed_batch = max_observed_batch.max(chunk.height());
            Ok(())
        },
    )
    .expect("lazy frame streaming should succeed");

    assert!(result.plan.out_of_core_active);
    assert!(result.telemetry.out_of_core_active);
    assert_eq!(observed_rows, TOTAL_ROWS);
    assert_eq!(result.telemetry.total_rows_streamed, TOTAL_ROWS as u64);
    assert_eq!(result.telemetry.chunks_processed, 10);
    assert_eq!(result.telemetry.peak_batch_rows, CHUNK_ROWS);
    assert_eq!(max_observed_batch, CHUNK_ROWS);
    assert!(
        result.telemetry.spill_files_written > 0,
        "tight memory budget with spill_enabled should record spill files"
    );
    assert_eq!(result.telemetry.fallback_reason, None);
    assert_eq!(result.rolling_blake3_hex, single_shot_digest);

    // Spill files must be cleaned up automatically after the run.
    if spill_dir.exists() {
        let remaining: Vec<_> = std::fs::read_dir(&spill_dir)
            .expect("spill dir should read")
            .collect();
        assert_eq!(
            remaining.len(),
            0,
            "temporary spill files must be removed after completion"
        );
    }
}

#[test]
fn eager_only_operator_records_explicit_fallback_telemetry_and_parity() {
    let temp = tempfile::tempdir().expect("tempdir should create");
    let input_path = temp.path().join("input_sort.parquet");
    let output_path = temp.path().join("output_sort.parquet");

    let source_df = build_large_test_dataframe(2_500);
    write_parquet_fixture(&input_path, &source_df);

    let sort_transform = sort_by_id_desc_transform();
    let budget = StreamingMemoryBudget {
        max_memory_bytes: 64 * 1024 * 1024,
        target_chunk_rows: 500,
        spill_enabled: true,
    };

    let run = execute_chunked_parquet_to_parquet(&ParquetChunkRunRequest {
        input_path: &input_path,
        output_path: &output_path,
        budget: &budget,
        transformations: std::slice::from_ref(&sort_transform),
        spill_dir: Some(temp.path()),
    })
    .expect("eager fallback should succeed with explicit telemetry");

    assert!(!run.plan.out_of_core_active);
    let plan_reason = run
        .plan
        .fallback_reason
        .as_deref()
        .expect("eager-only operator must never silently drop streaming");
    assert!(
        plan_reason.contains("Sort"),
        "fallback reason should identify eager operator: {plan_reason}"
    );

    assert!(!run.telemetry.out_of_core_active);
    assert_eq!(run.telemetry.fallback_reason.as_deref(), Some(plan_reason));
    assert_eq!(run.telemetry.chunks_processed, 1);
    assert_eq!(run.telemetry.total_rows_streamed, 2_500);

    let read_back = read_parquet_full(&output_path);
    assert_eq!(read_back.height(), 2_500);
    let first_id = read_back
        .column("id")
        .expect("id column should exist")
        .i64()
        .expect("id should be i64")
        .get(0);
    assert_eq!(first_id, Some(2_499));
    assert_eq!(
        rolling_dataframe_blake3(&read_back).expect("digest should compute"),
        run.rolling_blake3_hex
    );
}

#[test]
fn planner_rejects_zero_budget_and_clamps_chunks_for_memory_limit() {
    let zero_mem = StreamingMemoryBudget {
        max_memory_bytes: 0,
        target_chunk_rows: 1_000,
        spill_enabled: true,
    };
    let err = plan_out_of_core_execution(&OutOfCorePlanRequest {
        estimated_total_rows: Some(10_000),
        estimated_row_bytes: Some(64),
        operator_names: &["Filter"],
        budget: &zero_mem,
    })
    .expect_err("zero max_memory_bytes must fail");
    assert!(err.to_string().contains("max_memory_bytes"));

    let tight_budget = StreamingMemoryBudget {
        max_memory_bytes: 10_000,
        target_chunk_rows: 5_000,
        spill_enabled: true,
    };
    let plan = plan_out_of_core_execution(&OutOfCorePlanRequest {
        estimated_total_rows: Some(1_000),
        estimated_row_bytes: Some(100),
        operator_names: &["Filter"],
        budget: &tight_budget,
    })
    .expect("tight budget should clamp chunk rows deterministically");
    assert!(plan.out_of_core_active);
    assert_eq!(plan.max_chunk_rows, 100);
    assert_eq!(plan.estimated_chunks, 10);
    assert_eq!(plan.fallback_reason, None);

    let no_spill_budget = StreamingMemoryBudget {
        max_memory_bytes: 64,
        target_chunk_rows: 1_000,
        spill_enabled: false,
    };
    let fallback_plan = plan_out_of_core_execution(&OutOfCorePlanRequest {
        estimated_total_rows: Some(500),
        estimated_row_bytes: Some(256),
        operator_names: &["Filter"],
        budget: &no_spill_budget,
    })
    .expect("oversized row with spill disabled should return explicit fallback");
    assert!(!fallback_plan.out_of_core_active);
    assert!(fallback_plan.fallback_reason.is_some());
}

#[test]
fn execution_receipt_out_of_core_telemetry_omits_none_and_roundtrips_some() {
    let mut receipt = empty_execution_receipt();
    assert_eq!(receipt.out_of_core, None);
    let without_ooc = serde_json::to_string(&receipt).expect("receipt without ooc should encode");
    assert!(
        !without_ooc.contains("\"out_of_core\""),
        "out_of_core must be omitted when None to preserve receipt parity"
    );

    let telemetry = OutOfCoreTelemetry {
        out_of_core_active: true,
        chunks_processed: 10,
        total_rows_streamed: 50_000,
        peak_batch_rows: 5_000,
        spill_files_written: 2,
        fallback_reason: None,
    };
    attach_out_of_core_telemetry(&mut receipt, telemetry.clone())
        .expect("redaction-safe telemetry should attach");

    let encoded = serde_json::to_string(&receipt).expect("receipt with ooc should encode");
    let decoded: ExecutionReceipt =
        serde_json::from_str(&encoded).expect("receipt with ooc should decode");
    assert_eq!(decoded.out_of_core, Some(telemetry));

    // Secret markers in fallback_reason must fail closed during receipt projection.
    let unsafe_telemetry = OutOfCoreTelemetry {
        out_of_core_active: false,
        chunks_processed: 1,
        total_rows_streamed: 10,
        peak_batch_rows: 10,
        spill_files_written: 0,
        fallback_reason: Some("fallback token=supersecret".to_string()),
    };
    let reject = attach_out_of_core_telemetry(&mut receipt, unsafe_telemetry);
    assert!(
        reject.is_err(),
        "receipt projection must reject non-redacted fallback_reason"
    );
}
