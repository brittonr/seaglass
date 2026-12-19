use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

const VALUES: [Option<f64>; 7] = [Some(1.0), Some(2.0), Some(2.0), Some(3.0), Some(7.5), None, Some(-4.0)];

fn duckdb_value(sql: &str) -> Result<Option<f64>, Box<dyn std::error::Error>> {
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (x DOUBLE, g INTEGER)")?;
    for (index, value) in VALUES.iter().enumerate() {
        let group = i32::from(index % 2 == 0);
        connection.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![value, group])?;
    }
    Ok(connection.query_row(sql, [], |row| row.get::<_, Option<f64>>(0))?)
}

fn seaglass_values(sql: &str) -> Result<Vec<Option<f64>>, Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let groups: Vec<i32> = (0..VALUES.len()).map(|index| i32::from(index % 2 == 0)).collect();
    engine.register_table("t", &df!("x" => VALUES, "g" => groups)?)?;
    Ok(engine.execute_sql(sql)?.column("v")?.cast(&DataType::Float64)?.f64()?.iter().collect())
}

fn close(left: Option<f64>, right: Option<f64>) -> bool {
    match (left, right) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * a.abs().max(1.0),
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn moment_aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    for function in ["SKEWNESS", "KURTOSIS", "KURTOSIS_POP", "PRODUCT"] {
        let whole = format!("SELECT {function}(x) AS v FROM t");
        let ours = seaglass_values(&whole)?;
        let theirs = duckdb_value(&whole)?;
        assert!(close(ours[0], theirs), "{function}: seaglass {ours:?}, duckdb {theirs:?}");
        for group in [0, 1] {
            let grouped = format!("SELECT {function}(x) AS v FROM t WHERE g = {group}");
            let (ours, theirs) = (seaglass_values(&grouped)?, duckdb_value(&grouped)?);
            assert!(close(ours[0], theirs), "{function} g={group}: seaglass {ours:?}, duckdb {theirs:?}");
        }
    }
    // Too few values, or no spread, is NULL.
    assert_eq!(seaglass_values("SELECT KURTOSIS(x) AS v FROM t WHERE x > 2.5")?, [None]);
    assert_eq!(seaglass_values("SELECT KURTOSIS_POP(x) AS v FROM t WHERE x = 2")?, [None]);
    assert_eq!(seaglass_values("SELECT KURTOSIS_POP(x) AS v FROM t WHERE x > 2.5")?, [Some(-2.0)]);
    assert_eq!(seaglass_values("SELECT SKEWNESS(x) AS v FROM t WHERE x = 2")?, [None]);
    assert_eq!(seaglass_values("SELECT PRODUCT(x) AS v FROM t WHERE x > 100")?, [None]);
    // Grouped.
    let grouped = seaglass_values("SELECT g, PRODUCT(x) AS v FROM t GROUP BY g ORDER BY g")?;
    assert_eq!(grouped, [Some(2.0 * 3.0), Some(1.0 * 2.0 * 7.5 * -4.0)]);
    Ok(())
}

#[test]
fn bit_aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let values: [Option<i64>; 5] = [Some(12), Some(10), None, Some(-3), Some(6)];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (x BIGINT)")?;
    for value in values {
        connection.execute("INSERT INTO t VALUES (?)", duckdb::params![value])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("x" => values)?)?;
    for function in ["BIT_AND", "BIT_OR", "BIT_XOR"] {
        for filter in ["", " WHERE x > 0", " WHERE x > 100"] {
            let sql = format!("SELECT {function}(x) AS v FROM t{filter}");
            let theirs: Option<i64> = connection.query_row(&sql, [], |row| row.get(0))?;
            let ours = engine.execute_sql(&sql)?.column("v")?.cast(&DataType::Int64)?.i64()?.get(0);
            assert_eq!(ours, theirs, "{sql}");
        }
    }
    Ok(())
}

