#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_cursor_bounds_are_cast_to_supported_column_types() -> Result<(), String> {
    let accepted = [
        (postgres::types::Type::INT4, "integer"),
        (postgres::types::Type::INT8, "bigint"),
        (postgres::types::Type::NUMERIC, "numeric"),
        (postgres::types::Type::TIMESTAMPTZ, "timestamptz"),
        (postgres::types::Type::DATE, "date"),
    ];
    for (column_type, expected) in accepted {
        assert_eq!(
            postgres_cursor_bound_type(&column_type).map_err(|error| error.to_string())?,
            expected
        );
    }
    for refused in [
        postgres::types::Type::FLOAT8,
        postgres::types::Type::BOOL,
        postgres::types::Type::JSONB,
        postgres::types::Type::BYTEA,
    ] {
        let error = postgres_cursor_bound_type(&refused)
            .expect_err("cursor types without a supported bound comparison must be refused");
        assert!(matches!(
            &error,
            TransformRegistryError::LocalEndpointDenied { .. }
        ));
        assert!(error.to_string().contains("not supported"));
    }
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_cursor_window_sql_compares_in_column_type_and_probes_one_extra_row()
-> Result<(), String> {
    let source = PostgresCursorSource {
        base_sql: "SELECT * FROM \"public\".\"events\"",
        cursor_ident: "\"seq\"",
    };
    let sql = postgres_cursor_window_sql(&PostgresCursorWindowSql {
        source,
        bound_type: "bigint",
        row_window: 50,
    })
    .map_err(|error| error.to_string())?;
    assert!(sql.contains("\"seq\" >= $1::text::bigint AND \"seq\" < $2::text::bigint"));
    assert!(sql.contains("LIMIT 51)"));
    assert!(!sql.contains("\"seq\"::text"));
    assert!(sql.starts_with("SELECT count(*)::bigint FROM (SELECT 1 FROM (SELECT * FROM"));
    assert_eq!(
        postgres_cursor_describe_sql(&source),
        "SELECT \"seq\" FROM (SELECT * FROM \"public\".\"events\") AS seaglass_source"
    );
    assert!(
        postgres_cursor_window_sql(&PostgresCursorWindowSql {
            source,
            bound_type: "bigint",
            row_window: u64::MAX,
        })
        .is_err()
    );
    Ok(())
}

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_cursor_window_refuses_truncated_windows() -> Result<(), String> {
    assert_eq!(
        postgres_cursor_window_row_count(0, 3).map_err(|error| error.to_string())?,
        0
    );
    assert_eq!(
        postgres_cursor_window_row_count(3, 3).map_err(|error| error.to_string())?,
        3
    );
    let truncated = postgres_cursor_window_row_count(4, 3)
        .expect_err("a window with rows past the row window must be refused");
    assert!(matches!(
        &truncated,
        TransformRegistryError::LocalEndpointDenied { .. }
    ));
    assert!(truncated.to_string().contains("narrow the window"));
    assert!(matches!(
        postgres_cursor_window_row_count(-1, 3),
        Err(TransformRegistryError::LocalEndpointFailed { .. })
    ));
    Ok(())
}
