//! String functions compared with DuckDB over text with edge whitespace, an empty string,
//! NULL, and non-ASCII characters.
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;

#[test]
fn string_functions_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let values: [Option<&str>; 6] = [Some("Hello World"), Some("  xx  "), Some(""), None, Some("ÄÖü ñ é"), Some("a,b,,c")];
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE t (k INTEGER, s VARCHAR)")?;
    for (key, value) in values.iter().enumerate() {
        duck.execute("INSERT INTO t VALUES (?, ?)", duckdb::params![i32::try_from(key)?, value])?;
    }
    let mut engine = seaglass_sql::engine::create_engine();
    engine.register_table("t", &df!("k" => (0..6).collect::<Vec<i32>>(), "s" => values)?)?;
    for expression in [
        "LPAD(s, 8, 'ab')",
        "RPAD(s, 13, 'xyz')",
        "LPAD(s, 9, 'äö')",
        "RPAD(s, 2, 'ab')",
        "PREFIX(s, 'He')",
        "SUFFIX(s, 'ld')",
        "STRING_TO_ARRAY(s, ',')",
        "ORD(s)",
        "UNICODE(s)",
        "ASCII(s)",
        "TRIM(BOTH 'x ' FROM s)",
        "LTRIM(s, ' x')",
        "INSTR(s, '')",
        "STRPOS(s, 'l')",
        "REPLACE(s, 'l', '')",
        "TRANSLATE(s, 'lo', 'L')",
        "CONCAT_WS(',', s, NULL, s)",
        "REPEAT(s, 3)",
        "SUBSTRING(s, -3)",
        "UPPER(s)",
        "REVERSE(s)",
        "HEX(s)",
        "TO_HEX(LENGTH(s) - 3)",
        "BIN(s)",
        "BIN(LENGTH(s))",
        "JARO_SIMILARITY(s, 'Hallo')",
        "JARO_WINKLER_SIMILARITY(s, '')",
        // DuckDB's edit distances count bytes; ours count characters, so compare ASCII rows.
        "CASE WHEN s = 'ÄÖü ñ é' THEN NULL ELSE DAMERAU_LEVENSHTEIN(s, 'eHllo World') END",
        "CASE WHEN s = 'ÄÖü ñ é' THEN NULL ELSE DAMERAU_LEVENSHTEIN(s, '') END",
        // Lengths and positions are BIGINT, so they may go below zero.
        "LENGTH(s) - 5",
        "STRPOS(s, 'o') - 3",
        "LENGTH(s) * 2 - 30",
        "BIT_LENGTH(s) - 100",
        "TYPEOF(LENGTH(s))",
        "TRIM(LEADING FROM s)",
        "TRIM(TRAILING FROM s)",
        "TRIM(BOTH FROM s)",
        "s GLOB 'H*'",
        "s GLOB '*o W*'",
        "s GLOB '?????'",
        "s GLOB '[a-h]*'",
        "s GLOB '[!a-h]*'",
        "s GLOB 'a,b?,c'",
        "s GLOB ''",
        "STRIP_ACCENTS(s)",
        "NFC_NORMALIZE(s || 'e\u{301}')",
        "LENGTH(NFC_NORMALIZE(s || 'e\u{301}'))",
        "STRLEN(s)",
        "FORMAT_BYTES(LENGTH(s) * 700 - 2000)",
        "FORMAT_BYTES(1023)",
        "FORMAT_BYTES(1099511627775)",
        "FORMAT_BYTES(9223372036854775807)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v FROM t ORDER BY k");
        let mut statement = duck.prepare(&sql)?;
        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?.collect::<std::result::Result<_, _>>()?;
        let ours: Vec<Option<String>> =
            engine.execute_sql(&sql)?.column("v")?.str()?.iter().map(|value| value.map(String::from)).collect();
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn escape_and_dollar_quoted_strings() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT E'a\\tb' AS a", "a\tb".to_string()),
        ("SELECT E'line1\\nline2' AS a", "line1\nline2".to_string()),
        ("SELECT E'quote\\'end' AS a", "quote'end".to_string()),
        ("SELECT E'back\\\\slash' AS a", "back\\slash".to_string()),
        ("SELECT $$dollar$$ AS a", "dollar".to_string()),
        ("SELECT $tag$body$tag$ AS a", "body".to_string()),
    ] {
        let ours = engine.execute_sql(sql)?;
        let value = ours.column("a")?.str()?.get(0).map(str::to_string);
        assert_eq!(value.as_ref(), Some(&expected), "{sql}");
        let theirs: Option<String> = duck.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(value, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn hamming_and_jaccard_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (sql, expected) in [
        ("SELECT CAST(HAMMING('abc', 'abd') AS VARCHAR) AS a", "1"),
        ("SELECT CAST(HAMMING('abc', 'abc') AS VARCHAR) AS a", "0"),
        ("SELECT CAST(JACCARD('abc', 'abd') AS VARCHAR) AS a", "0.5"),
        ("SELECT CAST(JACCARD('abc', 'abc') AS VARCHAR) AS a", "1.0"),
        ("SELECT CAST(JACCARD('aab', 'ab') AS VARCHAR) AS a", "1.0"),
        ("SELECT CAST(JACCARD('abc', 'def') AS VARCHAR) AS a", "0.0"),
    ] {
        let ours = engine.execute_sql(sql)?;
        assert_eq!(ours.column("a")?.str()?.get(0), Some(expected), "{sql}");
        let theirs: Option<String> = duck.query_row(sql, [], |row| row.get(0))?;
        assert_eq!(Some(expected.to_string()), theirs, "{sql}");
    }
    for (sql, expected) in [
        ("SELECT HAMMING('abc', 'ab') AS a", "Strings must be of equal length"),
        ("SELECT HAMMING('', '') AS a", "Strings must be of length > 0"),
        ("SELECT JACCARD('', 'a') AS a", "An argument too short"),
    ] {
        let message = engine
            .execute_sql(sql)
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default();
        assert!(message.contains(expected), "{sql}: {message}");
    }
    for sql in ["SELECT HAMMING('abc', NULL) AS a", "SELECT JACCARD(NULL, 'a') AS a"] {
        assert_eq!(engine.execute_sql(sql)?.column("a")?.null_count(), 1, "{sql}");
    }
    Ok(())
}

#[test]
fn regexp_escape_and_to_base_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for text in ["a.b*c", "#&~/@!%_,:;<>=", "", "abcXYZ019", "x(y)[z]{1}"] {
        let literal = text.replace('\\', "\\\\").replace('\'', "''");
        let sql = format!("SELECT CAST(REGEXP_ESCAPE('{literal}') AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in ["TO_BASE(15, 2)", "TO_BASE(255, 16)", "TO_BASE(0, 10)", "TO_BASE(35, 36)"] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for (sql, expected) in [
        ("SELECT TO_BASE(-15, 2) AS a", "'to_base' number must be greater than or equal to 0"),
        ("SELECT TO_BASE(10, 1) AS a", "'to_base' radix must be between 2 and 36"),
    ] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains(expected), "{message}");
    }
    Ok(())
}

