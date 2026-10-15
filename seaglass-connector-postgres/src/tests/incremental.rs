#[test]
fn postgres_provider_reads_cursor_and_bookmark_incremental_modes() -> Result<(), String> {
    let provider = postgres_provider();
    let mut cursor_params = postgres_cursor_params(POSTGRES_INCREMENTAL_CURSOR);
    cursor_params.insert(
        POSTGRES_CURSOR_START_PARAM.to_string(),
        AbiValue::String("2026-05-12T00:00:00Z".to_string()),
    );
    cursor_params.insert(
        POSTGRES_CURSOR_END_PARAM.to_string(),
        AbiValue::String("2026-05-12T01:00:00Z".to_string()),
    );
    let cursor_source = provider
        .source(&postgres_source_request(
            cursor_params,
            postgres_capabilities(ProviderCapability::SourceRead),
        ))
        .map_err(|error| error.to_string())?;
    assert!(cursor_source.receipt.transaction_ref.is_some());

    let mut bookmark_params = postgres_cursor_params(POSTGRES_INCREMENTAL_BOOKMARK);
    bookmark_params.insert(
        POSTGRES_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("pg-bookmark:people:2026-05-12T00:00:00Z".to_string()),
    );
    let bookmark_source = provider
        .source(&postgres_source_request(
            bookmark_params,
            postgres_capabilities(ProviderCapability::SourceRead),
        ))
        .map_err(|error| error.to_string())?;
    assert!(bookmark_source.receipt.idempotency_key.is_some());
    let receipt =
        serde_json::to_string(&bookmark_source.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("pg-bookmark:people"));
    Ok(())
}

#[test]
fn postgres_provider_rejects_incremental_and_schema_policy_violations_before_effects() {
    let provider = postgres_provider();
    let mut denied_cursor = postgres_cursor_params(POSTGRES_INCREMENTAL_CURSOR);
    denied_cursor.insert(
        POSTGRES_CURSOR_COLUMN_PARAM.to_string(),
        AbiValue::String("email".to_string()),
    );
    denied_cursor.insert(
        POSTGRES_CURSOR_START_PARAM.to_string(),
        AbiValue::String("2026-05-12T00:00:00Z".to_string()),
    );
    denied_cursor.insert(
        POSTGRES_CURSOR_END_PARAM.to_string(),
        AbiValue::String("2026-05-12T01:00:00Z".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                denied_cursor,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut denied_bookmark = postgres_cursor_params(POSTGRES_INCREMENTAL_BOOKMARK);
    denied_bookmark.insert(
        POSTGRES_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("pg-bookmark:unknown".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                denied_bookmark,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut denied_schema = postgres_params();
    denied_schema.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("payments".to_string()),
    );
    assert!(
        provider
            .discover_schema(
                &denied_schema,
                &postgres_capabilities(ProviderCapability::SourceRead),
            )
            .is_err()
    );
    assert!(provider.client.reads.lock().expect("read lock").is_empty());
}

#[test]
fn postgres_provider_rejects_cursor_pagination_boundary_violations_before_effects() {
    let provider = postgres_provider();
    let mut oversized_page = postgres_cursor_params(POSTGRES_INCREMENTAL_CURSOR);
    oversized_page.insert(
        POSTGRES_CURSOR_PAGE_SIZE_PARAM.to_string(),
        AbiValue::I64(10_000),
    );
    oversized_page.insert(
        POSTGRES_CURSOR_START_PARAM.to_string(),
        AbiValue::String("2026-05-12T00:00:00Z".to_string()),
    );
    oversized_page.insert(
        POSTGRES_CURSOR_END_PARAM.to_string(),
        AbiValue::String("2026-05-12T01:00:00Z".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                oversized_page,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut ambiguous_order = postgres_cursor_params(POSTGRES_INCREMENTAL_CURSOR);
    ambiguous_order.insert(
        POSTGRES_CURSOR_ORDER_PARAM.to_string(),
        AbiValue::String("random".to_string()),
    );
    ambiguous_order.insert(
        POSTGRES_CURSOR_START_PARAM.to_string(),
        AbiValue::String("2026-05-12T00:00:00Z".to_string()),
    );
    ambiguous_order.insert(
        POSTGRES_CURSOR_END_PARAM.to_string(),
        AbiValue::String("2026-05-12T01:00:00Z".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                ambiguous_order,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut foreign_bookmark = postgres_cursor_params(POSTGRES_INCREMENTAL_BOOKMARK);
    foreign_bookmark.insert(
        POSTGRES_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("pg-bookmark:foreign-page".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                foreign_bookmark,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    assert!(provider.client.reads.lock().expect("read lock").is_empty());
}

#[test]
fn postgres_provider_rejects_cdc_query_and_secret_bookmark_before_effects() {
    let provider = postgres_provider();
    let mut cdc_query = postgres_params();
    cdc_query.insert(
        POSTGRES_QUERY_PARAM.to_string(),
        AbiValue::String(
            "SELECT * FROM pg_logical_slot_get_changes('slot', NULL, NULL)".to_string(),
        ),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                cdc_query,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut raw_secret = postgres_cursor_params(POSTGRES_INCREMENTAL_BOOKMARK);
    raw_secret.insert(
        POSTGRES_BOOKMARK_REF_PARAM.to_string(),
        AbiValue::String("pg-bookmark:password=raw".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                raw_secret,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );
    assert!(provider.client.reads.lock().expect("read lock").is_empty());
}
