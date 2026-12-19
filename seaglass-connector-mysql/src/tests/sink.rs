// Sink tests: one planned write per request. Appends insert into the existing table inside one
// transaction; create_new and replace fill a staging table and publish it with a rename, because
// MySQL DDL commits implicitly.

fn sink_frame() -> polars::prelude::DataFrame {
    polars::prelude::df! {
        "id" => [1_i64, 2],
        "name" => ["ada", "grace"],
    }
    .expect("sink frame")
}

fn sink<C: MysqlClient>(provider: &MysqlIoProvider<C>, mode: &str) -> RegistryResult<SinkResponse> {
    provider.sink(&sink_request(mode, frame_payload(&mut sink_frame())))
}

#[test]
fn append_inserts_into_the_existing_table_in_one_transaction() {
    let provider = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id", "name"])],
        ..FakeMysqlClient::default()
    });
    let response = sink(&provider, MYSQL_WRITE_APPEND).expect("append");
    let writes = provider.client.writes.borrow();
    assert_eq!(writes.len(), 1, "one committed write");
    let write = &writes[0];
    assert_eq!(write.publish, MysqlPublish::Append);
    assert!(write.create_staging_sql.is_none(), "append never stages");
    assert!(write.publish_sql.is_none(), "append renames nothing");
    assert!(write.insert_sql.contains("INSERT INTO"));
    assert_eq!(write.rows.len(), 2);
    assert_eq!(response.receipt.mode, ExecutionMode::SinkWrite);
    assert!(!response.receipt.endpoint_ref.expect("endpoint ref").is_empty());
    assert_eq!(provider.client.calls.borrow().len(), 2, "describe then write");
}

#[test]
fn create_new_stages_and_renames_when_the_table_is_absent() {
    let provider = provider(FakeMysqlClient::default());
    sink(&provider, MYSQL_WRITE_CREATE_NEW).expect("create_new");
    let writes = provider.client.writes.borrow();
    let write = &writes[0];
    assert_eq!(write.publish, MysqlPublish::RenameStaging);
    assert!(write.create_staging_sql.as_deref().is_some_and(|sql| sql.contains("CREATE TABLE")));
    assert!(write.publish_sql.as_deref().is_some_and(|sql| sql.starts_with("RENAME TABLE")));
    assert!(write.drop_retired_sql.is_none());
}

#[test]
fn create_new_refuses_an_existing_table() {
    let provider = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id", "name"])],
        ..FakeMysqlClient::default()
    });
    let reason = denied_reason(sink(&provider, MYSQL_WRITE_CREATE_NEW));
    assert!(reason.contains("create_new"), "unexpected diagnostic: {reason}");
    assert!(provider.client.writes.borrow().is_empty(), "nothing may be written");
}

#[test]
fn replace_swaps_a_staged_table_and_drops_the_retired_one() {
    let provider = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id", "name"])],
        ..FakeMysqlClient::default()
    });
    sink(&provider, MYSQL_WRITE_REPLACE).expect("replace");
    let writes = provider.client.writes.borrow();
    let write = &writes[0];
    assert_eq!(write.publish, MysqlPublish::SwapStaging);
    assert!(write.drop_retired_sql.as_deref().is_some_and(|sql| sql.starts_with("DROP TABLE")));
}

#[test]
fn append_requires_an_existing_table_with_the_payload_columns() {
    let absent = provider(FakeMysqlClient::default());
    let reason = failed_reason(sink(&absent, MYSQL_WRITE_APPEND));
    assert!(reason.contains("existing table"), "unexpected diagnostic: {reason}");

    let mismatched = provider(FakeMysqlClient {
        tables: vec![table_facts(TEST_TABLE, "InnoDB", &["id", "label"])],
        ..FakeMysqlClient::default()
    });
    let reason = denied_reason(sink(&mismatched, MYSQL_WRITE_APPEND));
    assert!(reason.contains("column"), "unexpected diagnostic: {reason}");
}

#[test]
fn writes_refuse_a_non_transactional_destination_table() {
    for mode in [MYSQL_WRITE_APPEND, MYSQL_WRITE_REPLACE] {
        let provider = provider(FakeMysqlClient {
            tables: vec![table_facts(TEST_TABLE, "MyISAM", &["id", "name"])],
            ..FakeMysqlClient::default()
        });
        let reason = denied_reason(sink(&provider, mode));
        assert!(
            reason.contains("MyISAM") || reason.contains("transaction"),
            "{mode} must refuse MyISAM: {reason}"
        );
        assert!(provider.client.writes.borrow().is_empty());
    }
}

#[test]
fn a_short_commit_count_is_a_failure_not_a_success_receipt() {
    struct ShortClient;
    impl MysqlClient for ShortClient {
        fn describe_table(
            &self,
            _target: &MysqlRequestTarget<'_>,
            _table: &str,
        ) -> RegistryResult<Option<MysqlTableFacts>> {
            Ok(None)
        }
        fn read(
            &self,
            _target: &MysqlRequestTarget<'_>,
            _statement: &MysqlReadStatement,
        ) -> RegistryResult<MysqlResultSet> {
            Err(local_endpoint_failed("fake mysql", "no reads"))
        }
        fn write(
            &self,
            _target: &MysqlRequestTarget<'_>,
            _plan: MysqlWritePlan,
        ) -> RegistryResult<u64> {
            Ok(1)
        }
    }
    let provider = MysqlIoProvider::new(ShortClient, test_policy(), default_limits(), all_capabilities());
    let reason = failed_reason(sink(&provider, MYSQL_WRITE_CREATE_NEW));
    assert!(reason.contains("committed rows"), "unexpected diagnostic: {reason}");
}
