//! List subscripts and DuckDB-named list functions checked against DuckDB itself.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn list_pop_and_any_value_zero_rows_preserve_dtypes() -> Result<(), Box<dyn std::error::Error>> {
    let dtype = DataType::List(Box::new(DataType::Int64));
    let frame = DataFrame::new(0, vec![Series::new_empty("a".into(), &dtype).into_column()])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    for function in ["ARRAY_POP_BACK", "ARRAY_POP_FRONT"] {
        let result = engine.execute_sql(&format!("SELECT {function}(a) AS z FROM t"))?;
        assert_eq!(result.height(), 0);
        assert_eq!(result.column("z")?.dtype(), &dtype, "{function}");
    }
    let result = engine.execute_sql("SELECT LIST_ANY_VALUE(a) AS z FROM t")?;
    assert_eq!(result.height(), 0);
    assert_eq!(result.column("z")?.dtype(), &DataType::Int64);
    Ok(())
}

#[test]
fn list_zip_zero_rows_preserves_struct_dtype() -> Result<(), Box<dyn std::error::Error>> {
    let dtype = DataType::List(Box::new(DataType::Int64));
    let frame = DataFrame::new(0, vec![
        Series::new_empty("a".into(), &dtype).into_column(),
        Series::new_empty("b".into(), &dtype).into_column(),
    ])?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT LIST_ZIP(a,b) AS z FROM t")?;
    assert_eq!(result.height(), 0);
    assert_eq!(
        result.column("z")?.dtype(),
        &DataType::List(Box::new(DataType::Struct(vec![
            Field::new("0".into(), DataType::Int64),
            Field::new("1".into(), DataType::Int64),
        ])))
    );
    Ok(())
}

#[test]
fn list_subscripts_and_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let rows = [(0, Some("3,1,2,9")), (1, Some("a")), (2, Some("")), (3, None), (4, Some("5,5,x"))];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, s VARCHAR)")?;
    for (key, text) in rows {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![key, text])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => rows.map(|row| row.0), "s" => rows.map(|row| row.1))?)?;
    let mut expressions: Vec<String> = ["1", "2", "-1", "-2", "0", "5", "-9", "k", "k-2"]
        .iter()
        .map(|index| format!("STRING_SPLIT(s, ',')[{index}]"))
        .collect();
    for (first, last) in [("1", "2"), ("2", "3"), ("2", "9"), ("0", "2"), ("3", "2")] {
        expressions.push(format!("ARRAY_TO_STRING(STRING_SPLIT(s, ',')[{first}:{last}], '|')"));
    }
    expressions.extend(
        [
            "STRING_SPLIT(s, ',')",
            "[10, 20, 30][2]",
            "ARRAY_TO_STRING([1, NULL, k], ',')",
            "LIST_EXTRACT(STRING_SPLIT(s, ','), -2)",
            "LIST_ELEMENT(STRING_SPLIT(s, ','), 0)",
            "LIST_TRANSFORM(STRING_SPLIT(s, ','), x -> UPPER(x) || '!')",
            "LIST_FILTER(STRING_SPLIT(s, ','), x -> LENGTH(x) > 1)",
            "ARRAY_TO_STRING(LIST_APPLY(STRING_SPLIT(s, ','), v -> v || v), '-')",
            "LIST_TRANSFORM([1, 2, 3], x -> x * 10)",
            "LIST_FILTER([1, NULL, 3], x -> x > 1)",
            // Nested literals stay nested; a NULL list is one NULL element.
            "[[1, 2], [k], [NULL]]",
            "[[[1]], [[k]]]",
            "[STRING_SPLIT(s, ','), ['z']]",
            "[[1, 2], [3]][2]",
            "FLATTEN([[1], NULL, [3]])",
            "FLATTEN([STRING_SPLIT(s, ','), ['z']])",
            "LIST_HAS_ANY(STRING_SPLIT(s, ','), ['a', '9'])",
            "LIST_HAS_ANY(STRING_SPLIT(s, ','), [NULL, 'x'])",
            "LIST_HAS_ALL(STRING_SPLIT(s, ','), ['5', 'x'])",
            "LIST_HAS_ALL(STRING_SPLIT(s, ','), ['5', NULL])",
            "LIST_VALUE(1, 2, 3)",
            "LIST_VALUE(1, NULL, k)",
            "LIST_VALUE([1, 2], [k])",
            "ARRAY_VALUE('a', 'b')",
            "ARRAY_POP_BACK(STRING_SPLIT(s, ','))",
            "ARRAY_POP_FRONT(STRING_SPLIT(s, ','))",
            "ARRAY_POP_BACK([1, 2, 3])",
            "ARRAY_POP_FRONT([1, 2, 3])",
            "ARRAY_PREPEND('z', STRING_SPLIT(s, ','))",
            "ARRAY_PREPEND(NULL, STRING_SPLIT(s, ','))",
            "ARRAY_PREPEND(1, [2, 3])",
            "LIST_PREPEND(1, [2, 3])",
            "LIST_PREPEND(1, NULL)",
            "LIST_ANY_VALUE([NULL, 1])",
            "LIST_ANY_VALUE([2, 1])",
            "LIST_ANY_VALUE([NULL, NULL])",
            "LIST_ANY_VALUE(CAST([] AS INT[]))",
            "LIST_SLICE([1,2,3,4], 2, 3)",
            "LIST_SLICE([1,2,3,4], 2, -1)",
            "LIST_SLICE([1,2,3,4], 0, 2)",
            "ARRAY_SLICE([1,2,3,4], -2, 4)",
            "LIST_ZIP([1,2],[3,4])",
            "LIST_ZIP([1,2],[3])",
            "LIST_ZIP(NULL,[1,2])",
            "LIST_ZIP([1,2])",
            "LIST_ZIP(['a'],['b'])",
            "ARRAY_ZIP([1,2],[3,4])",
            "LIST_ZIP(CAST([] AS INT[]), CAST([] AS INT[]))",
            "LIST_ZIP(CAST([] AS INT[]), [1,2])",
            "LIST_ZIP([1,2],[3,4],[5,6])",
            "LIST_ZIP(NULL, [1,2], CAST([] AS INT[]))",
            "LIST_ANY_VALUE(NULL)",
            "ARRAY_POP_BACK(CAST([] AS INT[]))",
            "ARRAY_POP_FRONT(CAST([] AS INT[]))",
            "LIST_POSITION([1,NULL], NULL)",
            "ARRAY_POSITION([1,NULL], NULL)",
            "LIST_INTERSECT([NULL],[NULL])",
            "LIST_INTERSECT([1,NULL],[NULL,2])",
            "ARRAY_INTERSECT([1,NULL],[NULL,2])",
            "LIST_UNIQUE([1,2,1,3])",
            "LIST_UNIQUE([NULL,1,NULL])",
            "LIST_UNIQUE(CAST([] AS INT[]))",
            "LIST_COUNT([1,NULL,2])",
            "LIST_COUNT(CAST([] AS INT[]))",
            "LIST_INTERSECT([2,1],[1,2])",
            "LIST_INTERSECT(['b','a'],['a','b'])",
            "LIST_VALUE()",
            // Casts to list types, including an empty literal.
            "CAST([] AS VARCHAR[])",
            "ARRAY_LENGTH(CAST([] AS INT[]))",
            "LIST_HAS_ALL(STRING_SPLIT(s, ','), CAST([] AS VARCHAR[]))",
            "CAST([1, k] AS VARCHAR[])",
            "CAST(['1', '2'] AS INTEGER[])",
            "CAST([[1], [k]] AS VARCHAR[][])",
            // Text elements are quoted where DuckDB quotes them.
            "[' a', 'b ', 'c,d', 'null', '(x)', 'k:v', '', 'plain text', 'a=b', 'q''t']",
            // Regex functions with DuckDB / PostgreSQL syntax.
            "REGEXP_SPLIT_TO_ARRAY(s, '[,]+')",
            "STRING_SPLIT_REGEX(s, '\\d')",
            "REGEXP_FULL_MATCH(s, '[0-9,]+')",
            "REGEXP_MATCHES(s, 'A', 'i')",
            "REGEXP_REPLACE(s, '(\\d),(\\d)', '\\2-\\1', 'g')",
            "REGEXP_REPLACE(s, '\\d+', '<\\0>', 'g')",
        ]
        .map(String::from),
    );
    for expression in expressions {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn a_lambda_reading_an_outer_column_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => [1_i32])?)?;
    let message = engine
        .execute_sql("SELECT LIST_TRANSFORM([1, 2], x -> x + k) AS v FROM t")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("lambda may read only its parameter 'x', not column 'k'"), "{message}");
    Ok(())
}

#[test]
fn length_counts_list_elements_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT LENGTH([1,2,3]) AS a", Some(3_i64)),
        ("SELECT LEN([1,NULL,3]) AS a", Some(3)),
        ("SELECT CHAR_LENGTH(LIST_DROP_NULLS([NULL])) AS a", Some(0)),
        ("SELECT LEN(LIST_DROP_NULLS(NULL)) AS a", None),
        ("SELECT LENGTH('héllo') AS a", Some(5)),
        ("SELECT LEN(CAST(NULL AS VARCHAR)) AS a", None),
    ] {
        let ours = engine.execute_sql(sql)?.column("a")?.cast(&DataType::Int64)?.i64()?.get(0);
        assert_eq!(ours, expected, "{sql}");
    }
    let theirs: Option<i64> = duck.query_row("SELECT LENGTH([1, 2, 3])", [], |row| row.get(0))?;
    assert_eq!(theirs, Some(3));
    let message = engine
        .execute_sql("SELECT LENGTH(123) AS a")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("expected String or List type"), "{message}");
    Ok(())
}

#[test]
fn list_has_is_a_list_contains_alias_matching_duckdb(
) -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT LIST_HAS([1,2,3], 2) AS a", Some(true)),
        ("SELECT LIST_HAS([1,2,3], 9) AS a", Some(false)),
        ("SELECT LIST_HAS(['a','b'], 'b') AS a", Some(true)),
        ("SELECT LIST_HAS([1,2], NULL) AS a", None),
    ] {
        let ours = engine.execute_sql(sql)?;
        assert_eq!(ours.column("a")?.dtype(), &DataType::Boolean, "{sql}");
        assert_eq!(ours.column("a")?.bool()?.get(0), expected, "{sql}");
        let theirs: Option<bool> = duck.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(expected, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn list_casts_require_a_list_source() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT CAST('[1,2]' AS INT[]) AS a",
        "SELECT CAST('1,2' AS INT[]) AS a",
        "SELECT CAST(123 AS INT[]) AS a",
        "SELECT CAST('x' AS VARCHAR[]) AS a",
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains("CAST to a list requires a list source"), "{sql}: {message}");
    }
    let tried = engine.execute_sql("SELECT TRY_CAST('1,2' AS INT[]) AS a")?;
    assert_eq!(tried.column("a")?.dtype(), &DataType::List(Box::new(DataType::Int64)));
    assert_eq!(tried.column("a")?.null_count(), 1);
    let ok = engine.execute_sql("SELECT CAST([1,2] AS INT[]) AS a")?;
    let values: Vec<Option<i64>> = ok
        .column("a")?
        .list()?
        .get_as_series(0)
        .ok_or("missing list")?
        .i64()?
        .iter()
        .collect();
    assert_eq!(values, [Some(1), Some(2)]);
    Ok(())
}

#[test]
fn concat_operator_joins_lists_and_text() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let list = engine.execute_sql("SELECT [1, 2] || [3] AS r")?;
    let values: Vec<Option<i32>> = list
        .column("r")?
        .list()?
        .get_as_series(0)
        .ok_or("missing list")?
        .i32()?
        .iter()
        .collect();
    assert_eq!(values, [Some(1), Some(2), Some(3)]);
    let text = engine.execute_sql("SELECT 'a' || 1 AS r")?;
    assert_eq!(text.column("r")?.str()?.get(0), Some("a1"));
    let date = engine.execute_sql("SELECT DATE '2024-01-01' || 'x' AS r")?;
    assert_eq!(date.column("r")?.str()?.get(0), Some("2024-01-01x"));
    let null_list = engine.execute_sql("SELECT [1, 2] || NULL AS r")?;
    assert!(matches!(null_list.column("r")?.dtype(), DataType::List(_)));
    assert_eq!(null_list.column("r")?.null_count(), 1);
    for sql in ["SELECT [1] || 2 AS r", "SELECT 0 || [1] AS r"] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains("Cannot concatenate types"), "{sql}: {message}");
    }
    Ok(())
}