#[test]
fn parse_filename_and_parse_path_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "PARSE_FILENAME('/a/b/c.txt')",
        "PARSE_FILENAME('/a/b/')",
        "PARSE_FILENAME('C:\\\\dir\\\\file.csv')",
        "PARSE_FILENAME('')",
        "PARSE_FILENAME(NULL)",
        "PARSE_FILENAME('/a/b/c.txt', 'utf-8')",
        "ARRAY_TO_STRING(PARSE_PATH('/a/b/c.txt'), '|')",
        "ARRAY_TO_STRING(PARSE_PATH('C:\\\\dir\\\\file.csv'), '|')",
        "ARRAY_TO_STRING(PARSE_PATH('a//b'), '|')",
        "ARRAY_TO_STRING(PARSE_PATH('//a'), '|')",
        "ARRAY_TO_STRING(PARSE_PATH('/a/b/'), '|')",
        "ARRAY_TO_STRING(PARSE_PATH(NULL), '|')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    assert_eq!(engine.execute_sql("SELECT ARRAY_LENGTH(PARSE_PATH('')) AS a")?.column("a")?.i64()?.get(0), Some(0));
    Ok(())
}

#[test]
fn like_escape_and_ilike_escape_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        r"SELECT LIKE_ESCAPE('a%b', 'a\%b', '\') AS a",
        r"SELECT LIKE_ESCAPE('axb', 'a\%b', '\') AS a",
        r"SELECT LIKE_ESCAPE('a_b', 'a\_b', '\') AS a",
        r"SELECT LIKE_ESCAPE('a%b', 'a\%b', '') AS a",
        r"SELECT LIKE_ESCAPE('abc', 'a_c', '') AS a",
        r"SELECT ILIKE_ESCAPE('A%B', 'a\%b', '\') AS a",
        r"SELECT LIKE_ESCAPE('abc', 'a!%c', '!') AS a",
        r"SELECT LIKE_ESCAPE('abc', 'a%', NULL) AS a",
        r"SELECT LIKE_ESCAPE(NULL, 'a%', '\') AS a",
    ] {
        let cast = format!("SELECT CAST((SELECT a FROM ({sql})) AS VARCHAR) AS a");
        let column = engine.execute_sql(&cast)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&cast, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    let message = engine
        .execute_sql(r"SELECT LIKE_ESCAPE('abc', 'a%', 'xx') AS a")
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(message.contains("Escape string must be empty or one character"), "{message}");
    Ok(())
}

