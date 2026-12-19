#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_LIVE_BENCH_ROWS: usize = 20_000;

#[cfg(feature = "postgres-rust-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambient_clock,
        reason = "the opt-in live benchmark measures wall-clock elapsed time for its report"
    )
)]
fn postgres_live_bench_round(
    table: &PostgresLiveSinkTable<'_>,
    path: PostgresLiveSinkPath,
    rows: &PostgresMaterializedRows,
) -> Result<(), String> {
    table.truncate()?;
    let started = std::time::Instant::now();
    let material = table.write(path, rows)?;
    let elapsed = started.elapsed();
    assert_eq!(material.row_count, Some(rows.row_count));
    assert!(elapsed.as_nanos() > 0);
    let bench_rows = u32::try_from(rows.row_count).map_err(|error| error.to_string())?;
    let rows_per_second = f64::from(bench_rows) / elapsed.as_secs_f64();
    println!(
        "postgres sink bench: table={} path={path:?} rows={} elapsed_ms={} rows_per_sec={rows_per_second:.0}",
        table.table,
        rows.row_count,
        elapsed.as_millis()
    );
    Ok(())
}

/// Bounded rows/sec comparison of the COPY and per-row INSERT paths. Opt in
/// with `SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_BENCH=1` in addition to the live
/// variables; run with `--no-capture` to see the report lines.
#[cfg(feature = "postgres-rust-adapter")]
#[test]
#[ignore = "requires SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_BENCH=1 plus the live scratch variables"]
fn postgres_rust_adapter_live_sink_bench_copy_and_insert() -> Result<(), String> {
    if std::env::var("SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_BENCH").as_deref() != Ok("1") {
        return Err("missing SEAGLASS_POSTGRES_RUST_ADAPTER_LIVE_BENCH=1".to_string());
    }
    let scratch = postgres_live_scratch()?;
    let native = PostgresLiveSinkTable::create(
        &scratch,
        PostgresLiveTableSpec {
            table: "seaglass_live_bench_native",
            columns_ddl: POSTGRES_LIVE_NATIVE_DDL,
        },
    )?;
    let native_rows = postgres_live_native_rows(POSTGRES_LIVE_BENCH_ROWS)?;
    assert_eq!(native.copy_plan(&native_rows)?.staging, None);
    postgres_live_bench_round(&native, PostgresLiveSinkPath::Append, &native_rows)?;
    postgres_live_bench_round(&native, PostgresLiveSinkPath::Upsert, &native_rows)?;
    let mixed = PostgresLiveSinkTable::create(
        &scratch,
        PostgresLiveTableSpec {
            table: "seaglass_live_bench_mixed",
            columns_ddl: POSTGRES_LIVE_MIXED_DDL,
        },
    )?;
    let mixed_rows = postgres_live_mixed_rows(POSTGRES_LIVE_BENCH_ROWS)?;
    assert!(mixed.copy_plan(&mixed_rows)?.staging.is_some());
    postgres_live_bench_round(&mixed, PostgresLiveSinkPath::Append, &mixed_rows)?;
    postgres_live_bench_round(&mixed, PostgresLiveSinkPath::Upsert, &mixed_rows)?;
    native.drop_table()?;
    mixed.drop_table()
}