#[test]
fn list_value_builds_a_list_per_row() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let values = |sql: &str| -> Result<Vec<Option<i32>>, Box<dyn std::error::Error>> {
        let frame = engine.execute_sql(sql)?;
        Ok(frame
            .column("a")?
            .list()?
            .get_as_series(0)
            .ok_or("missing list")?
            .i32()?
            .iter()
            .collect())
    };
    assert_eq!(
        values("SELECT LIST_VALUE(1, NULL, 3) AS a")?,
        [Some(1), None, Some(3)]
    );
    assert_eq!(values("SELECT LIST_VALUE(1, 2, 3) AS a")?, [Some(1), Some(2), Some(3)]);
    let mixed = engine.execute_sql("SELECT LIST_VALUE(1, 2.5) AS a")?;
    assert_eq!(
        mixed.column("a")?.list()?.get_as_series(0).ok_or("missing list")?.dtype(),
        &DataType::Float64
    );
    let empty = engine.execute_sql("SELECT LIST_VALUE() AS a")?;
    assert_eq!(empty.column("a")?.list()?.get_as_series(0).ok_or("missing list")?.len(), 0);
    let length = engine.execute_sql("SELECT ARRAY_LENGTH(LIST_VALUE(1, 2, 3)) AS a")?;
    assert_eq!(length.column("a")?.i64()?.get(0), Some(3));
    let concatenated = engine.execute_sql("SELECT LIST_VALUE(1, 2) || LIST_VALUE(3) AS a")?;
    assert_eq!(
        concatenated
            .column("a")?
            .list()?
            .get_as_series(0)
            .ok_or("missing list")?
            .i32()?
            .iter()
            .collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3)]
    );
    let message = engine
        .execute_sql("SELECT LIST_VALUE([1, 2], 3) AS a")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("supertype"), "{message}");
    Ok(())
}

#[test]
fn array_extract_array_has_and_list_pack_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "ARRAY_EXTRACT([1,2,3], 2)",
        "ARRAY_EXTRACT([1,2,3], -1)",
        "ARRAY_EXTRACT([1,2,3], 0)",
        "ARRAY_HAS([1,2], 2)",
        "ARRAY_HAS([1,2], 5)",
        "ARRAY_HAS([1,2], NULL)",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    let packed = engine.execute_sql("SELECT LIST_PACK(1, NULL, 3) AS a")?;
    assert_eq!(
        packed.column("a")?.list()?.get_as_series(0).ok_or("missing list")?.i32()?.iter().collect::<Vec<_>>(),
        [Some(1), None, Some(3)]
    );
    assert_eq!(engine.execute_sql("SELECT ARRAY_LENGTH(LIST_PACK()) AS a")?.column("a")?.i64()?.get(0), Some(0));
    Ok(())
}

#[test]
fn str_split_regex_matches_regexp_split() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT STR_SPLIT_REGEX('a1b22c', '[0-9]+') AS a")?;
    assert_eq!(
        result.column("a")?.list()?.get_as_series(0).ok_or("missing list")?.str()?.iter().collect::<Vec<_>>(),
        [Some("a"), Some("b"), Some("c")]
    );
    Ok(())
}

#[test]
fn list_sort_order_and_null_placement_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT LIST_SORT([3,NULL,1]) AS a", vec![Some(1), Some(3), None]),
        ("SELECT LIST_SORT([3,NULL,1], 'ASC') AS a", vec![Some(1), Some(3), None]),
        ("SELECT LIST_SORT([3,NULL,1], 'DESC') AS a", vec![Some(3), Some(1), None]),
        ("SELECT LIST_SORT([3,NULL,1], 'ASC', 'NULLS FIRST') AS a", vec![None, Some(1), Some(3)]),
        ("SELECT LIST_SORT([3,NULL,1], 'DESC', 'NULLS FIRST') AS a", vec![None, Some(3), Some(1)]),
        ("SELECT LIST_SORT([3,NULL,1], 'ascending') AS a", vec![Some(1), Some(3), None]),
        ("SELECT ARRAY_SORT([3,1,2], 'DESC') AS a", vec![Some(3), Some(2), Some(1)]),
    ] {
        let result = engine.execute_sql(sql)?;
        let values = result
            .column("a")?
            .list()?
            .get_as_series(0)
            .ok_or("missing list")?
            .i32()?
            .iter()
            .collect::<Vec<_>>();
        assert_eq!(values, expected, "{sql}");
    }
    for (sql, expected) in [
        ("SELECT LIST_SORT([3,1], 'SIDEWAYS') AS a", "sort order must be ASC or DESC"),
        ("SELECT LIST_SORT([3,1], 'ASC', 'SOMETIMES') AS a", "null order must be 'NULLS FIRST' or 'NULLS LAST'"),
    ] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains(expected), "{message}");
    }
    Ok(())
}

#[test]
fn reverse_sort_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "ARRAY_REVERSE_SORT([3,NULL,1])",
        "LIST_REVERSE_SORT([3,NULL,1])",
        "ARRAY_REVERSE_SORT([3,NULL,1], 'NULLS FIRST')",
        "ARRAY_REVERSE_SORT([3,NULL,1], 'NULLS LAST')",
        "ARRAY_REVERSE_SORT(NULL)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn duckdb_list_distinct_and_array_unique_match() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_DISTINCT([1,2,2,NULL,3])",
        "LIST_DISTINCT([NULL,NULL])",
        "LIST_DISTINCT([3,NULL,0,3,NULL,8])",
        "LIST_DISTINCT(CAST([] AS INT[]))",
        "LIST_DISTINCT(NULL)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING(LIST_SORT({expression}), ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in ["ARRAY_UNIQUE([1,2,2,3])", "ARRAY_UNIQUE([1,NULL,NULL])", "ARRAY_UNIQUE(CAST([] AS INT[]))", "ARRAY_UNIQUE(NULL)"] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn list_avg_alias_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["LIST_AVG([1,2,NULL])", "LIST_AVG([1.5,2])", "LIST_AVG(NULL)", "LIST_AVG(CAST([] AS INT[]))"] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn list_cat_treats_null_lists_as_empty() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_CAT([1,2],[3])",
        "LIST_CAT([1,2],NULL)",
        "LIST_CAT(NULL,[3])",
        "LIST_CAT(NULL,NULL)",
        "ARRAY_CAT([1,2],NULL)",
        "LIST_CAT([1],[2.5])",
        "LIST_CAT(CAST([] AS INT[]),CAST([] AS INT[]))",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn list_grade_up_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_GRADE_UP([30,10,20])",
        "ARRAY_GRADE_UP([30,10,20])",
        "LIST_GRADE_UP([30,NULL,10,20])",
        "LIST_GRADE_UP([30,10,20], 'DESC')",
        "LIST_GRADE_UP([30,NULL,10], 'ASC', 'NULLS FIRST')",
        "LIST_GRADE_UP(NULL)",
        "LIST_GRADE_UP(CAST([] AS INT[]))",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn array_resize_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "ARRAY_RESIZE([1,2],4)",
        "ARRAY_RESIZE([1,2],2)",
        "ARRAY_RESIZE(['a'],3)",
        "ARRAY_RESIZE([1,2],4,0)",
        "ARRAY_RESIZE([1,2],4,NULL)",
        "ARRAY_RESIZE([1,2],NULL,0)",
        "ARRAY_RESIZE([1,2,3],2,0)",
        "ARRAY_RESIZE(NULL,3,0)",
        "ARRAY_RESIZE([1,2],0,9)",
        "ARRAY_RESIZE(CAST([] AS INT[]),3,7)",
        "ARRAY_RESIZE(['a'],2,1)",
        "ARRAY_RESIZE([1,2],4,'3')",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in ["ARRAY_RESIZE([1,2],2,'x')", "ARRAY_RESIZE([1,2],-1,0)"] {
        let sql = format!("SELECT {expression} AS a");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
        assert!(duck.query_row(&sql, [], |row| row.get::<usize, String>(0)).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn list_indexof_matches_null_needles_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_INDEXOF([10,20,30],20)",
        "ARRAY_INDEXOF([10,20],5)",
        "ARRAY_INDEXOF([10,NULL],NULL)",
        "LIST_INDEXOF(NULL,1)",
        "LIST_INDEXOF([1,2],NULL)",
        "LIST_INDEXOF([1,1],1)",
        "LIST_INDEXOF(['a','b'],'b')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn list_select_and_where_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_SELECT([10,20,30],[1,3])",
        "ARRAY_SELECT([10,20,30],[3,1])",
        "LIST_WHERE([10,20,30],[true,false,true])",
        "ARRAY_WHERE([10,20,30],[true,false,true])",
        "LIST_SELECT([10,20],CAST([] AS INT[]))",
        "LIST_WHERE([10,20],CAST([] AS BOOLEAN[]))",
        "LIST_SELECT([10,20],NULL)",
        "LIST_WHERE([10,20],NULL)",
        "LIST_SELECT([10,20,30],[1,1,2])",
        "LIST_WHERE([10,20,30],[true])",
        "LIST_WHERE([10,20,30],[true,false,true,false])",
        "LIST_WHERE([10,20,30],[false,false,false])",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in ["LIST_SELECT([10,20,30],[0])", "LIST_SELECT([10,20,30],[-1])", "LIST_SELECT([10,20,30],[4])"] {
        let sql = format!("SELECT {expression} AS a");
        let result = engine.execute_sql(&sql)?;
        let values = result.column("a")?.list()?.get_as_series(0).ok_or("missing list")?.i32()?.iter().collect::<Vec<_>>();
        assert_eq!(values, vec![None], "{sql}");
        let theirs = format!("{:?}", duck.query_row(&sql, [], |row| row.get::<usize, duckdb::types::Value>(0)));
        assert!(theirs.contains("Null"), "{sql}: {theirs}");
    }
    for expression in ["LIST_WHERE([10,20,30],[true,NULL])", "LIST_SELECT([10,20,30],[1,NULL])"] {
        let sql = format!("SELECT {expression} AS a");
        let message = engine.execute_sql(&sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains("NULLs are not allowed"), "{message}");
    }
    Ok(())
}

#[test]
fn list_aggr_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_AGGR([1,2,3], 'sum')",
        "LIST_AGGR([1,2,NULL], 'avg')",
        "LIST_AGGR([1,2,NULL], 'mean')",
        "LIST_AGGR([1,NULL,2], 'count')",
        "LIST_AGGR([1,2,3], 'min')",
        "LIST_AGGR([1,2,3], 'max')",
        "LIST_AGGR([1,2,3], 'median')",
        "LIST_AGGR([1,2,3], 'stddev_samp')",
        "LIST_AGGR([1,2,3], 'variance')",
        "LIST_AGGR(CAST([] AS INT[]), 'count')",
        "LIST_AGGR(CAST([] AS INT[]), 'sum')",
        "LIST_AGGR([NULL,NULL], 'sum')",
        "LIST_AGGR([NULL,NULL], 'median')",
        "LIST_AGGR(NULL, 'sum')",
        "LIST_AGGREGATE([1,2,3], 'sum')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    let message = engine
        .execute_sql("SELECT LIST_AGGR([1,2], 'bogus') AS a")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("is not supported"), "{message}");
    Ok(())
}