#[test]
fn grapheme_functions_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let text = "a\u{1F44D}\u{1F3FD}e\u{0301}";
    let literal = text.replace('\'', "''");
    for expression in [
        format!("LENGTH_GRAPHEME('{literal}')"),
        format!("LEFT_GRAPHEME('{literal}', 2)"),
        format!("RIGHT_GRAPHEME('{literal}', 2)"),
        "LEFT_GRAPHEME('abc', -1)".to_string(),
        "RIGHT_GRAPHEME('abc', -1)".to_string(),
        "RIGHT_GRAPHEME('abc', 0)".to_string(),
        "LEFT_GRAPHEME('abc', 5)".to_string(),
        "LEFT_GRAPHEME('abc', NULL)".to_string(),
        "LENGTH_GRAPHEME(NULL)".to_string(),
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
fn editdist3_measures_utf8_bytes_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in [
        "SELECT EDITDIST3('kitten', 'sitting') AS a",
        "SELECT EDITDIST3('ab', 'ba') AS a",
        "SELECT EDITDIST3('h\u{00E9}llo', 'hello') AS a",
        "SELECT EDITDIST3(NULL, 'a') AS a",
    ] {
        let cast = format!("SELECT CAST((SELECT a FROM ({sql})) AS VARCHAR) AS a");
        let column = engine.execute_sql(&cast)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&cast, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn substring_zero_and_negative_offsets_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for start in ["-8", "-7", "-6", "-5", "-1", "0", "1", "2", "6", "7"] {
        for length in ["", ", -2", ", -1", ", 0", ", 1", ", 2", ", 10"] {
            let sql = format!("SELECT SUBSTRING('abcdef', {start}{length}) AS a");
            let column = engine.execute_sql(&sql)?.column("a")?.clone();
            let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
            let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
            assert_eq!(ours, theirs, "{sql}");
        }
    }
    Ok(())
}

#[test]
fn byte_size_formatters_and_parser_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "FORMATREADABLESIZE(1500)",
        "FORMATREADABLESIZE(1024)",
        "FORMATREADABLESIZE(0)",
        "FORMATREADABLESIZE(123456789)",
        "FORMATREADABLEDECIMALSIZE(1500)",
        "FORMATREADABLEDECIMALSIZE(1024)",
        "FORMATREADABLEDECIMALSIZE(0)",
        "FORMATREADABLEDECIMALSIZE(123456789)",
        "PARSE_FORMATTED_BYTES('1.5 KiB')",
        "PARSE_FORMATTED_BYTES('1500 B')",
        "PARSE_FORMATTED_BYTES('1 MB')",
        "PARSE_FORMATTED_BYTES('1 K')",
        "PARSE_FORMATTED_BYTES('1e3 B')",
        "PARSE_FORMATTED_BYTES('1.999 KB')",
        "PARSE_FORMATTED_BYTES(' 1.5KiB')",
        "PARSE_FORMATTED_BYTES('1 MiB extra')",
        "PARSE_FORMATTED_BYTES(NULL)",
        "FORMATREADABLEDECIMALSIZE(NULL)",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for (sql, expected) in [
        ("SELECT PARSE_FORMATTED_BYTES('bogus') AS a", "Memory must have a number (e.g. 1GB)"),
        ("SELECT PARSE_FORMATTED_BYTES('-1 B') AS a", "Memory cannot be negative"),
        ("SELECT PARSE_FORMATTED_BYTES('1 Ki') AS a", "Unknown unit for memory: 'ki'"),
        ("SELECT PARSE_FORMATTED_BYTES('1 PB') AS a", "Unknown unit for memory: 'pb'"),
        ("SELECT PARSE_FORMATTED_BYTES('1500') AS a", "Unknown unit for memory: ''"),
    ] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains(expected), "{message}");
    }
    Ok(())
}

