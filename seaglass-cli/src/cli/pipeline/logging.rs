/// Imperative shell: logs detailed pipeline information.
pub fn details(pipeline: &seaglass_types::pipeline::Pipeline) {
    tracing::info!("Pipeline loaded with {} nodes", pipeline.pipeline.len());
    for (index, node) in pipeline.pipeline.iter().enumerate() {
        node_details(index, node);
    }
}

/// Imperative shell: logs details for a single node.
fn node_details(index: usize, node: &seaglass_types::pipeline::Node) {
    debug_assert!(!node.id.is_empty());
    debug_assert!(!node.name.is_empty());

    tracing::info!(
        "Node {}: {} (source: {})",
        index,
        node.name,
        node.input_source
    );

    if !node.validations.is_empty() {
        tracing::info!("  Has {} validation rules", node.validations.len());
        for (validation_index, validation) in node.validations.iter().enumerate() {
            tracing::info!(
                "    Validation {}: {} (enabled: {})",
                validation_index,
                validation.name,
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
            transform.type_name,
            transform.column
        );
    }
}

/// Imperative shell: logs execution results and statistics.
pub fn results(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: &seaglass_runtime::RuntimeTable,
    matches: &clap::ArgMatches,
) {
    let is_verbose = matches.get_flag("verbose");

    tracing::info!("Pipeline execution complete:");
    tracing::info!("  Original rows: {}", pipeline.original_df.height());
    tracing::info!("  Final rows: {}", result_table.row_count());

    filtering(pipeline, result_table);
    sample(result_table);

    if is_verbose {
        print_verbose_results(pipeline, result_table);
    }
}

/// Imperative shell: logs filtering results.
fn filtering(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: &seaglass_runtime::RuntimeTable,
) {
    let final_rows = u64::from(result_table.row_count());
    let Ok(original_rows) = u64::try_from(pipeline.original_df.height()) else {
        tracing::error!("original row count exceeds runtime display range");
        return;
    };
    if final_rows < original_rows {
        tracing::info!(
            "Validation filtered out {} rows",
            original_rows.saturating_sub(final_rows)
        );
    } else {
        tracing::warn!("No rows were filtered by validation rules!");
    }
}

/// Imperative shell: logs a sample of the output data.
fn sample(result_table: &seaglass_runtime::RuntimeTable) {
    const SAMPLE_ROWS: u32 = 3;

    tracing::info!("Output data sample (first {SAMPLE_ROWS} rows):");
    let row_count = result_table.row_count().min(SAMPLE_ROWS);
    for row_index in 0..row_count {
        let Ok(storage_index) = usize::try_from(row_index) else {
            tracing::error!("runtime row index exceeds platform range: {row_index}");
            continue;
        };
        let row = result_table
            .columns()
            .iter()
            .map(|column| {
                let value = column
                    .values()
                    .get(storage_index)
                    .map_or_else(String::new, seaglass_runtime::RuntimeValue::as_display_text);
                format!("{}={value}", column.name())
            })
            .collect::<Vec<_>>()
            .join(", ");
        tracing::info!("{row}");
    }
}

/// Imperative shell: prints verbose results to stdout.
fn print_verbose_results(
    pipeline: &seaglass_types::pipeline::Pipeline,
    result_table: &seaglass_runtime::RuntimeTable,
) {
    println!(
        "Pipeline execution complete: {} rows, {} columns",
        result_table.row_count(),
        result_table.column_count()
    );
    if let Some(output_file) = pipeline.io.output_file.as_ref() {
        println!("Saving output to: {output_file}");
    } else {
        eprintln!("Warning: Output file not set after validation");
    }
}