#[test]
fn ratio_to_report_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(i64, Option<i64>); 5] = [(1, Some(2)), (1, Some(6)), (2, Some(5)), (2, None), (3, None)];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (g BIGINT, x BIGINT)")?;
    for (group, value) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![group, value])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("g" => rows.map(|row| row.0), "x" => rows.map(|row| row.1))?)?;
    for over in ["OVER ()", "OVER (PARTITION BY g)"] {
        let sql = format!("SELECT g, x, RATIO_TO_REPORT(x) {over} AS v FROM t ORDER BY g, x NULLS LAST");
        // DuckDB has no RATIO_TO_REPORT; give it Oracle's definition.
        let oracle = sql.replace(&format!("RATIO_TO_REPORT(x) {over}"), &format!("CAST(x AS DOUBLE) / SUM(x) {over}"));
        let mut statement = connection.prepare(&oracle)?;
        let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(2))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<f64>> = engine.execute_sql(&sql)?.column("v")?.f64()?.iter().collect();
        assert_eq!(ours, theirs, "{sql}");
    }
    assert!(engine.execute_sql("SELECT RATIO_TO_REPORT(x) AS v FROM t").is_err());
    Ok(())
}

#[test]
fn regression_aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(Option<f64>, Option<f64>); 7] = [
        (Some(1.0), Some(2.0)), (Some(3.0), Some(3.5)), (Some(2.0), None), (None, Some(4.0)),
        (Some(7.0), Some(9.0)), (Some(4.0), Some(5.0)), (Some(4.0), Some(5.0)),
    ];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (y DOUBLE, x DOUBLE)")?;
    for (y, x) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![y, x])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("y" => rows.map(|row| row.0), "x" => rows.map(|row| row.1))?)?;
    let functions = ["REGR_SLOPE", "REGR_INTERCEPT", "REGR_COUNT", "REGR_R2", "REGR_AVGX", "REGR_AVGY", "REGR_SXX", "REGR_SYY", "REGR_SXY"];
    // All rows; a constant x (slope undefined); a constant y (R2 = 1); no pairs.
    for filter in ["", " WHERE x = 5", " WHERE y = 4", " WHERE y > 100"] {
        for function in functions {
            let sql = format!("SELECT {function}(y, x) AS v FROM t{filter}");
            // DuckDB yields NaN where x does not vary; the SQL standard and PostgreSQL say NULL.
            let theirs: Option<f64> = connection.query_row(&sql, [], |row| row.get::<_, Option<f64>>(0))?.filter(|value| !value.is_nan());
            let ours = engine.execute_sql(&sql)?.column("v")?.cast(&DataType::Float64)?.f64()?.get(0);
            assert!(close(ours, theirs), "{sql}: seaglass {ours:?}, duckdb {theirs:?}");
        }
    }
    Ok(())
}