#[test]
fn base64_not_like_and_error_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for sql in ["SELECT BASE64('abc') AS a", "SELECT BASE64(NULL) AS a", "SELECT ERROR(NULL) AS a"] {
        let cast = format!("SELECT CAST((SELECT a FROM ({sql})) AS VARCHAR) AS a");
        let column = engine.execute_sql(&cast)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&cast, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for expression in [
        r"NOT_LIKE_ESCAPE('a%b','a\%b','\')",
        r"NOT_LIKE_ESCAPE('axb','a\%b','\')",
        r"NOT_ILIKE_ESCAPE('A%B','a\%b','\')",
        r"NOT_LIKE_ESCAPE(NULL,'a%','\')",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    let message = engine.execute_sql("SELECT ERROR('boom') AS a").err().map(|error| error.to_string()).unwrap_or_default();
    assert!(message.contains("boom"), "{message}");
    assert!(engine.execute_sql("SELECT ERROR(1) AS a").is_err());
    Ok(())
}

#[test]
fn mismatches_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["MISMATCHES('abc','abd')", "MISMATCHES('abc','abc')", "MISMATCHES(NULL,'a')"] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for (sql, expected) in [
        ("SELECT MISMATCHES('abc','ab') AS a", "Strings must be of equal length"),
        ("SELECT MISMATCHES('','') AS a", "Strings must be of length > 0"),
    ] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains(expected), "{message}");
    }
    Ok(())
}