#[test]
fn array_to_string_matches_duckdb_nulls() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT ARRAY_TO_STRING(['a','b'], NULL) AS a",
        "SELECT ARRAY_TO_STRING(['a','b'], '') AS a",
        "SELECT ARRAY_TO_STRING([1,NULL,2], NULL) AS a",
        "SELECT ARRAY_TO_STRING([NULL,NULL], NULL) AS a",
        "SELECT ARRAY_TO_STRING([NULL], ',') AS a",
        "SELECT ARRAY_TO_STRING(CAST([] AS INT[]), ',') AS a",
        "SELECT ARRAY_TO_STRING(NULL, ',') AS a",
    ] {
        let column = engine.execute_sql(sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    assert!(engine.execute_sql("SELECT ARRAY_TO_STRING([1,2], ',', 'x') AS a").is_err());
    Ok(())
}

#[test]
fn duckdb_list_alias_batch_matches() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (expression, as_list) in [
        ("LIST_RESIZE([1,2],4,0)", true),
        ("LIST_CONCAT([1,2],NULL)", true),
        ("LIST_CONCAT(NULL,[3])", true),
        ("ARRAY_AGGR([1,2,3],'sum')", false),
        ("ARRAY_AGGREGATE([1,2,3],'sum')", false),
        ("GRADE_UP([30,10,20])", true),
    ] {
        let sql = if as_list {
            format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a")
        } else {
            format!("SELECT CAST({expression} AS VARCHAR) AS a")
        };
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn aggregate_and_array_value_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "AGGREGATE([1,2,3],'sum')",
        "AGGREGATE([1,2,NULL],'avg')",
        "AGGREGATE([1,NULL,2],'count')",
        "AGGREGATE(CAST([] AS INT[]),'sum')",
        "ARRAY_TO_STRING(ARRAY_VALUE(1,2,3), ',')",
        "ARRAY_TO_STRING(ARRAY_VALUE(1,NULL,3), ',')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    assert!(engine.execute_sql("SELECT ARRAY_VALUE() AS a").is_err());
    Ok(())
}

#[test]
fn list_append_treats_null_list_as_empty() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_APPEND([1],2)",
        "LIST_APPEND(NULL,2)",
        "LIST_APPEND([1],NULL)",
        "LIST_APPEND(NULL,NULL)",
        "LIST_APPEND(CAST([] AS INT[]),3)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn range_generate_series_and_unpivot_list_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "RANGE(5)",
        "RANGE(0)",
        "RANGE(2,5)",
        "RANGE(1,10,2)",
        "RANGE(5,1,-2)",
        "GENERATE_SERIES(5)",
        "GENERATE_SERIES(2,5)",
        "GENERATE_SERIES(1,10,2)",
        "GENERATE_SERIES(5,1,-2)",
        "GENERATE_SERIES(1,5,0)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in ["UNPIVOT_LIST(10,20)", "UNPIVOT_LIST([1,2,3])"] {
        let sql = format!("SELECT CAST(ARRAY_LENGTH({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn apply_and_filter_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "APPLY([1,2], x -> x + 1)",
        "FILTER([1,2,3], x -> x > 1)",
        "FILTER([1,NULL,3], x -> x IS NOT NULL)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn equi_width_bins_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "EQUI_WIDTH_BINS(0,10,5,true)",
        "EQUI_WIDTH_BINS(0,10,5,false)",
        "EQUI_WIDTH_BINS(0,10,3,true)",
        "EQUI_WIDTH_BINS(0,10,3,false)",
        "EQUI_WIDTH_BINS(0,8,3,true)",
        "EQUI_WIDTH_BINS(1,10,4,true)",
        "EQUI_WIDTH_BINS(-5,5,4,true)",
        "EQUI_WIDTH_BINS(0,0,5,true)",
        "EQUI_WIDTH_BINS(0.0,1.0,3,true)",
        "EQUI_WIDTH_BINS(0.0,1.0,3,false)",
        "EQUI_WIDTH_BINS(1.5,10.5,4,true)",
        "EQUI_WIDTH_BINS(1.5,10.5,4,false)",
        "EQUI_WIDTH_BINS(NULL,10,5,true)",
        "EQUI_WIDTH_BINS(0,10,5,NULL)",
    ] {
        let sql = format!("SELECT CAST(ARRAY_TO_STRING({expression}, ',') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in [
        "EQUI_WIDTH_BINS(TIMESTAMP '2024-01-01', TIMESTAMP '2024-02-01', 4, false)",
        "EQUI_WIDTH_BINS(TIMESTAMP '2024-01-01', TIMESTAMP '2024-02-01', 4, true)",
        "EQUI_WIDTH_BINS(TIMESTAMP '2024-01-01 00:00:00', TIMESTAMP '2024-01-01 06:00:00', 3, true)",
        "EQUI_WIDTH_BINS(TIMESTAMP '2020-01-15', TIMESTAMP '2024-07-01', 5, true)",
    ] {
        let sql = format!(
            "SELECT CAST(ARRAY_TO_STRING(LIST_TRANSFORM({expression}, x -> CAST(EPOCH_MS(x) AS VARCHAR)), ',') AS VARCHAR) AS a"
        );
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in [
        "EQUI_WIDTH_BINS(DATE '2024-01-01', DATE '2024-02-01', 4, false)",
        "EQUI_WIDTH_BINS(DATE '2024-01-01', DATE '2024-02-01', 4, true)",
    ] {
        let sql = format!(
            "SELECT CAST(ARRAY_TO_STRING(LIST_TRANSFORM({expression}, x -> CAST(x AS VARCHAR)), ',') AS VARCHAR) AS a"
        );
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for sql in [
        "SELECT EQUI_WIDTH_BINS(10,0,4,true) AS a",
        "SELECT EQUI_WIDTH_BINS(0,10,0,true) AS a",
        "SELECT EQUI_WIDTH_BINS(0,10,1000001,true) AS a",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn list_reduce_supported_reducers_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_REDUCE([1,2,3], (x,y) -> x+y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x+y, 10)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x+y, 10)",
        "LIST_REDUCE([1,NULL,3], (x,y) -> x+y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x-y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x-y, 10)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x-y, 10)",
        "LIST_REDUCE([5], (x,y) -> x-y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x*y)",
        "LIST_REDUCE([1,2,3], (x,y) -> x*y, 10)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x*y, 10)",
        "LIST_REDUCE([1,NULL,3], (x,y) -> x*y)",
        "LIST_REDUCE([2.5,2], (x,y) -> x*y)",
        "LIST_REDUCE(['a','b','c'], (x,y) -> x||y)",
        "LIST_REDUCE(['a','b'], (x,y) -> x||y, 'z')",
        "LIST_REDUCE(CAST([] AS VARCHAR[]), (x,y) -> x||y, 'z')",
        "LIST_REDUCE(['a',NULL,'c'], (x,y) -> x||y)",
        "LIST_REDUCE([8,2,2], (x,y) -> x/y)",
        "LIST_REDUCE([8,2,2], (x,y) -> x/y, 16)",
        "LIST_REDUCE([8,2,2], (x,y) -> x/y, 17)",
        "LIST_REDUCE([1,2,3], (x,y) -> x/y, 10)",
        "LIST_REDUCE([1,4], (x,y) -> x/y, 10)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x/y, 5)",
        "LIST_REDUCE([8,NULL,2], (x,y) -> x/y)",
        "LIST_REDUCE([2], (x,y) -> x/y)",
        "LIST_REDUCE([8.0,2,2], (x,y) -> x/y)",
        "LIST_REDUCE([7,3], (x,y) -> x%y)",
        "LIST_REDUCE([-7,3], (x,y) -> x%y)",
        "LIST_REDUCE([7,-3], (x,y) -> x%y)",
        "LIST_REDUCE([7,3], (x,y) -> x%y, 10)",
        "LIST_REDUCE([7,0], (x,y) -> x%y)",
        "LIST_REDUCE([7.5,2], (x,y) -> x%y)",
        "LIST_REDUCE([7,NULL], (x,y) -> x%y)",
        "LIST_REDUCE([3,1,2], (x,y) -> LEAST(x,y))",
        "LIST_REDUCE([3,1,2], (x,y) -> GREATEST(x,y))",
        "LIST_REDUCE([7,2], (x,y) -> x // y)",
        "LIST_REDUCE([-7,2], (x,y) -> x // y)",
        "LIST_REDUCE([7,-2], (x,y) -> x // y)",
        "LIST_REDUCE([7,0], (x,y) -> x // y)",
        "LIST_REDUCE([7,2], (x,y) -> x // y, 10)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x // y, 5)",
        "LIST_REDUCE([7,2], (x,y) -> x << y)",
        "LIST_REDUCE([7,2], (x,y) -> x >> y)",
        "LIST_REDUCE([-8,2], (x,y) -> x >> y)",
        "LIST_REDUCE([2], (x,y) -> x << y, 3)",
        "LIST_REDUCE([7,0], (x,y) -> x << y)",
        "LIST_REDUCE([5,3,1], (x,y) -> x & y)",
        "LIST_REDUCE([5,3,1], (x,y) -> x | y)",
        "LIST_REDUCE([5,3], (x,y) -> x & y, 7)",
        "LIST_REDUCE([5,3], (x,y) -> x | y, 7)",
        "LIST_REDUCE([5,3], (x,y) -> x & y, NULL)",
        "LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x & y, 7)",
        "ARRAY_REDUCE([1,2,3], (x,y) -> x+y)",
        "REDUCE([1,2,3], (x,y) -> x+y)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for sql in [
        "SELECT LIST_REDUCE(CAST([] AS INT[]), (x,y) -> x+y) AS a",
        "SELECT LIST_REDUCE([1,2], (x,y) -> x = y) AS a",
        "SELECT LIST_REDUCE([5.0,3], (x,y) -> x & y) AS a",
        "SELECT LIST_REDUCE([7.0,2], (x,y) -> x // y) AS a",
        "SELECT LIST_REDUCE([7.0,2], (x,y) -> x << y) AS a",
    ] {
        assert!(engine.execute_sql(sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn list_metrics_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let expressions = [
        "LIST_DOT_PRODUCT([1,2,3],[4,5,6])",
        "LIST_DOT_PRODUCT(CAST([1.0,2.0,3.0] AS DOUBLE[]), CAST([4.0,5.0,6.0] AS DOUBLE[]))",
        "LIST_INNER_PRODUCT([1,2,3],[4,5,6])",
        "LIST_NEGATIVE_DOT_PRODUCT([1,2,3],[4,5,6])",
        "LIST_NEGATIVE_INNER_PRODUCT([1,2,3],[4,5,6])",
        "LIST_DISTANCE([1,2,3],[4,5,6])",
        "LIST_COSINE_SIMILARITY([1,0],[0,1])",
        "LIST_COSINE_SIMILARITY([1,2],[1,2])",
        "LIST_COSINE_SIMILARITY([0,0],[1,2])",
        "LIST_COSINE_DISTANCE([1,0],[0,1])",
        "LIST_COSINE_DISTANCE([0,0],[1,2])",
        "LIST_DOT_PRODUCT(CAST([] AS INT[]),CAST([] AS INT[]))",
        "LIST_DOT_PRODUCT(NULL,[1,2])",
        "LIST_DOT_PRODUCT([1,2],NULL)",
    ];
    for expression in expressions {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    for (alias, canonical) in [
        (
            "ARRAY_DOT_PRODUCT([1.0,2.0,3.0],[4.0,5.0,6.0])",
            "LIST_DOT_PRODUCT([1.0,2.0,3.0],[4.0,5.0,6.0])",
        ),
        (
            "ARRAY_INNER_PRODUCT([1.0,2.0],[4.0,5.0])",
            "LIST_INNER_PRODUCT([1.0,2.0],[4.0,5.0])",
        ),
        (
            "ARRAY_NEGATIVE_DOT_PRODUCT([1.0,2.0],[4.0,5.0])",
            "LIST_NEGATIVE_DOT_PRODUCT([1.0,2.0],[4.0,5.0])",
        ),
        (
            "ARRAY_DISTANCE([1.0,2.0,3.0],[4.0,5.0,6.0])",
            "LIST_DISTANCE([1.0,2.0,3.0],[4.0,5.0,6.0])",
        ),
        (
            "ARRAY_COSINE_SIMILARITY([1.0,0.0],[0.0,1.0])",
            "LIST_COSINE_SIMILARITY([1.0,0.0],[0.0,1.0])",
        ),
        (
            "ARRAY_COSINE_DISTANCE([1.0,0.0],[0.0,1.0])",
            "LIST_COSINE_DISTANCE([1.0,0.0],[0.0,1.0])",
        ),
    ] {
        let canonical_query = format!("SELECT CAST({canonical} AS VARCHAR)");
        let theirs: Option<String> = duck.query_row(&canonical_query, [], |row| row.get(0))?;
        let alias_query = format!("SELECT CAST({alias} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&alias_query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{alias}");
    }
    for expression in [
        "LIST_DOT_PRODUCT([1,NULL,3],[4,5,6])",
        "LIST_DOT_PRODUCT([1,2],[1,2,3])",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn array_cross_product_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for function in ["ARRAY_CROSS_PRODUCT", "LIST_CROSS_PRODUCT"] {
        for component in 1..=3 {
            let ours_query = format!(
                "SELECT CAST({function}([1.0,2.0,3.0],[4.0,5.0,6.0])[{component}] AS VARCHAR) AS v"
            );
            let theirs_query = format!(
                "SELECT CAST(ARRAY_CROSS_PRODUCT(CAST([1.0,2.0,3.0] AS DOUBLE[3]), CAST([4.0,5.0,6.0] AS DOUBLE[3]))[{component}] AS VARCHAR)"
            );
            let theirs: Option<String> = duck.query_row(&theirs_query, [], |row| row.get(0))?;
            let ours = engine.execute_sql(&ours_query)?.column("v")?.str()?.get(0).map(String::from);
            assert_eq!(ours, theirs, "{ours_query}");
        }
    }
    for expression in [
        "ARRAY_CROSS_PRODUCT(NULL,[1.0,2.0,3.0])",
        "ARRAY_CROSS_PRODUCT([1.0,2.0,3.0],NULL)",
    ] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, None, "{query}");
    }
    for expression in [
        "ARRAY_CROSS_PRODUCT([1.0,2.0],[1.0,2.0,3.0])",
        "ARRAY_CROSS_PRODUCT([1.0,NULL,3.0],[4.0,5.0,6.0])",
    ] {
        assert!(engine.execute_sql(&format!("SELECT {expression}")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn catalog_defaults_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for function in ["CURRENT_DATABASE", "CURRENT_SCHEMA", "CURRENT_CATALOG"] {
        let query = format!("SELECT CAST({function}() AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    assert!(engine.execute_sql("SELECT CURRENT_SCHEMA('x')").is_err());
    let bare = engine.execute_sql("SELECT CURRENT_CATALOG AS v")?;
    assert_eq!(bare.column("v")?.str()?.get(0), Some("memory"));
    let schema = engine.execute_sql("SELECT CURRENT_SCHEMA AS v")?;
    assert_eq!(schema.column("v")?.str()?.get(0), Some("main"));
    let role = engine.execute_sql("SELECT CURRENT_ROLE AS v")?;
    assert_eq!(role.column("v")?.str()?.get(0), Some("duckdb"));
    Ok(())
}

#[test]
fn version_reports_the_sql_crate_version() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT VERSION() AS v")?;
    assert_eq!(
        result.column("v")?.str()?.get(0),
        Some(concat!("seaglass-sql ", env!("CARGO_PKG_VERSION")))
    );
    assert!(engine.execute_sql("SELECT VERSION(1)").is_err());
    Ok(())
}

#[test]
fn current_schemas_matches_duckdb_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for argument in ["false", "true", "NULL"] {
        let query = format!("SELECT CAST(CURRENT_SCHEMAS({argument}) AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn in_search_path_matches_duckdb_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (catalog, schema) in [
        ("'memory'", "'main'"),
        ("''", "'main'"),
        ("'other'", "'main'"),
        ("'memory'", "'other'"),
        ("NULL", "'main'"),
        ("'memory'", "NULL"),
    ] {
        let query = format!("SELECT CAST(IN_SEARCH_PATH({catalog},{schema}) AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn every_is_the_aggregate_alias_of_bool_and() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql(
        "SELECT EVERY(v > 1) AS every_value, BOOL_AND(v > 1) AS bool_and_value FROM (VALUES (2),(3),(NULL)) t(v)",
    )?;
    assert_eq!(result.column("every_value")?.bool()?.get(0), Some(true));
    assert_eq!(result.column("every_value")?.bool()?.get(0), result.column("bool_and_value")?.bool()?.get(0));
    let empty = engine.execute_sql(
        "SELECT EVERY(v > 1) AS every_value, BOOL_AND(v > 1) AS bool_and_value FROM (VALUES (1)) t(v) WHERE 1 = 0",
    )?;
    assert_eq!(empty.column("every_value")?.bool()?.get(0), empty.column("bool_and_value")?.bool()?.get(0));
    Ok(())
}

#[test]
fn false_constant_filters_empty_values_frames() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql(
        "SELECT COUNT(*) AS c, CAST(BOOL_AND(v > 1) AS VARCHAR) AS all_true FROM (VALUES (1),(2)) t(v) WHERE 1 = 0",
    )?;
    assert_eq!(result.column("c")?.i64()?.get(0), Some(0));
    assert_eq!(result.column("all_true")?.str()?.get(0), None);
    let rows = engine.execute_sql("SELECT * FROM (VALUES (1),(2)) t(v) WHERE 1 = 0")?;
    assert_eq!(rows.height(), 0);
    for predicate in [
        "NULL",
        "NOT TRUE",
        "1 > 2",
        "'a' = 'b'",
        "1 = 0 OR FALSE",
        "FALSE AND TRUE",
        "1 + 1 = 3",
        "2 * 2 = 5",
        "1 BETWEEN 2 AND 3",
        "1 IN (2,3)",
        "NULL IS DISTINCT FROM NULL",
        "1 IS DISTINCT FROM 1",
        "'a' LIKE 'b'",
        "'abc' NOT LIKE 'a%'",
        "ABS(-1) = 2",
        "LENGTH('a') = 2",
        "COALESCE(NULL,0) = 1",
        "COALESCE(NULL,FALSE)",
        "UPPER('a') = 'B'",
        "LOWER('A') = 'b'",
        "CONCAT('a','b') = 'ac'",
        "COALESCE(NULL,'a') = 'b'",
        "CAST('1' AS INTEGER) = 2",
        "CAST(1.9 AS INTEGER) = 2",
        "CAST(1 AS VARCHAR) = '2'",
        "CASE WHEN 1 = 0 THEN TRUE ELSE FALSE END",
        "CASE WHEN NULL THEN TRUE ELSE FALSE END",
        "CASE 1 WHEN 2 THEN TRUE ELSE FALSE END",
        "CASE 'a' WHEN 'b' THEN TRUE ELSE FALSE END",
        "'a' GLOB 'b'",
        "'abc' ~ '^b'",
        "'abc' SIMILAR TO 'b%'",
        "'a_b' LIKE 'a\\_c' ESCAPE '\\'",
        "'axb' LIKE 'a\\%b' ESCAPE '\\'",
        "STARTS_WITH('a','b')",
        "ENDS_WITH('abc','b')",
        "CONTAINS('abc','z')",
        "STRPOS('a','b') = 1",
        "INSTR('abc','z') = 1",
        "POSITION('z' IN 'abc') = 1",
        "ASCII('a') = 98",
        "CHR(65) = 'B'",
        "DECODE(ENCODE('a')) = 'b'",
        "DECODE(BLOB 'a') = 'b'",
        "REGEXP_MATCHES('a','b')",
        "REGEXP_LIKE('abc','^b')",
        "REPLACE('abc','b','x') = 'abx'",
        "REVERSE('abc') = 'abc'",
        "TRIM('  a  ') = 'b'",
        "REPEAT('ab',2) = 'ababab'",
    ] {
        let query = format!("SELECT * FROM (VALUES (1),(2)) t(v) WHERE {predicate}");
        assert_eq!(engine.execute_sql(&query)?.height(), 0, "{query}");
    }
    for predicate in [
        "1 + 2 = 3",
        "1 BETWEEN 1 AND 2",
        "1 IN (1,2)",
        "1 IS DISTINCT FROM 2",
        "'abc' LIKE 'a%'",
        "'ABC' ILIKE 'a%'",
        "'abc' LIKE '_b_'",
        "ABS(-1) = 1",
        "LENGTH('ab') = 2",
        "COALESCE(NULL,1) = 1",
        "UPPER('a') = 'A'",
        "CONCAT('a','b') = 'ab'",
        "COALESCE(NULL,'a') = 'a'",
        "CAST('1' AS INTEGER) = 1",
        "CAST('1.9' AS INTEGER) = 2",
        "CAST(1 AS VARCHAR) = '1'",
        "CAST('a' AS VARCHAR) = 'a'",
        "CASE WHEN 1 = 1 THEN TRUE ELSE FALSE END",
        "CASE 1 WHEN 1 THEN TRUE ELSE FALSE END",
        "CASE 'a' WHEN 'a' THEN TRUE ELSE FALSE END",
        "'abc' GLOB 'a*'",
        "'abc' ~ '^a'",
        "'ABC' ~* '^a'",
        "'abc' SIMILAR TO 'a%'",
        "'a_b' LIKE 'a\\_b' ESCAPE '\\'",
        "'a%b' LIKE 'a\\%b' ESCAPE '\\'",
        "STARTS_WITH('abc','a')",
        "ENDS_WITH('abc','c')",
        "CONTAINS('abc','b')",
        "STRPOS('abc','b') = 2",
        "INSTR('abc','c') = 3",
        "POSITION('b' IN 'abc') = 2",
        "ASCII('a') = 97",
        "CHR(65) = 'A'",
        "DECODE(ENCODE('a')) = 'a'",
        "DECODE(BLOB 'a') = 'a'",
        "REGEXP_MATCHES('abc','^a')",
        "REGEXP_LIKE('abc','^a')",
        "REPLACE('abc','b','x') = 'axc'",
        "REVERSE('abc') = 'cba'",
        "TRIM('  a  ') = 'a'",
        "LTRIM('  a') = 'a'",
        "RTRIM('a  ') = 'a'",
        "REPEAT('ab',2) = 'abab'",
    ] {
        let query = format!("SELECT * FROM (VALUES (1),(2)) t(v) WHERE {predicate}");
        assert_eq!(engine.execute_sql(&query)?.height(), 2, "{query}");
    }
    let rows = engine.execute_sql("SELECT * FROM (VALUES (1),(2)) t(v) WHERE 'ab' = 'ab'")?;
    assert_eq!(rows.height(), 2);
    for (predicate, expected) in [
        ("1 IS NULL", 0),
        ("NULL IS NULL", 2),
        ("1 IS NOT NULL", 2),
        ("NULL IS NOT NULL", 0),
        ("TRUE IS TRUE", 2),
        ("FALSE IS NOT FALSE", 0),
        ("FALSE IS NOT TRUE", 2),
        ("NULL IS UNKNOWN", 2),
    ] {
        let query = format!("SELECT * FROM (VALUES (1),(2)) t(v) WHERE {predicate}");
        assert_eq!(engine.execute_sql(&query)?.height(), expected, "{query}");
    }
    Ok(())
}

#[test]
fn encode_decode_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT DECODE(ENCODE('abc')) AS v, DECODE(ENCODE(NULL)) AS n")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("abc"));
    assert_eq!(result.column("n")?.str()?.get(0), None);
    Ok(())
}

#[test]
fn blob_casts_round_trip_text() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let query = "SELECT CAST(CAST('abc' AS BLOB) AS VARCHAR) AS v";
    let theirs: Option<String> = duck.query_row(query, [], |row| row.get(0))?;
    let ours = engine.execute_sql(query)?.column("v")?.str()?.get(0).map(String::from);
    assert_eq!(ours, theirs, "{query}");
    let bytes = engine.execute_sql("SELECT ENCODE('abc') AS v")?;
    assert_eq!(bytes.column("v")?.dtype(), &DataType::Binary);
    Ok(())
}

#[test]
fn blob_typed_literals_round_trip_text() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(BLOB 'abc' AS VARCHAR) AS v, DECODE(BLOB 'abc') AS d")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("abc"));
    assert_eq!(result.column("d")?.str()?.get(0), Some("abc"));
    Ok(())
}

#[test]
fn blob_byte_and_bit_lengths() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql(
        "SELECT OCTET_LENGTH(BLOB 'abc') AS octets, BYTE_LENGTH(BLOB 'abc') AS bytes, BIT_LENGTH(BLOB 'abc') AS bits, OCTET_LENGTH('é') AS text_octets",
    )?;
    assert_eq!(result.column("octets")?.i64()?.get(0), Some(3));
    assert_eq!(result.column("bytes")?.i64()?.get(0), Some(3));
    assert_eq!(result.column("bits")?.i64()?.get(0), Some(24));
    assert_eq!(result.column("text_octets")?.i64()?.get(0), Some(2));
    Ok(())
}

#[test]
fn digests_accept_binary_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for function in ["MD5", "SHA1", "SHA256"] {
        let query = format!("SELECT CAST({function}(BLOB 'abc') AS VARCHAR) AS v");
        let theirs: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let ours = engine.execute_sql(&query)?.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(ours, theirs, "{query}");
    }
    Ok(())
}

#[test]
fn hex_encodes_binary_bytes_directly() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT HEX(BLOB 'abc') AS h, TO_HEX(BLOB 'abc') AS t")?;
    assert_eq!(result.column("h")?.str()?.get(0), Some("616263"));
    assert_eq!(result.column("t")?.str()?.get(0), Some("616263"));
    Ok(())
}

#[test]
fn from_hex_returns_binary_bytes() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(FROM_HEX('616263') AS VARCHAR) AS v, HEX(UNHEX('FF')) AS raw")?;
    assert_eq!(result.column("v")?.str()?.get(0), Some("abc"));
    assert_eq!(result.column("raw")?.str()?.get(0), Some("ff"));
    for (input, expected) in [("", ""), ("f", "0f"), ("aBc", "0abc"), ("00ff80", "00ff80"), ("C3A9", "c3a9")] {
        let result = engine.execute_sql(&format!("SELECT HEX(FROM_HEX('{input}')) AS v"))?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected), "{input}");
    }
    for input in ["g", "0g", "é", "１２", "f "] {
        assert!(engine.execute_sql(&format!("SELECT FROM_HEX('{input}')")).is_err(), "{input}");
    }
    Ok(())
}