#[test]
fn typeof_uses_duckdb_type_names() -> Result<(), Box<dyn std::error::Error>> {
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch(
        "CREATE TABLE t (i INTEGER, b BIGINT, d DOUBLE, s VARCHAR, f BOOLEAN, day DATE, ts TIMESTAMP, small SMALLINT); \
         INSERT INTO t VALUES (1, 2, 3.5, 'x', true, DATE '2024-01-02', TIMESTAMP '2024-01-02 03:04:05', 7)",
    )?;
    let mut engine = seaglass_sql::engine::create_engine();
    let day = chrono::NaiveDate::from_ymd_opt(2024, 1, 2).ok_or("date")?;
    let frame = df!(
        "i" => [1_i32], "b" => [2_i64], "d" => [3.5_f64], "s" => ["x"], "f" => [true], "day" => [day], "small" => [7_i16]
    )?
    .lazy()
    .with_column(col("day").cast(DataType::Datetime(TimeUnit::Microseconds, None)).alias("ts"))
    .collect()?;
    engine.register_table("t", &frame)?;
    for column in ["i", "b", "d", "s", "f", "day", "ts", "small"] {
        let sql = format!("SELECT TYPEOF({column}) AS v FROM t");
        let theirs: String = connection.query_row(&sql, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        assert_eq!(ours.as_deref(), Some(theirs.as_str()), "{column}");
    }
    let text = engine.execute_sql("SELECT TYPEOF(i) AS v, TYPEOF(i * 1.5) AS w FROM t")?;
    assert_eq!(text.column("w")?.str()?.get(0), Some("DOUBLE"));
    Ok(())
}

#[test]
fn new_aggregates_work_as_partition_windows() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(i64, Option<f64>, Option<f64>); 8] = [
        (1, Some(1.0), Some(2.0)), (1, Some(3.0), Some(3.5)), (1, Some(4.0), Some(1.0)), (1, Some(9.0), Some(7.0)),
        (2, Some(2.0), None), (2, Some(5.0), Some(4.0)), (2, Some(6.0), Some(6.5)), (2, Some(-1.0), Some(0.5)),
    ];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (g BIGINT, y DOUBLE, x DOUBLE)")?;
    for (group, y, x) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?, ?)", duckdb::params![group, y, x])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("g" => rows.map(|row| row.0), "y" => rows.map(|row| row.1), "x" => rows.map(|row| row.2))?)?;
    for call in ["PRODUCT(y)", "SKEWNESS(y)", "KURTOSIS(y)", "REGR_SLOPE(y, x)", "REGR_R2(y, x)", "BIT_XOR(g)"] {
        for over in ["OVER ()", "OVER (PARTITION BY g)"] {
            let sql = format!("SELECT {call} {over} AS v FROM t ORDER BY g, y");
            let mut statement = connection.prepare(&sql)?;
            let theirs: Vec<Option<f64>> = statement
                .query_map([], |row| row.get::<_, Option<f64>>(0))?
                .collect::<Result<_, _>>()?;
            let ours: Vec<Option<f64>> = engine.execute_sql(&sql)?.column("v")?.cast(&DataType::Float64)?.f64()?.iter().collect();
            assert_eq!(ours.len(), theirs.len(), "{sql}");
            for (ours, theirs) in ours.iter().zip(&theirs) {
                assert!(close(*ours, *theirs), "{sql}: seaglass {ours:?}, duckdb {theirs:?}");
            }
        }
    }
    assert!(engine.execute_sql("SELECT PRODUCT(y) OVER (ORDER BY y) AS v FROM t").is_err());
    Ok(())
}

#[test]
fn entropy_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(i64, Option<&str>, Option<i64>); 8] = [
        (1, Some("a"), Some(1)), (1, Some("a"), Some(1)), (1, Some("b"), Some(2)), (1, None, None),
        (2, Some("c"), Some(5)), (2, Some("c"), Some(5)), (2, Some("c"), Some(5)), (2, Some("d"), Some(7)),
    ];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (g BIGINT, s VARCHAR, n BIGINT)")?;
    for (group, text, number) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?, ?)", duckdb::params![group, text, number])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("g" => rows.map(|row| row.0), "s" => rows.map(|row| row.1), "n" => rows.map(|row| row.2))?)?;
    for sql in [
        "SELECT ENTROPY(s) AS v FROM t",
        "SELECT ENTROPY(n) AS v FROM t",
        "SELECT ENTROPY(s) AS v FROM t WHERE g = 2",
        "SELECT ENTROPY(s) AS v FROM t WHERE g > 9",
        "SELECT g, ENTROPY(s) AS v FROM t GROUP BY g ORDER BY g",
    ] {
        let mut statement = connection.prepare(sql)?;
        let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get::<_, Option<f64>>("v"))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<f64>> = engine.execute_sql(sql)?.column("v")?.f64()?.iter().collect();
        assert_eq!(ours.len(), theirs.len(), "{sql}");
        for (ours, theirs) in ours.iter().zip(&theirs) {
            assert!(close(*ours, *theirs), "{sql}: seaglass {ours:?}, duckdb {theirs:?}");
        }
    }
    Ok(())
}