#[test]
fn negative_left_right_counts_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LEFT('abc', -1)",
        "RIGHT('abc', -1)",
        "LEFT('abc', -5)",
        "RIGHT('abc', -5)",
        "LEFT('é🙂x', -1)",
        "RIGHT('é🙂x', -2)",
        "LEFT('abc', 0)",
        "RIGHT('abc', 99)",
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
fn parse_dirname_and_dirpath_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for path in ["/a/b/c.txt", "a/b/c.txt", "/c.txt", "c.txt", "/a/b/", "a//b//c.txt", r"C:\dir\file.csv", r"C:\dir\sub\file.csv", r"a\b\c.txt", ""] {
        let literal = path.replace('\'', "''");
        for function in ["PARSE_DIRNAME", "PARSE_DIRPATH"] {
            let sql = format!("SELECT {function}('{literal}') AS a");
            let column = engine.execute_sql(&sql)?.column("a")?.clone();
            let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
            let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
            assert_eq!(ours, theirs, "{sql}");
        }
    }
    for (function, separator) in [
        ("PARSE_DIRNAME", "/"),
        ("PARSE_DIRPATH", "/"),
        ("PARSE_DIRNAME", "\\"),
        ("PARSE_DIRPATH", "\\"),
    ] {
        let sql = format!("SELECT {function}('/a/b/c.txt', '{separator}') AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    for sql in ["SELECT PARSE_DIRNAME(NULL) AS a", "SELECT PARSE_DIRPATH(NULL) AS a"] {
        let column = engine.execute_sql(sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn bar_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "BAR(50, 0, 100, 10)",
        "BAR(55, 0, 100, 10)",
        "BAR(54, 0, 100, 10)",
        "BAR(56, 0, 100, 10)",
        "BAR(1, 0, 10, 7)",
        "BAR(2, 0, 10, 7)",
        "BAR(4, 0, 10, 7)",
        "BAR(9, 0, 10, 1)",
        "BAR(-10, 0, 100, 10)",
        "BAR(110, 0, 100, 10)",
        "BAR(50, 100, 0, 10)",
        "BAR(NULL, 0, 100, 10)",
        "BAR(50, 0, 100, NULL)",
    ] {
        let sql = format!("SELECT CAST(({expression}) AS VARCHAR) AS a");
        let column = engine.execute_sql(&sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    assert_eq!(engine.execute_sql("SELECT LENGTH(BAR(50,0,100)) AS a")?.column("a")?.i64()?.get(0), Some(80));
    for sql in ["SELECT BAR(0,0,100,0) AS a", "SELECT BAR(50,0,100,-1) AS a"] {
        let message = engine.execute_sql(sql).err().map(|error| error.to_string()).unwrap_or_default();
        assert!(message.contains("Max bar width must be >= 1"), "{message}");
    }
    Ok(())
}

#[test]
fn hash_matches_duckdb_value_hashes() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "HASH(1)",
        "HASH(0)",
        "HASH(1,2)",
        "HASH(NULL)",
        "HASH(TRUE)",
        "HASH(CAST(1 AS BIGINT))",
        "HASH('abc')",
        "HASH('')",
        "HASH('hello world!')",
        "HASH(CAST(1.5 AS DOUBLE))",
        "HASH(CAST(1.5 AS FLOAT))",
        "HASH(CAST(-1.5 AS DECIMAL(9,1)))",
        "HASH(CAST(-1.5 AS DECIMAL(18,1)))",
        "HASH(CAST(-1.5 AS DECIMAL(38,1)))",
        "HASH(DATE '2024-01-01')",
        "HASH(CAST('2024-01-01' AS TIMESTAMP))",
        "HASH(TIME '12:34:56')",
        "HASH('abc', 1)",
        "HASH([1,2])",
        "HASH([1])",
        "HASH(CAST([] AS INT[]))",
        "HASH([NULL])",
        "HASH([1,NULL,3])",
        "HASH([1],[2])",
        "HASH([[1,2],[3]])",
        "HASH(['a','b'])",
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
fn constant_or_null_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CONSTANT_OR_NULL(1,2,3)",
        "CONSTANT_OR_NULL(1,2,NULL)",
        "CONSTANT_OR_NULL(NULL,2)",
        "CONSTANT_OR_NULL('a','b')",
        "CONSTANT_OR_NULL(1.5,2)",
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
fn substring_grapheme_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    let text = "a\u{1F44D}\u{1F3FD}e\u{0301}";
    let literal = text.replace('\'', "''");
    for start in ["-5", "-4", "-3", "-2", "-1", "0", "1", "2", "3", "4", "5"] {
        for length in ["", ", -2", ", -1", ", 0", ", 1", ", 2", ", 10"] {
            let sql = format!("SELECT SUBSTRING_GRAPHEME('{literal}', {start}{length}) AS a");
            let column = engine.execute_sql(&sql)?.column("a")?.clone();
            let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
            let theirs = duck.query_row(&sql, [], |row| row.get::<usize, Option<String>>(0))?;
            assert_eq!(ours, theirs, "{sql}");
        }
    }
    for sql in [
        "SELECT SUBSTRING_GRAPHEME('abcdef', 2, 1) AS a",
        "SELECT SUBSTRING_GRAPHEME('abcdef', 0, 2) AS a",
        "SELECT SUBSTRING_GRAPHEME('abcdef', -1, 2) AS a",
        "SELECT SUBSTRING_GRAPHEME(NULL, 1) AS a",
    ] {
        let column = engine.execute_sql(sql)?.column("a")?.clone();
        let ours = column.as_materialized_series().str()?.get(0).map(str::to_string);
        let theirs = duck.query_row(sql, [], |row| row.get::<usize, Option<String>>(0))?;
        assert_eq!(ours, theirs, "{sql}");
    }
    Ok(())
}

#[test]
fn bit_position_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for (haystack, needle) in [("1101", "01"), ("1111", "111"), ("1101", "00")] {
        let sql = format!("SELECT CAST(BIT_POSITION('{needle}', '{haystack}') AS VARCHAR) AS v");
        let expected: String = duck.query_row(&sql, [], |row| row.get(0))?;
        let result = engine.execute_sql(&sql)?;
        assert_eq!(result.column("v")?.str()?.get(0), Some(expected.as_str()), "{haystack}/{needle}");
    }
    Ok(())
}

#[test]
fn concat_skips_null_arguments_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CONCAT('a', NULL)",
        "CONCAT(NULL, NULL)",
        "CONCAT('a', NULL, 'b')",
        "CONCAT(1, NULL)",
        "CONCAT(NULL, 2)",
    ] {
        let query = format!("SELECT {expression} AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn concat_ws_serializes_lists_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "CONCAT_WS(',', [1, 2], [3])",
        "CONCAT_WS(',', ['a', 'b'], ['c'])",
        "CONCAT_WS(',', [1, NULL], [3])",
        "CONCAT_WS(',', [1, 2], NULL, [3])",
        "CONCAT_WS('|', 1.5, [1, 2], DATE '2024-01-01')",
    ] {
        let query = format!("SELECT {expression} AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn decode_accepts_ascii_text_and_blobs_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["DECODE('YWJj')", "DECODE(CAST('abc' AS BLOB))"] {
        let query = format!("SELECT {expression} AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    assert!(duck.query_row("SELECT DECODE('é') AS v", [], |row| row.get::<usize, String>(0)).is_err());
    assert!(engine.execute_sql("SELECT DECODE('é') AS v").is_err());
    assert!(duck.query_row("SELECT ENCODE(123) AS v", [], |row| row.get::<usize, String>(0)).is_err());
    assert!(engine.execute_sql("SELECT ENCODE(123) AS v").is_err());
    Ok(())
}

#[test]
fn string_split_null_delimiter_keeps_whole_text_like_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["STRING_SPLIT('a,b', NULL)", "SPLIT('a,b', NULL)", "STR_SPLIT('', NULL)"] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn string_split_empty_text_and_delimiter_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["STRING_SPLIT('', '')", "STRING_SPLIT('', ',')", "STRING_SPLIT('a,b', '')"] {
        let query = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let expected: String = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).unwrap_or("").to_string();
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn split_part_empty_delimiter_matches_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "SPLIT_PART('a,b', '', 1)",
        "SPLIT_PART('a,b', '', 2)",
        "SPLIT_PART('a,b', '', 4)",
        "SPLIT_PART('a,b', '', -1)",
        "SPLIT_PART('', '', 1)",
        "SPLIT_PART('é', '', 1)",
        "SPLIT_PART('a,b', '', 0)",
    ] {
        let query = format!("SELECT {expression} AS v");
        let expected: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(actual, expected, "{expression}");
    }
    Ok(())
}

#[test]
fn split_part_text_index_casts_match_validation_rules() -> Result<(), Box<dyn std::error::Error>> {
    let engine = seaglass_sql::engine::create_engine();
    let adapter = seaglass_sql::adapters::ValidationAdapter::new();
    let row = std::collections::HashMap::new();
    for (expression, expected) in [
        ("SPLIT_PART('a,b,c', ',', '2')", Some("b")),
        ("SPLIT_PART('a,b,c', ',', '-2')", Some("b")),
        ("SPLIT_PART('a,b,c', ',', 'x')", None),
        ("SPLIT_PART('a,b,c', ',', '2.9')", None),
        ("SPLIT_PART('a,b,c', ',', ' 2 ')", None),
        ("SPLIT_PART('a,b,c', ',', '9223372036854775808')", None),
        ("SPLIT_PART('abc', '', 'x')", None),
        ("REGEXP_SPLIT_PART('a,b,c', ',', ' 2 ')", None),
        ("REGEXP_SPLIT_PART('a,b,c', ',', 'x')", None),
        ("REGEXP_SPLIT_PART('a,b,c', ',', (HASH(1) & 0) | 2)", Some("b")),
        ("REGEXP_SPLIT_PART('a,b,c', ',', (MD5_NUMBER('a') & 0) | 2)", Some("b")),
        ("REGEXP_SPLIT_PART('a,b,c', ',', MD5_NUMBER('a'))", None),
        ("REGEXP_SPLIT_PART('a,b,c', ',', DATE '1970-01-03')", Some("b")),
        ("REGEXP_SPLIT_PART('a,b,c', ',', TIMESTAMP '1970-01-01 00:00:00.000002')", Some("b")),
        ("REGEXP_SPLIT_PART('a,b,c', ',', TIME '00:00:00.000000002')", Some("b")),
        ("REGEXP_SPLIT_PART('a,,b,', ',', 2)", Some("")),
        ("REGEXP_SPLIT_PART('a,,b,', ',', -1)", Some("")),
        ("REGEXP_SPLIT_PART('a,,b,', ',', -2)", Some("b")),
        ("REGEXP_SPLIT_PART('a,,b,', ',', -5)", None),
        ("REGEXP_SPLIT_PART('é🙂', '', 1)", Some("é")),
        ("REGEXP_SPLIT_PART('é🙂', '', -1)", Some("🙂")),
        ("REGEXP_SPLIT_PART('é🙂', '', 3)", None),
        ("REGEXP_SPLIT_PART('é🙂', '', -3)", None),
        ("REGEXP_SPLIT_PART('', '', 1)", None),
        ("REGEXP_SPLIT_PART('', '', -1)", None),
        ("REGEXP_SPLIT_PART('', '', 2)", None),
    ] {
        let result = engine.execute_sql(&format!("SELECT {expression} AS v"))?;
        assert_eq!(result.column("v")?.str()?.get(0), expected, "SQL: {expression}");
        let expected_rule = expected.map_or(seaglass_sql::adapters::AdapterValue::Null,
            |value| seaglass_sql::adapters::AdapterValue::String(value.to_string()));
        assert_eq!(adapter.evaluate_expression(expression, &row)?, expected_rule, "rule: {expression}");
    }
    Ok(())
}

#[test]
fn padding_negative_width_and_empty_fill_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "LPAD('abc', -1, 'x')",
        "RPAD('abc', -5, 'x')",
        "LPAD('abc', 3, '')",
        "LPAD('abc', 2, '')",
        "LPAD('abc', 5, NULL)",
        "RPAD('abc', 2, NULL)",
    ] {
        let query = format!("SELECT {expression} AS v");
        let expected: Option<String> = duck.query_row(&query, [], |row| row.get(0))?;
        let result = engine.execute_sql(&query)?;
        let actual = result.column("v")?.str()?.get(0).map(String::from);
        assert_eq!(actual, expected, "{expression}");
    }
    assert!(duck.query_row("SELECT LPAD('abc', 4, '') AS v", [], |row| row.get::<usize, String>(0)).is_err());
    assert!(engine.execute_sql("SELECT LPAD('abc', 4, '') AS v").is_err());
    Ok(())
}

