#[cfg(feature = "duckdb-adapter")]
struct DuckDbSinkFixture<'a> {
    path: &'a str,
    table: &'a str,
    write_mode: &'a str,
}

#[cfg(feature = "duckdb-adapter")]
fn build_local_duckdb_sink_params(
    fixture: DuckDbSinkFixture<'_>,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = local_duckdb_params(fixture.path);
    let previous_table = params.insert(
        LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        AbiValue::String(fixture.table.to_string()),
    );
    let previous_write_mode = params.insert(
        LOCAL_DUCKDB_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(fixture.write_mode.to_string()),
    );
    assert!(previous_table.is_none());
    assert!(previous_write_mode.is_none());
    params
}

#[cfg(feature = "duckdb-adapter")]
macro_rules! local_duckdb_sink_params {
    ($path:expr, $table:expr, $write_mode:expr) => {
        build_local_duckdb_sink_params(DuckDbSinkFixture {
            path: $path,
            table: $table,
            write_mode: $write_mode,
        })
    };
}