#[test]
fn standard_and_duckdb_aggregate_names_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(i64, Option<f64>, Option<i64>, Option<&str>); 9] = [
        (1, Some(1.5), Some(3), None), (1, Some(2.5), Some(1), Some("a")), (1, None, Some(3), Some("c")),
        (2, Some(-1.0), Some(-2), Some("x")), (2, Some(4.0), Some(8), Some("x")), (2, Some(10.0), Some(8), Some("y")),
        (3, None, None, None), (3, None, None, Some("z")), (4, Some(7.0), Some(5), None),
    ];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (g BIGINT, x DOUBLE, n BIGINT, s VARCHAR)")?;
    for (group, x, n, s) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?, ?, ?)", duckdb::params![group, x, n, s])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => rows.map(|row| row.0), "x" => rows.map(|row| row.1), "n" => rows.map(|row| row.2), "s" => rows.map(|row| row.3))?,
    )?;
    // Numeric results compared with a tolerance (summation order differs in the last digit).
    for call in ["COVAR_POP(x, n)", "COVAR_SAMP(x, n)", "QUANTILE_CONT(x, 0.25)", "QUANTILE_DISC(n, 0.5)", "FIRST(x)", "LAST(n)"] {
        let sql = format!("SELECT g, CAST({call} AS DOUBLE) AS v FROM t GROUP BY g ORDER BY g");
        let mut statement = connection.prepare(&sql)?;
        let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get::<_, Option<f64>>("v"))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<f64>> = engine.execute_sql(&sql)?.column("v")?.f64()?.iter().collect();
        assert_eq!(ours.len(), theirs.len(), "{sql}");
        for (ours, theirs) in ours.iter().zip(&theirs) {
            assert!(close(*ours, *theirs), "{sql}: seaglass {ours:?}, duckdb {theirs:?}");
        }
    }
    // ANY_VALUE skips NULLs: group 1 starts with a NULL `s`, group 3 has one non-NULL.
    let any = engine.execute_sql("SELECT g, ANY_VALUE(s) AS v FROM t GROUP BY g ORDER BY g")?;
    assert_eq!(any.column("v")?.str()?.iter().collect::<Vec<_>>(), [Some("a"), Some("x"), Some("z"), None]);
    Ok(())
}

#[test]
fn lists_cast_to_text_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows: [(i64, Option<i64>, Option<&str>, Option<f64>); 6] = [
        (1, Some(3), Some("b"), Some(1.5)), (1, None, Some("a"), Some(2.0)), (1, Some(1), None, None),
        (2, Some(2), Some("x y"), Some(1e10)), (2, Some(2), Some("x"), Some(0.1)), (3, None, None, None),
    ];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (g BIGINT, n BIGINT, s VARCHAR, x DOUBLE)")?;
    for (group, n, s, x) in rows {
        connection.execute("INSERT INTO t VALUES (?, ?, ?, ?)", duckdb::params![group, n, s, x])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table(
        "t",
        &df!("g" => rows.map(|row| row.0), "n" => rows.map(|row| row.1), "s" => rows.map(|row| row.2), "x" => rows.map(|row| row.3))?,
    )?;
    for call in ["LIST(n ORDER BY n)", "ARRAY_AGG(s ORDER BY s)", "LIST(x ORDER BY x)"] {
        let sql = format!("SELECT g, CAST({call} AS VARCHAR) AS v FROM t GROUP BY g ORDER BY g");
        let mut statement = connection.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get("v"))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{call}");
    }
    Ok(())
}