#[test]
fn regexp_split_null_and_empty_patterns_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "REGEXP_SPLIT_TO_ARRAY('a1b', '[0-9]')",
        "REGEXP_SPLIT_TO_ARRAY('', '[0-9]')",
        "REGEXP_SPLIT_TO_ARRAY('abc', '')",
        "REGEXP_SPLIT_TO_ARRAY('', '')",
        "REGEXP_SPLIT_TO_ARRAY('a1b', NULL)",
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
fn repeat_negative_counts_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in ["REPEAT('ab', -1)", "REPEAT('ab', -5)", "REPEAT([1, 2], -1)", "REPEAT(NULL, -1)", "REPEAT('', -1)"] {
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
fn printf_flags_and_positional_arguments_match_duckdb() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    let engine = seaglass_sql::engine::create_engine();
    for expression in [
        "PRINTF('%*d', 5, 3)",
        "PRINTF('%.*f', 2, 1.2345)",
        "PRINTF('%2$s %1$s', 'a', 'b')",
        "PRINTF('%#x', 255)",
        "PRINTF('%#o', 8)",
        "PRINTF('%#b', 5)",
        "PRINTF('%+d', 5)",
        "PRINTF('% d', 5)",
        "PRINTF('%u', -1)",
        "PRINTF('%n', 255)",
        "PRINTF('%c', 65)",
        "PRINTF('%e', 1.5)",
        "PRINTF('%g', 1.5)",
        "PRINTF('%.3d', 5)",
        "PRINTF('%-5d|', 5)",
        "PRINTF('%05d', -5)",
    ] {
        let sql = format!("SELECT CAST({expression} AS VARCHAR) AS v");
        let ours = engine.execute_sql(&sql)?.column("v")?.str()?.get(0).map(str::to_string);
        let theirs: Option<String> = duck.query_row(&sql, [], |row| row.get(0))?;
        assert_eq!(ours, theirs, "{expression}");
    }
    Ok(())
}