#[test]
fn base64_supports_binary_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT TO_BASE64(FROM_HEX('FF')) AS enc, CAST(FROM_BASE64('YWJj') AS VARCHAR) AS dec, HEX(FROM_BASE64('/w==')) AS raw")?;
    assert_eq!(result.column("enc")?.str()?.get(0), Some("/w=="));
    assert_eq!(result.column("dec")?.str()?.get(0), Some("abc"));
    assert_eq!(result.column("raw")?.str()?.get(0), Some("ff"));
    Ok(())
}

#[test]
fn from_binary_parses_digit_strings() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT CAST(FROM_BINARY(TO_BINARY('abc')) AS VARCHAR) AS roundtrip, HEX(FROM_BINARY('1')) AS one, HEX(FROM_BINARY('000000001')) AS padded")?;
    assert_eq!(result.column("roundtrip")?.str()?.get(0), Some("abc"));
    assert_eq!(result.column("one")?.str()?.get(0), Some("01"));
    assert_eq!(result.column("padded")?.str()?.get(0), Some("0001"));
    let alias = engine.execute_sql("SELECT HEX(UNBIN('101')) AS h")?;
    assert_eq!(alias.column("h")?.str()?.get(0), Some("05"));
    for (input, expected) in [
        ("", ""), ("11111111", "ff"), ("100000000", "0100"),
        ("1100001110101001", "c3a9"), ("10000000000000001", "010001"),
    ] {
        let result = engine.execute_sql(&format!("SELECT HEX(FROM_BINARY('{input}')) AS v"))?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected), "{input}");
    }
    for input in ["2", "101x", "１", "é", "1 "] {
        assert!(engine.execute_sql(&format!("SELECT FROM_BINARY('{input}')")).is_err(), "{input}");
    }
    Ok(())
}