#[test]
fn distribution_windows_divide_exactly_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let keys: [i64; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    let groups = ["a", "a", "a", "a", "b", "b", "b", "b", "b"];
    let values: [Option<i64>; 9] = [Some(10), Some(20), Some(20), None, Some(5), Some(5), Some(7), None, Some(1)];
    let connection = duckdb::Connection::open_in_memory()?;
    connection.execute_batch("CREATE TABLE t (k BIGINT, g VARCHAR, x BIGINT)")?;
    for index in 0..keys.len() {
        connection.execute("INSERT INTO t VALUES (?, ?, ?)", duckdb::params![keys[index], groups[index], values[index]])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => keys, "g" => groups, "x" => values)?)?;
    // 3 / 5 must be 0.6, not 0.6000000000000001 (Polars divides by a scalar as a reciprocal multiply).
    for window in [
        "CUME_DIST() OVER (PARTITION BY g ORDER BY x)",
        "CUME_DIST() OVER (ORDER BY k)",
        "PERCENT_RANK() OVER (ORDER BY k)",
        "PERCENT_RANK() OVER (PARTITION BY g ORDER BY k)",
    ] {
        let sql = format!("SELECT k, {window} AS v FROM t ORDER BY k");
        let mut statement = connection.prepare(&sql)?;
        let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get("v"))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<f64>> = engine.execute_sql(&sql)?.column("v")?.f64()?.iter().collect();
        assert_eq!(ours, theirs, "{window}");
    }
    Ok(())
}

#[test]
fn population_kurtosis_window_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (x DOUBLE, g INTEGER)")?;
    for (index, value) in VALUES.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![value, i32::from(index % 2 == 0)])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    let groups: Vec<i32> = (0..VALUES.len()).map(|index| i32::from(index % 2 == 0)).collect();
    engine.register_table("t", &df!("x" => VALUES, "g" => groups)?)?;
    let query = "SELECT KURTOSIS_POP(x) OVER (PARTITION BY g) AS v FROM t ORDER BY x NULLS LAST";
    let ours: Vec<Option<f64>> = engine.execute_sql(query)?.column("v")?.cast(&DataType::Float64)?.f64()?.iter().collect();
    let mut statement = duck.prepare(query)?;
    let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
    assert_eq!(ours.len(), theirs.len(), "{query}");
    for (index, (left, right)) in ours.into_iter().zip(theirs).enumerate() {
        assert!(close(left, right), "{query} row {index}: {left:?} vs {right:?}");
    }
    Ok(())
}

#[test]
fn sem_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    for filter in ["", " WHERE g = 0", " WHERE x = 2", " WHERE x > 2.5", " WHERE x > 100"] {
        let query = format!("SELECT SEM(x) AS v FROM t{filter}");
        let ours = seaglass_values(&query)?;
        let theirs = duckdb_value(&query)?;
        assert!(close(ours[0], theirs), "{query}: seaglass {ours:?}, duckdb {theirs:?}");
    }
    Ok(())
}

#[test]
fn sem_window_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (x DOUBLE, g INTEGER)")?;
    for (index, value) in VALUES.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![value, i32::from(index % 2 == 0)])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    let groups: Vec<i32> = (0..VALUES.len()).map(|index| i32::from(index % 2 == 0)).collect();
    engine.register_table("t", &df!("x" => VALUES, "g" => groups)?)?;
    let query = "SELECT SEM(x) OVER (PARTITION BY g) AS v FROM t ORDER BY x NULLS LAST";
    let ours: Vec<Option<f64>> = engine.execute_sql(query)?.column("v")?.cast(&DataType::Float64)?.f64()?.iter().collect();
    let mut statement = duck.prepare(query)?;
    let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
    assert_eq!(ours.len(), theirs.len(), "{query}");
    for (index, (left, right)) in ours.into_iter().zip(theirs).enumerate() {
        assert!(close(left, right), "{query} row {index}: {left:?} vs {right:?}");
    }
    Ok(())
}