#[test]
fn constant_trim_predicates_match_column_evaluation() -> Result<(), Box<dyn std::error::Error>> {
    let duck = duckdb::Connection::open_in_memory()?;
    duck.execute_batch("CREATE TABLE trim_inputs (id INTEGER, s VARCHAR)")?;
    let mut engine = seaglass_sql::engine::create_engine();
    for whitespace in [" ", "\t", "\n", "\r"] {
        let text = format!("{whitespace}x{whitespace}");
        duck.execute("DELETE FROM trim_inputs", [])?;
        duck.execute("INSERT INTO trim_inputs VALUES (1, ?), (2, ?)", duckdb::params![text.as_str(), text.as_str()])?;
        engine.register_table("trim_inputs", &df!("id" => [1_i32, 2], "s" => [text.as_str(), text.as_str()])?)?;
        let literal = format!("'{text}'");
        for function in ["TRIM", "LTRIM", "RTRIM"] {
            for characters in ["", ", '\t'"] {
                for expected in ["x", text.as_str()] {
                    for input in ["s", literal.as_str()] {
                        let sql = format!(
                            "SELECT CAST(id AS VARCHAR) AS v FROM trim_inputs \
                             WHERE {function}({input}{characters}) = '{expected}' ORDER BY id",
                        );
                        let mut statement = duck.prepare(&sql)?;
                        let theirs: Vec<Option<String>> = statement.query_map([], |row| row.get(0))?
                            .collect::<std::result::Result<_, _>>()?;
                        let ours: Vec<Option<String>> = engine.execute_sql(&sql)?.column("v")?.str()?.iter()
                            .map(|value| value.map(String::from)).collect();
                        assert_eq!(ours, theirs, "input={text:?}, {sql:?}");
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn constant_trim_space_only_default_preserves_unicode_whitespace() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let selected = [Some("1"), Some("2")];
    for whitespace in ["\u{00a0}", "\u{2003}"] {
        let inner = format!("{whitespace}x{whitespace}");
        for function in ["TRIM", "LTRIM", "RTRIM"] {
            let text = match function {
                "LTRIM" => format!(" {inner}"),
                "RTRIM" => format!("{inner} "),
                _ => format!(" {inner} "),
            };
            engine.register_table("unicode_trim_inputs", &df!("id" => [1_i32, 2], "s" => [text.as_str(), text.as_str()])?)?;
            let literal = format!("'{text}'");
            for (expected, ids) in [(inner.as_str(), selected.as_slice()), ("x", &[][..])] {
                for input in ["s", literal.as_str()] {
                    let sql = format!(
                        "SELECT CAST(id AS VARCHAR) AS v FROM unicode_trim_inputs \
                         WHERE {function}({input}) = '{expected}' ORDER BY id",
                    );
                    let result = engine.execute_sql(&sql)?;
                    let ours: Vec<_> = result.column("v")?.str()?.iter().collect();
                    assert_eq!(ours.as_slice(), ids, "input={text:?}, {sql:?}");
                }
            }
        }
    }
    Ok(())
}