#[test]
fn user_keywords_report_duckdb_compatibility_name() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for function in ["CURRENT_USER", "SESSION_USER", "USER", "CURRENT_USER()", "SESSION_USER()", "CURRENT_ROLE()", "USER()"] {
        let sql = format!("SELECT {function} AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{function}");
    }
    Ok(())
}

#[test]
fn json_helpers_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_VALID('{\"a\":1}')",
        "JSON_VALID('x')",
        "JSON_TYPE('{\"a\":1}')",
        "JSON_TYPE('[1,2]')",
        "JSON_TYPE('1')",
        "JSON_TYPE('1.5')",
        "JSON_TYPE('true')",
        "JSON_TYPE('null')",
        "JSON_TYPE('\"x\"')",
        "JSON_ARRAY_LENGTH('[1,2]')",
        "JSON_ARRAY_LENGTH('1')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT JSON_TYPE('x') AS v").is_err());
    Ok(())
}

#[test]
fn json_extract_string_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_EXTRACT_STRING('{\"a\":1,\"b\":[10,20]}', '$.a')",
        "JSON_EXTRACT_STRING('{\"a\":1,\"b\":[10,20]}', '$.b[1]')",
        "JSON_EXTRACT_STRING('{\"a\":1}', 'a')",
        "JSON_EXTRACT_STRING('[1,2]', '$[0]')",
        "JSON_EXTRACT_STRING('{\"a\":true}', '$.a')",
        "JSON_EXTRACT_STRING('{\"a\":\"x\"}', '$.a')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT JSON_EXTRACT_STRING('x', '$.a') AS v").is_err());
    Ok(())
}

#[test]
fn json_extract_preserves_json_text() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_EXTRACT('{\"a\":1}', '$.a')",
        "JSON_EXTRACT('{\"a\":\"x\"}', '$.a')",
        "JSON_EXTRACT('{\"a\":[1,2]}', '$.a')",
        "JSON_EXTRACT('{\"a\":true}', '$.a')",
        "JSON_EXTRACT('{\"a\":null}', '$.a')",
        "'{\"a\":{\"b\":2}}'->'a'->'b'",
        "'{\"a\":{\"b\":2}}'->>'a'->>'b'",
        "'{\"a\":[{\"b\":1},{\"b\":2}]}'->'a'->1->'b'",
        "'{\"a\":{\"b\":2}}'->'a'->>'b'",
        "'{\"a\":{\"b\":2}}'->>'a'->'b'",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    let missing = engine.execute_sql("SELECT JSON_EXTRACT('{\"a\":1}', '$.missing') AS v")?;
    assert!(missing.column("v")?.str()?.get(0).is_none());
    Ok(())
}

#[test]
fn json_value_extracts_scalars_only() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_VALUE('{\"a\":1}', '$.a')",
        "JSON_VALUE('{\"a\":\"x\"}', '$.a')",
        "JSON_VALUE('{\"a\":true}', '$.a')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    for expression in [
        "JSON_VALUE('{\"a\":[1,2]}', '$.a')",
        "JSON_VALUE('{\"a\":{\"b\":1}}', '$.a')",
        "JSON_VALUE('{\"a\":null}', '$.a')",
        "JSON_VALUE('{\"a\":1}', '$.missing')",
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert!(result.column("v")?.str()?.get(0).is_none(), "{expression}");
    }
    Ok(())
}

#[test]
fn json_keys_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_KEYS('{\"a\":1,\"b\":2}')",
        "JSON_KEYS('{\"b\":1,\"a\":2}')",
        "JSON_KEYS('[1,2]')",
        "JSON_KEYS('1')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT JSON_KEYS('x') AS v").is_err());
    Ok(())
}

#[test]
fn json_structure_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_STRUCTURE('{\"a\":1,\"b\":[1]}')",
        "JSON_STRUCTURE('[1,2]')",
        "JSON_STRUCTURE('[]')",
        "JSON_STRUCTURE('null')",
        "JSON_STRUCTURE('{\"a\":{\"b\":true}}')",
        "JSON_STRUCTURE('{\"雪\":{\"quoted\\\"key\":null,\"back\\\\slash\":{},\"empty\":[]}}')",
        "JSON_STRUCTURE('[{\"nested\":[{\"value\":-1,\"fraction\":1.5,\"flag\":false}]}]')",
        "JSON_STRUCTURE('{\"nan\":NaN,\"positive\":Infinity,\"negative\":-Infinity,\"text\":\"NaN\"}')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn json_contains_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_CONTAINS('{\"a\":1}', '{\"a\":1}')",
        "JSON_CONTAINS('[1,2]', '1')",
        "JSON_CONTAINS('[1,2]', '[1]')",
        "JSON_CONTAINS('[1,2]', '[1,3]')",
        "JSON_CONTAINS('{\"a\":1,\"b\":2}', '{\"a\":1}')",
        "JSON_CONTAINS('{\"a\":1}', '{\"a\":2}')",
        "JSON_CONTAINS('[{\"a\":1}]', '{\"a\":1}')",
        "JSON_CONTAINS('1', '2')",
        "JSON_CONTAINS('{\"outer\":{\"value\":1}}', '1')",
        "JSON_CONTAINS('{\"outer\":{\"value\":1}}', '{\"value\":1}')",
        "JSON_CONTAINS('{\"outer\":{\"value\":1}}', '{\"value\":2}')",
        "JSON_CONTAINS('{\"outer\":[1,2]}', '[1,2]')",
        "JSON_CONTAINS('1', '1.0')",
        "JSON_CONTAINS('[1.0]', '1')",
        "JSON_CONTAINS('{\"value\":1}', '{\"value\":1.0}')",
        "JSON_CONTAINS('[true,null,\"1\"]', '1')",
        "JSON_CONTAINS('{\"outer\":[false,null]}', 'null')",
        "JSON_CONTAINS('{\"outer\":[false,null]}', 'true')",
        "JSON_CONTAINS('{\"outer\":\"1\"}', '\"1\"')",
        "JSON_CONTAINS('{\"outer\":{}}', 'null')",
        "JSON_CONTAINS('{}', '[]')",
        "JSON_CONTAINS('{\"value\":1}', '[]')",
        "JSON_CONTAINS('[]', '{}')",
        "JSON_CONTAINS('1', '[]')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn json_merge_patch_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_MERGE_PATCH('{\"a\":1,\"b\":2}', '{\"b\":3,\"c\":4}')",
        "JSON_MERGE_PATCH('{\"a\":1}', '{\"a\":null}')",
        "JSON_MERGE_PATCH('[1,2]', '[3]')",
        "JSON_MERGE_PATCH('{\"a\":{\"b\":1}}', '{\"a\":{\"c\":2}}')",
        "JSON_MERGE_PATCH('1', '{\"a\":1}')",
        "JSON_MERGE_PATCH('{\"a\":[1,2]}', '{\"a\":[3]}')",
        "JSON_MERGE_PATCH('{\"a\":{\"b\":1,\"c\":2}}', '{\"a\":{\"b\":null}}')",
        "JSON_MERGE_PATCH('{\"a\":1}', '{\"a\":{\"new\":2}}')",
        "JSON_MERGE_PATCH('{\"a\":1}', 'null')",
        "JSON_MERGE_PATCH('null', '{\"a\":1}')",
        "JSON_MERGE_PATCH('{\"a\":1}', '\"replacement\"')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    // RFC 7396 removes null members even when the object patch replaces a scalar.
    // DuckDB instead preserves those null members, so these use explicit RFC results.
    for (expression, expected) in [
        ("JSON_MERGE_PATCH('1', '{\"a\":1,\"absent\":null}')", "{\"a\":1}"),
        ("JSON_MERGE_PATCH('{\"a\":1}', '{\"a\":{\"absent\":null}}')", "{\"a\":{}}"),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected), "{expression}");
    }
    Ok(())
}

#[test]
fn json_array_and_quote_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_ARRAY()",
        "JSON_ARRAY(1,2,3)",
        "JSON_EXTRACT('{\"a\":[1,2],\"b\":3}', '$[*]')",
        "JSON_EXTRACT('{\"a\":[1,2],\"b\":3}', '$.a[*]')",
        "JSON_EXTRACT('{\"a\":[1,2],\"b\":3}', '$[*].a')",
        "JSON_EXTRACT('{\"a\":[1,2],\"b\":3}', '$.*')",
        "JSON_EXTRACT('{\"a\":[{\"b\":1},{\"b\":2}]}', '$.a[*].b')",
        "JSON_EXTRACT('[[1,2],[3]]', '$[*][0]')",
        "JSON_EXTRACT('[NaN,Infinity,-Infinity,\"NaN\",\"Infinity\",null]', '$[*]')",
        "JSON_EXTRACT('{\"first\":{\"value\":NaN,\"text\":\"NaN\"},\"second\":[Infinity,\"Infinity\"]}', '$.*')",
        "JSON_EXTRACT_STRING('{\"a\":[1,2]}', '$.a[*]')",
        "JSON_VALUE('{\"a\":[1,2]}', '$.a[*]')",
        "JSON_ARRAY('NaN'::DOUBLE)",
        "JSON_ARRAY('Infinity'::DOUBLE)",
        "JSON_ARRAY('NaN', 'Infinity', 'é😊', 'NaN'::DOUBLE, 'Infinity'::DOUBLE)",
        "JSON_ARRAY('a',true,NULL)",
        "JSON_QUOTE('x')",
        "JSON_QUOTE('a\"b')",
        "JSON_QUOTE(1)",
        "JSON_QUOTE(true)",
        "JSON_QUOTE('NaN'::DOUBLE)",
        "JSON_VALID('[NaN]')",
        "JSON_TYPE('[NaN]')",
        "JSON_TYPE('NaN')",
        "JSON_TYPE('Infinity')",
        "JSON_ARRAY_LENGTH('[NaN]')",
        "JSON_EXISTS('[NaN]', '$[0]')",
        "JSON_EXISTS('null', '$')",
        "JSON_EXISTS('{\"value\":null}', '$.value')",
        "JSON_EXISTS('{}', '$.value')",
        "JSON_EXTRACT('null', '$')",
        "COALESCE(JSON_VALUE('null', '$'), '<SQL NULL>')",
        "COALESCE(JSON_EXTRACT_STRING('null', '$'), '<SQL NULL>')",
        "JSON_EXTRACT(JSON_ARRAY('NaN'::DOUBLE), '$[0]')",
        "JSON_EXTRACT_STRING(JSON_ARRAY('NaN'::DOUBLE), '$[0]')",
        "JSON_VALUE(JSON_ARRAY('NaN'::DOUBLE), '$[0]')",
        "JSON_PRETTY('[NaN]')",
        "JSON_VALID('[-nan]')",
        "JSON_EXTRACT('[inf]', '$[0]')",
        "JSON_VALUE('[-Inf]', '$[0]')",
        "JSON_TYPE('NAN')",
        "JSON_PRETTY('[nan, Infinity]')",
        "JSON_MERGE_PATCH('{\"a\": -inf}', '{}')",
        "JSON_MERGE_PATCH('{\"number\":NaN,\"text\":\"NaN\"}', '{\"other\":\"Infinity\"}')",
        "JSON_EXTRACT_STRING('{\"text\":\"NaN Infinity null\",\"value\":null}', '$.text')",
        "JSON_PRETTY('{\"text\":\"infinity\",\"missing\":null}')",
        "JSON_QUOTE('Infinity'::DOUBLE)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn json_object_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_OBJECT('a',1,'b',2)",
        "JSON_OBJECT('a',true,'b',NULL)",
        "JSON_OBJECT()",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    for expression in ["JSON_OBJECT('a')", "JSON_OBJECT(1,2)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn json_exists_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "JSON_EXISTS('{\"a\":1}', '$.a')",
        "JSON_EXISTS('{\"a\":1}', '$.b')",
        "JSON_EXISTS('{\"a\":null}', '$.a')",
        "JSON_EXISTS('{\"a\":1}', '$')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT JSON_EXISTS('x', '$.a') AS v").is_err());
    Ok(())
}