#[test]
fn mad_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    for filter in ["", " WHERE g = 0", " WHERE x > 2.5", " WHERE x = 2", " WHERE x > 100"] {
        let query = format!("SELECT MAD(x) AS v FROM t{filter}");
        let ours = seaglass_values(&query)?;
        let theirs = duckdb_value(&query)?;
        assert!(close(ours[0], theirs), "{query}: seaglass {ours:?}, duckdb {theirs:?}");
    }
    let grouped = "SELECT g, MAD(x) AS v FROM t GROUP BY g ORDER BY g";
    let ours = seaglass_values(grouped)?;
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (x DOUBLE, g INTEGER)")?;
    for (index, value) in VALUES.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![value, i32::from(index % 2 == 0)])?;
    }
    let mut statement = duck.prepare(grouped)?;
    let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(1))?.collect::<std::result::Result<_, _>>()?;
    for (index, (left, right)) in ours.into_iter().zip(theirs).enumerate() {
        assert!(close(left, right), "{grouped} row {index}: {left:?} vs {right:?}");
    }
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE u (x DOUBLE); INSERT INTO u VALUES (1),(2),(10),(20);")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("u", &df!("x" => [1.0_f64, 2.0, 10.0, 20.0])?)?;
    let query = "SELECT MAD(x) AS v FROM u";
    let theirs: Option<f64> = duck.query_row(query, [], |row| row.get(0))?;
    let ours = engine.execute_sql(query)?.column("v")?.f64()?.get(0);
    assert!(close(ours, theirs), "{query}: seaglass {ours:?}, duckdb {theirs:?}");
    Ok(())
}

#[test]
fn mad_window_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (x DOUBLE, g INTEGER)")?;
    for (index, value) in VALUES.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![value, i32::from(index % 2 == 0)])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    let groups: Vec<i32> = (0..VALUES.len()).map(|index| i32::from(index % 2 == 0)).collect();
    engine.register_table("t", &df!("x" => VALUES, "g" => groups)?)?;
    let query = "SELECT MAD(x) OVER (PARTITION BY g) AS v FROM t ORDER BY x NULLS LAST";
    let ours: Vec<Option<f64>> = engine.execute_sql(query)?.column("v")?.cast(&DataType::Float64)?.f64()?.iter().collect();
    let mut statement = duck.prepare(query)?;
    let theirs: Vec<Option<f64>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
    assert_eq!(ours.len(), theirs.len(), "{query}");
    for (index, (left, right)) in ours.into_iter().zip(theirs).enumerate() {
        assert!(close(left, right), "{query} row {index}: {left:?} vs {right:?}");
    }
    Ok(())
}

#[test]
fn compensated_sums_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let values = [1.0e16_f64, 1.0, 1.0, -1.0e16];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (x DOUBLE)")?;
    for value in values {
        duck.execute("INSERT INTO t VALUES (?)", duckdb::params![value])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("x" => values)?)?;
    for function in ["FSUM", "FAVG", "SUMKAHAN", "KAHAN_SUM"] {
        for filter in ["", " WHERE 1 = 0"] {
            let query = format!("SELECT CAST({function}(x) AS VARCHAR) AS v FROM t{filter}");
            let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
            let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
            assert_eq!(ours, theirs, "{query}");
        }
    }
    for function in ["FSUM", "FAVG"] {
        let query = format!("SELECT CAST({function}(x) OVER () AS VARCHAR) AS v FROM t");
        let mut statement = duck.prepare(&query)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> = engine.execute_sql(&query)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{query}");
    }
    let grouped = "SELECT CAST(SUM(x) AS VARCHAR) AS plain, CAST(FSUM(x) AS VARCHAR) AS compensated FROM t";
    let result = engine.execute_sql(grouped)?;
    assert_eq!(result.column("plain")?.str()?.get(0), Some("0.0"));
    assert_eq!(result.column("compensated")?.str()?.get(0), Some("2.0"));
    Ok(())
}
