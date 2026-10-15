fn main_result() -> Result<(), Box<dyn std::error::Error>> {
    let Some(repo_root) = find_repo_root() else {
        return Err("could not locate repository root (no .cairn ancestor)".into());
    };
    let Some(fixture_dir) = resolve_fixture_dir(&repo_root) else {
        return skip_or_require(&format!(
            "fixture cache missing (expected {} or ${ENV_FIXTURE_DIR}); \
             run: cargo run -p seaglass-script-tools --bin fetch-tpch-scale1",
            repo_root.join(DEFAULT_CACHE_RELPATH).display()
        ));
    };

    let mut engine = seaglass_sql::engine::create_engine();
    register_engine_tables(&mut engine, &fixture_dir)?;
    let duckdb = open_duckdb(&fixture_dir)?;

    let mut failures = Vec::new();
    let mut matched = 0usize;
    for (query_id, sql) in SUPPORTED_QUERIES {
        let answer_path = fixture_dir
            .join(ANSWERS_DIR_NAME)
            .join(format!("{query_id}.out"));
        match run_cross_engine_query(&mut engine, &duckdb, sql, query_id, &answer_path) {
            Ok(summary) => {
                matched += 1;
                println!("duckdb-diff {query_id}: PASS ({summary})");
            }
            Err(reason) => failures.push(format!("{query_id}: {reason}")),
        }
    }

    for (query_id, reason) in DEFERRED_QUERIES {
        println!("duckdb-diff {query_id}: DEFERRED ({reason})");
    }

    if failures.is_empty() {
        println!(
            "duckdb differential rail: {matched} supported queries agree \
             across two independent engines and match official answers"
        );
        return Ok(());
    }
    Err(format!(
        "{} of {} supported queries diverged:\n{}",
        failures.len(),
        SUPPORTED_QUERIES.len(),
        failures.join("\n")
    )
    .into())
}

#[test]
fn duckdb_cross_engine_supported_queries_agree_and_classify(
) -> Result<(), Box<dyn std::error::Error>> {
    main_result()
}

fn skip_or_require(reason: &str) -> Result<(), Box<dyn std::error::Error>> {
    let is_required = std::env::var(ENV_REQUIRE_FIXTURES).is_ok_and(|value| value == REQUIRE_VALUE);
    if is_required {
        return Err(reason.into());
    }
    println!("duckdb-diff SKIP: {reason}");
    Ok(())
}

fn find_repo_root() -> Option<std::path::PathBuf> {
    let mut candidate = std::env::current_dir().ok()?;
    loop {
        if candidate.join(LIFECYCLE_MARKER_DIR).exists() {
            return Some(candidate);
        }
        if !candidate.pop() {
            return None;
        }
    }
}

fn resolve_fixture_dir(repo_root: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Ok(from_env) = std::env::var(ENV_FIXTURE_DIR) {
        let dir = std::path::PathBuf::from(from_env);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    let default_dir = repo_root.join(DEFAULT_CACHE_RELPATH);
    default_dir.is_dir().then_some(default_dir)
}

fn register_engine_tables(
    engine: &mut dyn SqlEngine,
    fixture_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    for (table_name, file_name) in TABLE_FILES {
        let path = fixture_dir.join(TABLES_DIR_NAME).join(file_name);
        let dataframe = read_parquet_table(&path)?;
        engine
            .register_table(table_name, &dataframe)
            .map_err(|error| format!("register table {table_name}: {error}"))?;
    }
    Ok(())
}

/// Opens an in-memory DuckDB and materializes each pinned table through its
/// native parquet reader, so DuckDB owns an independent data path.
fn open_duckdb(
    fixture_dir: &std::path::Path,
) -> Result<duckdb::Connection, Box<dyn std::error::Error>> {
    let connection = duckdb::Connection::open_in_memory()
        .map_err(|error| format!("open in-memory DuckDB: {error}"))?;
    for (table_name, file_name) in TABLE_FILES {
        let parquet_path = fixture_dir
            .join(TABLES_DIR_NAME)
            .join(file_name)
            .display()
            .to_string();
        let create_sql =
            format!("CREATE TABLE {table_name} AS SELECT * FROM read_parquet('{parquet_path}')");
        connection
            .execute_batch(&create_sql)
            .map_err(|error| format!("materialize DuckDB table {table_name}: {error}"))?;
    }
    Ok(connection)
}

/// One cross-engine result grid: expected-aligned headers and string rows.
struct Grid {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}