#[test]
fn json_pretty_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["JSON_PRETTY('{\"a\":1}')", "JSON_PRETTY('[1,2]')"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    assert!(engine.execute_sql("SELECT JSON_PRETTY('x') AS v").is_err());
    Ok(())
}

#[test]
fn json_group_array_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(JSON_GROUP_ARRAY(x) AS VARCHAR) AS v FROM (VALUES (1),(NULL),(2)) v(x)";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    let empty = engine.execute_sql("SELECT JSON_GROUP_ARRAY(x) AS v FROM (VALUES (1)) v(x) WHERE 1=0")?;
    if empty.height() > 0 {
        assert!(empty.column("v")?.str()?.get(0).is_none());
    }
    Ok(())
}

#[test]
fn json_group_object_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let sql = "SELECT CAST(JSON_GROUP_OBJECT(k, v) AS VARCHAR) AS j FROM (VALUES ('a',1),('b',2)) t(k,v)";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("j")?.str()?.get(0), Some(expected.as_str()));
    let null_value = engine.execute_sql("SELECT JSON_GROUP_OBJECT(k, v) AS j FROM (VALUES ('a',NULL)) t(k,v)")?;
    assert_eq!(null_value.column("j")?.str()?.get(0), Some("{\"a\":null}"));
    assert!(engine.execute_sql("SELECT JSON_GROUP_OBJECT(k, v) AS j FROM (VALUES (NULL,2)) t(k,v)").is_err());
    Ok(())
}

#[test]
fn json_operators_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "'{\"a\":1}' -> 'a'",
        "'{\"a\":\"x\"}' ->> 'a'",
        "'[10,20]' -> 1",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    let sql = "SELECT CAST(json_data -> key AS VARCHAR) AS v FROM (VALUES ('{\"a\":1}','a')) t(json_data,key)";
    let expected: String = duck.query_row(sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()));
    Ok(())
}

#[test]
fn repeat_list_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "REPEAT([1, 2], 2)",
        "REPEAT([1, NULL, 2], 2)",
        "REPEAT([1, 2], 0)",
    ] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn contains_list_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CONTAINS([1, 2], 2)",
        "CONTAINS([1, 2], 3)",
        "CONTAINS([1.0, 2.0], 2)",
        "CONTAINS([1, 2], 1.5)",
        "CONTAINS(['a', 'b'], 'a')",
        "CONTAINS([1, NULL], 1)",
    ] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    for expression in ["CONTAINS([1, 2], NULL)", "CONTAINS(NULL, 1)"] {
        let query = format!("SELECT {expression} AS v");
        let expected: Option<bool> = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.bool()?.get(0);
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn concat_lists_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CONCAT([1, 2], [3])",
        "CONCAT([1, 2], NULL)",
        "CONCAT(NULL, [1, 2])",
        "CONCAT([1.0, 2.0], [3])",
        "CONCAT(['a', 'b'], ['c'])",
        "CONCAT([1, NULL], [3])",
        "CONCAT(NULL, NULL)",
    ] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    let query = "SELECT CONCAT([1, 2], 'x') AS v";
    assert!(engine.execute_sql(query).is_err());
    Ok(())
}

#[test]
fn empty_array_literal_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["TYPEOF([])", "ARRAY_TO_STRING([], ',')", "CAST([] AS VARCHAR)", "[] = []", "ARRAY_LENGTH([])"] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn list_sum_overflow_returns_an_error_instead_of_panicking() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let error = engine.execute_sql("SELECT LIST_SUM([9223372036854775807, 1])").expect_err("overflow");
    assert!(error.to_string().contains("LIST_SUM overflowed"), "{error}");
    let result = engine.execute_sql("SELECT CAST(LIST_SUM([1, 2, 3]) AS BIGINT) AS v")?;
    assert_eq!(result.column("v")?.i64()?.get(0), Some(6));
    Ok(())
}

#[test]
fn list_product_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["LIST_PRODUCT([2, 3, 4])", "LIST_PRODUCT([1, NULL, 2])", "LIST_PRODUCT([0, 2])", "LIST_PRODUCT([1.5, 2])"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    for expression in ["LIST_PRODUCT([])", "LIST_PRODUCT([NULL])"] {
        let sql = format!("SELECT {expression} IS NULL AS v");
        assert_eq!(engine.execute_sql(&sql)?.column("v")?.bool()?.get(0), Some(true), "{expression}");
    }
    Ok(())
}

#[test]
fn list_aggregate_sum_overflow_returns_an_error() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let error = engine.execute_sql("SELECT LIST_AGGREGATE([9223372036854775807, 1], 'sum')").expect_err("overflow");
    assert!(error.to_string().contains("overflowed"), "{error}");
    let result = engine.execute_sql("SELECT CAST(LIST_AGGREGATE([1, 2, 3], 'sum') AS BIGINT) AS v")?;
    assert_eq!(result.column("v")?.i64()?.get(0), Some(6));
    Ok(())
}

#[test]
fn list_aggregate_product_and_any_value_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_AGGREGATE([2, 3], 'product')",
        "LIST_AGGREGATE([NULL, 3], 'any_value')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    let duck_null: bool = duck.query_row("SELECT LIST_AGGREGATE([], 'any_value') IS NULL", [], |row| row.get(0))?;
    let engine_null = engine.execute_sql("SELECT LIST_AGGREGATE([], 'any_value') IS NULL AS v")?.column("v")?.bool()?.get(0);
    assert_eq!(engine_null, Some(duck_null));
    Ok(())
}

#[test]
fn list_aggregate_extended_names_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_AGGREGATE([2, 3], 'first')",
        "LIST_AGGREGATE([2, 3], 'last')",
        "LIST_AGGREGATE([2, 3], 'var_pop')",
        "LIST_AGGREGATE([2, 3], 'stddev_pop')",
        "LIST_AGGREGATE([2, 2, 3], 'mode')",
        "LIST_AGGREGATE([2, 3], 'bit_and')",
        "LIST_AGGREGATE([2, 3], 'bit_or')",
        "LIST_AGGREGATE([2, 3], 'bit_xor')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn list_aggregate_list_and_string_agg_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_AGGREGATE([2, NULL, 3], 'list')",
        "LIST_AGGREGATE([], 'list')",
        "LIST_AGGREGATE([2, NULL, 3], 'string_agg')",
        "LIST_AGGREGATE([1.5, 2], 'string_agg')",
        "LIST_AGGREGATE([], 'string_agg')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        let actual = result.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn list_aggregate_bool_names_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_AGGREGATE([TRUE, FALSE], 'bool_and')",
        "LIST_AGGREGATE([TRUE, FALSE], 'bool_or')",
        "LIST_AGGREGATE([TRUE, NULL], 'bool_and')",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    for expression in ["LIST_AGGREGATE([], 'bool_and')", "LIST_AGGREGATE([], 'bool_or')"] {
        let engine_null = engine.execute_sql(&format!("SELECT {expression} IS NULL AS v"))?.column("v")?.bool()?.get(0);
        assert_eq!(engine_null, Some(true), "{expression}");
    }
    Ok(())
}

#[test]
fn list_string_agg_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["LIST_STRING_AGG([1, 2])", "LIST_STRING_AGG(['a', NULL, 'b'])"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        let actual = result.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn list_aggregate_count_if_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let expression = "LIST_AGGREGATE([TRUE, FALSE, TRUE], 'count_if')";
    let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
    let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
    let result = engine.execute_sql(&sql)?;
    assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    Ok(())
}

#[test]
fn list_aggregate_count_if_empty_is_null() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let result = engine.execute_sql("SELECT LIST_AGGREGATE([], 'count_if') IS NULL AS v")?;
    assert_eq!(result.column("v")?.bool()?.get(0), Some(true));
    Ok(())
}

#[test]
fn list_stddev_and_var_aliases_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_STDDEV_SAMP([1, 2, 3])",
        "LIST_STDDEV_POP([1, 2, 3])",
        "LIST_VAR_SAMP([1, 2, 3])",
        "LIST_VAR_POP([1, 2, 3])",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{expression}");
    }
    Ok(())
}

#[test]
fn list_bool_aggregates_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_BOOL_AND([true, true])",
        "LIST_BOOL_AND([true, false])",
        "LIST_BOOL_AND([true, NULL])",
        "LIST_BOOL_AND([NULL, NULL])",
        "LIST_BOOL_AND(CAST([] AS BOOLEAN[]))",
        "LIST_BOOL_AND(NULL)",
        "LIST_BOOL_OR([false, true])",
        "LIST_BOOL_OR([false, NULL])",
        "LIST_BOOL_OR([NULL, NULL])",
        "LIST_BOOL_OR(CAST([] AS BOOLEAN[]))",
        "LIST_BOOL_OR(NULL)",
        "RANGE(1, 5, 0)",
        "GENERATE_SERIES(1, 5, 0)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine
            .execute_sql(&sql)?
            .column("v")?
            .as_materialized_series()
            .str()?
            .get(0)
            .map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn range_dynamic_steps_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let steps = df! {
        "k" => [0_i32, 1, 2, 3],
        "s" => [Some(0_i64), Some(1), Some(-1), None]
    }?;
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, s BIGINT); INSERT INTO t VALUES (0,0),(1,1),(2,-1),(3,NULL)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &steps)?;
    for expression in ["RANGE(1, 5, s)", "GENERATE_SERIES(1, 5, s)", "RANGE(5, 1, s)", "GENERATE_SERIES(5, 1, s)"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t ORDER BY k");
        let ours: Vec<Option<String>> = engine
            .execute_sql(&sql)?
            .column("v")?
            .str()?
            .iter()
            .map(|value| value.map(str::to_string))
            .collect();
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        assert_eq!(ours, theirs, "{expression}");
    }
    assert!(engine.execute_sql("SELECT LIST_BOOL_AND([1, 0]) AS v").is_err());
    assert!(engine.execute_sql("SELECT LIST_BOOL_OR([0, 2]) AS v").is_err());
    assert!(duck.query_row("SELECT LIST_BOOL_AND([1, 0]) AS v", [], |row| row.get::<_, Option<String>>(0)).is_err());
    assert!(duck.query_row("SELECT LIST_BOOL_OR([0, 2]) AS v", [], |row| row.get::<_, Option<String>>(0)).is_err());
    Ok(())
}

#[test]
fn append_and_prepend_list_elements_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_APPEND(CAST([[1, 2]] AS INT[][]), [3, 4])",
        "LIST_APPEND(CAST([] AS INT[][]), [3, 4])",
        "LIST_PREPEND([3, 4], CAST([[1, 2]] AS INT[][]))",
        "ARRAY_APPEND(CAST([[1, 2]] AS INT[][]), [3, 4])",
        "ARRAY_PREPEND([3, 4], CAST([[1, 2]] AS INT[][]))",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn append_list_literal_is_refused_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_APPEND([1, 2], [3, 4])",
        "LIST_APPEND([1, 2], CAST([3, 4] AS INT[]))",
        "LIST_PREPEND([3, 4], [1, 2])",
        "ARRAY_APPEND([1, 2], [3, 4])",
        "ARRAY_PREPEND([3, 4], [1, 2])",
    ] {
        let sql = format!("SELECT {expression} AS v");
        let error = engine.execute_sql(&sql).expect_err(expression).to_string();
        assert!(error.contains("list of lists"), "{expression}: {error}");
        assert!(duck.query_row(&sql, [], |row| row.get::<_, Option<String>>(0)).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn list_replace_untyped_empty_list_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["LIST_REPLACE([], 1, 9)", "ARRAY_REPLACE([], 1, 9)"] {
        let sql = format!("SELECT {expression} AS v");
        assert!(engine.execute_sql(&sql).is_err(), "{expression}");
    }
    let typed = engine.execute_sql("SELECT CAST(LIST_REPLACE(CAST([] AS INT[]), 1, 9) AS VARCHAR) AS v")?.column("v")?.str()?.get(0).map(str::to_string);
    assert_eq!(typed.as_deref(), Some("[]"));
    Ok(())
}

#[test]
fn resize_untyped_empty_list_with_pad_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["LIST_RESIZE([], 3, 9)", "ARRAY_RESIZE([], 3, 9)"] {
        let sql = format!("SELECT {expression} AS v");
        assert!(engine.execute_sql(&sql).is_err(), "{expression}");
        assert!(duck.query_row(&sql, [], |row| row.get::<_, Option<String>>(0)).is_err(), "{expression}");
    }
    let empty = engine.execute_sql("SELECT CAST(LIST_RESIZE([], 3) AS VARCHAR) AS v")?.column("v")?.str()?.get(0).map(str::to_string);
    assert_eq!(empty.as_deref(), Some("[NULL, NULL, NULL]"));
    Ok(())
}

#[test]
fn array_concat_null_operands_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "ARRAY_CONCAT(NULL, [1])",
        "ARRAY_CONCAT([1], NULL)",
        "ARRAY_CONCAT(NULL, NULL)",
        "ARRAY_CONCAT(NULL, [1], NULL)",
        "ARRAY_CONCAT(NULL, [1], [2])",
        "LIST_CONCAT(NULL, [1])",
        "LIST_CONCAT([1], NULL)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine
            .execute_sql(&sql)?
            .column("v")?
            .as_materialized_series()
            .str()?
            .get(0)
            .map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn append_scalar_column_values_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df! { "k" => [1_i32, 2], "v" => [9_i64, 8] }?)?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, v BIGINT); INSERT INTO t VALUES (1,9),(2,8)")?;
    for expression in ["LIST_APPEND(CAST([1] AS INT[]), v)", "LIST_APPEND(CAST([] AS INT[]), v)", "ARRAY_APPEND(CAST([1] AS INT[]), v)"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS r FROM t ORDER BY k");
        let ours: Vec<Option<String>> = engine
            .execute_sql(&sql)?
            .column("r")?
            .str()?
            .iter()
            .map(|value| value.map(str::to_string))
            .collect();
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement
            .query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn nested_list_set_operations_are_refused_without_panicking() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LIST_UNION([[1]], [[2]])",
        "LIST_INTERSECT([[1]], [[1]])",
        "LIST_DIFFERENCE([[1]], [[2]])",
        "LIST_SYMMETRIC_DIFFERENCE([[1]], [[2]])",
    ] {
        let sql = format!("SELECT {expression} AS v");
        assert!(engine.execute_sql(&sql).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn nested_list_membership_uses_same_depth_values() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for (expression, expected) in [
        ("LIST_CONTAINS([[1]], [1])", "true"),
        ("LIST_POSITION([[1]], [1])", "1"),
        ("LIST_COUNT([[1]], [1])", "1"),
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let value = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        assert_eq!(value.as_deref(), Some(expected), "{expression}");
    }
    for expression in ["LIST_CONTAINS([[1]], [[1]])", "LIST_POSITION([[1]], 1)", "LIST_COUNT([[1]], 1)"] {
        assert!(engine.execute_sql(&format!("SELECT {expression} AS v")).is_err(), "{expression}");
    }
    Ok(())
}

#[test]
fn coalesce_predicates_preserve_row_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let source = "(VALUES (1, NULL, NULL), (2, 0, 'fallback'), (3, 7, 'other'), (4, -2, '')) t(id, n, s)";
    for predicate in [
        "COALESCE(n, 0) = 0", "COALESCE(n, 0) = 7",
        "COALESCE(s, 'fallback') = 'fallback'", "COALESCE(s, 'fallback') = 'other'",
        "COALESCE(NULL, n, 0) = 0", "COALESCE(NULL, s, 'fallback') = 'other'",
        "COALESCE(0, n) = 7", "COALESCE('first', s) = 'other'",
        "COALESCE(1, '2') = '1'", "COALESCE(1, '2') = '2'",
        "COALESCE(NULL, 0) = 1", "COALESCE(NULL, 'a') = 'a'",
        "COALESCE(NULL, FALSE)", "COALESCE(NULL, TRUE)", "COALESCE(NULL, NULL)",
    ] {
        let sql = format!("SELECT CAST(id AS VARCHAR) AS v FROM {source} WHERE {predicate} ORDER BY id");
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn coalesce_predicates_do_not_hide_missing_bindings() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "COALESCE(1, missing_number) = 1",
        "COALESCE('first', missing_text) = 'first'",
        "COALESCE(TRUE, missing_boolean)",
        "COALESCE(FALSE, missing_boolean)",
    ] {
        let sql = format!("SELECT v FROM (VALUES (1), (2)) t(v) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn null_safe_predicates_preserve_nullable_row_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let source = "(VALUES (1, NULL, NULL, NULL), (2, 0, '', FALSE), (3, 7, 'x', TRUE)) t(id, n, s, b)";
    for predicate in [
        "n IS NOT DISTINCT FROM NULL", "NULL IS NOT DISTINCT FROM n",
        "n IS DISTINCT FROM NULL", "NULL IS DISTINCT FROM n",
        "s IS NOT DISTINCT FROM NULL", "NULL IS NOT DISTINCT FROM s",
        "b IS NOT DISTINCT FROM NULL", "NULL IS NOT DISTINCT FROM b",
        "NULL IS NOT DISTINCT FROM (NULL)", "(NULL) IS DISTINCT FROM NULL",
        "NULL IS NOT DISTINCT FROM CAST(NULL AS BIGINT)",
        "CAST(NULL AS VARCHAR) IS DISTINCT FROM NULL",
        "1 IS NOT DISTINCT FROM NULL", "NULL IS DISTINCT FROM 1",
        "FALSE IS NOT DISTINCT FROM NULL", "NULL IS NOT DISTINCT FROM NULL",
        "ABS(n) IS NOT DISTINCT FROM NULL", "NULL IS DISTINCT FROM COALESCE(n, 0)",
    ] {
        let sql = format!("SELECT CAST(id AS VARCHAR) AS v FROM {source} WHERE {predicate} ORDER BY id");
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn null_safe_predicates_do_not_hide_missing_bindings() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "missing IS NOT DISTINCT FROM NULL", "NULL IS NOT DISTINCT FROM missing",
        "missing IS DISTINCT FROM NULL", "NULL IS DISTINCT FROM missing",
    ] {
        let sql = format!("SELECT v FROM (VALUES (1), (2)) t(v) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn in_predicates_preserve_nulls_and_row_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let source = "(VALUES (1, NULL, NULL, NULL), (2, 1, 'x', FALSE), (3, 2, 'y', TRUE)) t(id, n, s, b)";
    for predicate in [
        "n IN (1, NULL)", "n NOT IN (1, NULL)", "n IN (NULL)", "n NOT IN (NULL)",
        "s IN ('x', NULL)", "s NOT IN ('x', NULL)",
        "b IN (FALSE, NULL)", "b NOT IN (FALSE, NULL)",
        "NULL IN (1, 2)", "NULL NOT IN (1, 2)",
        "1 IN (1, NULL)", "1 NOT IN (1, NULL)",
        "2 IN (1, (NULL))", "2 NOT IN (1, CAST(NULL AS BIGINT))",
        "2 IN (1, 3)", "2 NOT IN (1, 3)",
    ] {
        let sql = format!("SELECT CAST(id AS VARCHAR) AS v FROM {source} WHERE {predicate} ORDER BY id");
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn in_predicates_do_not_hide_missing_bindings() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "1 NOT IN (1, missing)", "NULL IN (missing)", "NULL NOT IN (missing)",
        "missing IN (NULL)", "missing NOT IN (NULL)",
    ] {
        let sql = format!("SELECT v FROM (VALUES (1), (2)) t(v) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn case_predicates_preserve_nulls_and_row_dependencies() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let source = "(VALUES (1, NULL, NULL, NULL), (2, 1, 'x', FALSE), (3, 2, 'y', TRUE)) t(id, n, s, b)";
    for predicate in [
        "CASE n WHEN 1 THEN TRUE ELSE FALSE END",
        "CASE s WHEN 'x' THEN TRUE ELSE FALSE END",
        "CASE WHEN b THEN TRUE ELSE FALSE END",
        "CASE WHEN n IS NULL THEN TRUE ELSE FALSE END",
        "CASE (NULL) WHEN 1 THEN TRUE ELSE FALSE END",
        "CASE CAST(NULL AS BIGINT) WHEN 1 THEN TRUE ELSE FALSE END",
        "CASE NULL WHEN NULL THEN TRUE ELSE FALSE END",
        "CASE WHEN CAST(NULL AS BOOLEAN) THEN TRUE ELSE FALSE END",
        "CASE WHEN NULL THEN FALSE ELSE TRUE END",
        "CASE WHEN TRUE THEN NULL ELSE FALSE END",
        "CASE 1 WHEN 1 THEN FALSE ELSE TRUE END",
        "CASE WHEN FALSE THEN TRUE END",
        "CASE 'x' WHEN 'x' THEN TRUE ELSE FALSE END",
        "(CASE WHEN TRUE THEN 0 ELSE 2 END) = 2",
    ] {
        let sql = format!("SELECT CAST(id AS VARCHAR) AS v FROM {source} WHERE {predicate} ORDER BY id");
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn case_predicates_do_not_hide_missing_bindings() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "CASE WHEN TRUE THEN FALSE ELSE missing END",
        "CASE WHEN FALSE THEN missing ELSE FALSE END",
        "CASE 1 WHEN 1 THEN FALSE ELSE missing END",
        "CASE NULL WHEN missing THEN TRUE ELSE FALSE END",
    ] {
        let sql = format!("SELECT v FROM (VALUES (1), (2)) t(v) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn constant_integer_comparisons_preserve_exact_precision() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (left, right) in [
        ("9007199254740992", "9007199254740993"),
        ("-9007199254740993", "-9007199254740992"),
        ("9223372036854775806", "9223372036854775807"),
        ("18446744073709551614", "18446744073709551615"),
        ("CAST('9007199254740993' AS BIGINT)", "9007199254740992"),
        ("9007199254740992 + 1", "9007199254740992"),
        ("CAST(NULL AS BIGINT)", "1"), ("NULL", "NULL"),
    ] {
        for operator in ["=", "<>", "<", "<=", ">", ">="] {
            let sql = format!(
                "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
                 WHERE ({left}) {operator} ({right}) ORDER BY id",
            );
            let mut statement = duck.prepare(&sql)?;
            let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            let result = engine.execute_sql(&sql)?;
            let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
                .map(|value| value.map(String::from)).collect();
            assert_eq!(actual, expected, "{sql}");
        }
    }
    Ok(())
}

#[test]
fn constant_between_predicates_preserve_exact_precision() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (value, low, high) in [
        ("9007199254740993", "9007199254740992", "9007199254740992"),
        ("9007199254740992", "9007199254740993", "9007199254740994"),
        ("9007199254740993", "9007199254740992", "9007199254740994"),
        ("9007199254740993", "9007199254740993", "9007199254740993"),
        ("-9007199254740993", "-9007199254740992", "-9007199254740992"),
        ("9223372036854775807", "9223372036854775806", "9223372036854775806"),
        ("18446744073709551615", "18446744073709551614", "18446744073709551614"),
        ("CAST('9007199254740993' AS BIGINT)", "9007199254740992", "9007199254740992"),
        ("9007199254740992 + 1", "9007199254740992", "9007199254740992"),
        ("NULL", "1", "2"), ("2", "(NULL)", "3"),
        ("2", "1", "CAST(NULL AS BIGINT)"), ("1", "2", "NULL"), ("3", "NULL", "2"),
        ("2", "3", "1"),
    ] {
        for operator in ["BETWEEN", "NOT BETWEEN"] {
            let sql = format!(
                "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
                 WHERE ({value}) {operator} ({low}) AND ({high}) ORDER BY id",
            );
            let mut statement = duck.prepare(&sql)?;
            let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            let result = engine.execute_sql(&sql)?;
            let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
                .map(|value| value.map(String::from)).collect();
            assert_eq!(actual, expected, "{sql}");
        }
    }
    Ok(())
}

#[test]
fn constant_null_and_truth_tests_match_typed_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "'text' IS NULL", "'text' IS NOT NULL", "'' IS NULL",
        "CAST(NULL AS BIGINT) IS NULL", "CAST(NULL AS BIGINT) IS NOT NULL",
        "CAST(NULL AS BOOLEAN) IS TRUE", "CAST(NULL AS BOOLEAN) IS NOT TRUE",
        "CAST(NULL AS BOOLEAN) IS FALSE", "CAST(NULL AS BOOLEAN) IS NOT FALSE",
        "CAST(NULL AS BOOLEAN) IS UNKNOWN", "CAST(NULL AS BOOLEAN) IS NOT UNKNOWN",
        "CAST('false' AS BOOLEAN) IS TRUE", "CAST('true' AS BOOLEAN) IS FALSE",
        "CAST('false' AS BOOLEAN) IS FALSE", "CAST('true' AS BOOLEAN) IS TRUE",
        "DATE '2024-01-01' IS NULL", "DATE '2024-01-01' IS NOT NULL",
        "(1 + 2) IS NULL", "(1 + 2) IS NOT NULL",
    ] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {predicate} ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn constant_string_predicates_match_typed_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "REGEXP_MATCHES('abc', '^z', 'i')",
        "REGEXP_MATCHES('AbC', '^a', 'i')",
        "REGEXP_MATCHES('AbC', '^a', 'c')",
        "REGEXP_FULL_MATCH('abc', 'z')",
        "REGEXP_MATCHES(CAST(NULL AS VARCHAR), 'x')",
        "REGEXP_MATCHES('abc', CAST(NULL AS VARCHAR))",
        "STARTS_WITH(CAST(NULL AS VARCHAR), 'x')",
        "ENDS_WITH('abc', CAST(NULL AS VARCHAR))",
        "CONTAINS(CAST(NULL AS VARCHAR), 'x')",
        "NOT CONTAINS('abc', CAST(NULL AS VARCHAR))",
        "STARTS_WITH(CONCAT('a', 'b'), 'z')",
        "ENDS_WITH(LOWER('ABC'), 'z')",
        "CONTAINS(SUBSTRING('abc', 1, 2), 'z')",
        "COALESCE(REGEXP_MATCHES('abc', NULL), FALSE)",
    ] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {predicate} ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn constant_like_predicates_preserve_typed_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "CAST(9007199254740993 AS VARCHAR) LIKE '9007199254740992'",
        "CAST(9007199254740993 AS VARCHAR) LIKE '9007199254740993'",
        "CAST(18446744073709551615 AS VARCHAR) LIKE '18446744073709551615'",
        "CAST(NULL AS VARCHAR) LIKE 'x%'", "'abc' LIKE CAST(NULL AS VARCHAR)",
        "CAST(NULL AS VARCHAR) NOT LIKE 'x%'", "NOT ('abc' LIKE NULL)",
        "CAST(NULL AS VARCHAR) ILIKE 'x%'", "'abc' NOT ILIKE CAST(NULL AS VARCHAR)",
        "LOWER('ABC') LIKE 'z%'", "CONCAT('a', 'b') ILIKE 'Z%'",
        "'AbC' ILIKE 'a_c'", "'AbC' NOT ILIKE 'a_c'",
        "'a_b' LIKE 'a#_b' ESCAPE '#'", "'acb' LIKE 'a#_b' ESCAPE '#'",
        "'A%B' ILIKE 'a#%b' ESCAPE '#'", "'ACB' ILIKE 'a#%b' ESCAPE '#'",
        "'' LIKE ''", "'' NOT LIKE '%'", "'é' LIKE '_'",
    ] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {predicate} ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn constant_regex_operators_preserve_typed_values() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (predicate, oracle) in [
        ("CAST(9007199254740993 AS VARCHAR) ~ '^9007199254740992$'", "REGEXP_MATCHES(CAST(9007199254740993 AS VARCHAR), '^9007199254740992$')"),
        ("CAST(9007199254740993 AS VARCHAR) ~ '^9007199254740993$'", "REGEXP_MATCHES(CAST(9007199254740993 AS VARCHAR), '^9007199254740993$')"),
        ("CAST(18446744073709551615 AS VARCHAR) ~ '^18446744073709551615$'", "REGEXP_MATCHES(CAST(18446744073709551615 AS VARCHAR), '^18446744073709551615$')"),
        ("CAST(NULL AS VARCHAR) ~ 'x'", "REGEXP_MATCHES(CAST(NULL AS VARCHAR), 'x')"),
        ("'abc' !~ CAST(NULL AS VARCHAR)", "NOT REGEXP_MATCHES('abc', CAST(NULL AS VARCHAR))"),
        ("'AbC' ~* '^abc$'", "REGEXP_MATCHES('AbC', '^abc$', 'i')"),
        ("'AbC' !~* '^abc$'", "NOT REGEXP_MATCHES('AbC', '^abc$', 'i')"),
        ("CAST(NULL AS VARCHAR) !~* 'x'", "NOT REGEXP_MATCHES(CAST(NULL AS VARCHAR), 'x', 'i')"),
        ("'AbC' ~ '^abc$'", "REGEXP_MATCHES('AbC', '^abc$')"),
        ("CAST(9007199254740993 AS VARCHAR) RLIKE '^9007199254740992$'", "REGEXP_MATCHES(CAST(9007199254740993 AS VARCHAR), '^9007199254740992$')"),
        ("CAST(NULL AS VARCHAR) NOT RLIKE 'x'", "NOT REGEXP_MATCHES(CAST(NULL AS VARCHAR), 'x')"),
        ("CAST(9007199254740993 AS VARCHAR) SIMILAR TO '^9007199254740992$'", "CAST(9007199254740993 AS VARCHAR) SIMILAR TO '^9007199254740992$'"),
        ("CAST(NULL AS VARCHAR) NOT SIMILAR TO 'x'", "CAST(NULL AS VARCHAR) NOT SIMILAR TO 'x'"),
        ("LOWER('ABC') ~ '^z'", "REGEXP_MATCHES(LOWER('ABC'), '^z')"),
    ] {
        let query = |condition: &str| format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {condition} ORDER BY id",
        );
        let mut statement = duck.prepare(&query(oracle))?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&query(predicate))?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{predicate}");
    }
    Ok(())
}

#[test]
fn constant_cast_predicates_preserve_boolean_and_null_results() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "CAST(FALSE AS BOOLEAN)", "CAST(TRUE AS BOOLEAN)",
        "CAST(NULL AS BOOLEAN)", "NOT CAST(NULL AS BOOLEAN)",
        "NOT CAST(TRUE AS BOOLEAN)", "CAST('false' AS BOOLEAN)",
        "TRY_CAST('invalid' AS BOOLEAN)", "NOT TRY_CAST('invalid' AS BOOLEAN)",
        "TRY_CAST('false' AS BOOLEAN)", "TRY_CAST('true' AS BOOLEAN)",
        "CAST(0 AS BIGINT)", "CAST(1 AS BIGINT)", "CAST(-1 AS BIGINT)",
        "CAST(0 AS DOUBLE)", "TRY_CAST('invalid' AS BIGINT)",
        "CAST(TRUE AS BOOLEAN) AND TRY_CAST('invalid' AS BOOLEAN)",
        "CAST(FALSE AS BOOLEAN) OR TRY_CAST('invalid' AS BOOLEAN)",
    ] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {predicate} ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}

#[test]
fn bare_constant_arithmetic_predicates_use_typed_evaluation() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "1 - 1", "2 * 0", "6 / 3 - 2", "5 % 5", "1 & 0", "0 | 0",
        "-0", "+0", "2.0 - 2.0", "NULL + 1", "-NULL", "NOT (NULL + 1)",
        "1 + 1",
    ] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE {predicate} ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    for predicate in [
        "FALSE AND missing", "TRUE OR missing", "FALSE AND NO_SUCH_FUNCTION(1)",
    ] {
        let sql = format!("SELECT id FROM (VALUES (1), (2)) t(id) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "{sql}");
    }
    Ok(())
}

#[test]
fn constant_predicates_cannot_hide_invalid_function_modifiers() {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "STARTS_WITH(DISTINCT 'abc', 'z')", "STARTS_WITH(DISTINCT 'abc', 'a')",
        "STARTS_WITH(DISTINCT CAST(NULL AS VARCHAR), 'a')",
        "ABS(DISTINCT 0)", "ABS(DISTINCT 1)",
        "CONTAINS('abc', 'z') OVER ()", "CONTAINS('abc', 'a') OVER ()",
    ] {
        let sql = format!("SELECT id FROM (VALUES (1), (2)) t(id) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "invalid modifier accepted: {sql}");
    }
}

#[test]
fn constant_pattern_expressions_preserve_native_row_filtering() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for operator in ["LIKE", "ILIKE", "SIMILAR TO"] {
        let patterns = if operator == "SIMILAR TO" {
            ["LOWER('^A.*$')", "CONCAT('^a', '.*$')", "CAST(NULL AS VARCHAR)", "('^z$')"]
        } else {
            ["LOWER('A%')", "CONCAT('a', '%')", "CAST(NULL AS VARCHAR)", "('z%')"]
        };
        for pattern in patterns {
            let sql = format!(
                "SELECT s FROM (VALUES ('abc'), ('z')) t(s) WHERE s {operator} {pattern} ORDER BY s",
            );
            let mut statement = duck.prepare(&sql)?;
            let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            let result = engine.execute_sql(&sql)?;
            let actual: Vec<Option<String>> = result.column("s")?.str()?.iter()
                .map(|value| value.map(String::from)).collect();
            assert_eq!(actual, expected, "{sql}");
        }
    }
    for pattern in ["s", "LOWER(DISTINCT 'A%')"] {
        let sql = format!("SELECT s FROM (VALUES ('abc'), ('z')) t(s) WHERE s LIKE {pattern}");
        assert!(engine.execute_sql(&sql).is_err(), "invalid pattern accepted: {sql}");
    }
    Ok(())
}

#[test]
fn typed_null_predicates_cannot_hide_pattern_input_type_errors() {
    let engine = seaglass_sql::engine::create_engine();
    for predicate in [
        "CAST(NULL AS BIGINT) LIKE 'x'",
        "CAST(NULL AS BOOLEAN) ILIKE 'x'",
        "CAST(NULL AS DATE) SIMILAR TO 'x'",
        "NOT (CAST(NULL AS BIGINT) LIKE 'x')",
    ] {
        let sql = format!("SELECT id FROM (VALUES (1), (2)) t(id) WHERE {predicate}");
        assert!(engine.execute_sql(&sql).is_err(), "invalid operand type accepted: {sql}");
    }
}

#[test]
fn typed_null_patterns_cannot_hide_non_string_pattern_types() {
    let engine = seaglass_sql::engine::create_engine();
    for operator in ["LIKE", "ILIKE", "SIMILAR TO"] {
        for pattern in ["CAST(NULL AS BIGINT)", "CAST(NULL AS BOOLEAN)", "CAST(NULL AS DATE)"] {
            let sql = format!("SELECT s FROM (VALUES ('abc'), ('z')) t(s) WHERE s {operator} {pattern}");
            assert!(engine.execute_sql(&sql).is_err(), "invalid pattern type accepted: {sql}");
        }
    }
}

#[test]
fn numeric_searched_case_where_predicates_match_native_truthiness() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for condition in ["0", "1", "-1", "2.5", "NULL", "18446744073709551615"] {
        let sql = format!(
            "SELECT CAST(id AS VARCHAR) AS v FROM (VALUES (1), (2)) t(id) \
             WHERE CASE WHEN {condition} THEN TRUE ELSE FALSE END ORDER BY id",
        );
        let mut statement = duck.prepare(&sql)?;
        let expected: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let result = engine.execute_sql(&sql)?;
        let actual: Vec<Option<String>> = result.column("v")?.str()?.iter()
            .map(|value| value.map(String::from)).collect();
        assert_eq!(actual, expected, "{sql}");
    }
    Ok(())
}
