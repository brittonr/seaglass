const AMOUNT_FIELD: &str = "amount";
const FIRST_INDEX: usize = 0;
const STATUS_FIELD: &str = "status";
const VALID_SUMMARY: &str = "valid-summary.json";

struct OutputFixture {
    file_name: &'static str,
    content: &'static str,
}

#[test]
fn parses_csv_rows() {
    let rows = super::validation::csv::parse("amount,status,event_date\n10,new,2024-01-01\n")
        .expect("rows");

    assert_eq!(
        super::validation::csv::field(&rows[FIRST_INDEX], AMOUNT_FIELD).expect("amount"),
        "10"
    );
    assert_eq!(
        super::validation::csv::field(&rows[FIRST_INDEX], STATUS_FIELD).expect("status"),
        "new"
    );
}

#[test]
fn rejects_csv_width_mismatch() {
    let error = super::validation::csv::parse("a,b\n1\n").expect_err("mismatch");

    assert!(error.to_string().contains("CSV width mismatch"));
}

#[test]
fn validates_expected_output_shapes() {
    let temp = tempfile::tempdir().expect("tempdir");
    assert!(temp.path().components().next().is_some());
    assert!(temp.path().exists());

    write_valid_summary(temp.path());
    write_output_fixture(
        temp.path(),
        OutputFixture {
            file_name: super::VALID_A_CSV_NAME,
            content: "amount,status,event_date\n10,new,2024-01-01\n12,paid,2024-01-03\n10,new,2024-01-02\n11,paid,2024-01-01\n10,new,2024-01-03\n12,paid,2024-01-02\n11,new,2024-01-01\n12,paid,2024-01-03\n",
        },
    );
    write_output_fixture(
        temp.path(),
        OutputFixture {
            file_name: super::EDGE_CSV_NAME,
            content: "amount,status,event_date\n10,new,2024-01-01\n12,paid,2024-01-03\n10,new,2024-01-02\n12,paid,2024-01-03\n",
        },
    );
    write_output_fixture(
        temp.path(),
        OutputFixture {
            file_name: super::INVALID_CSV_NAME,
            content: "amount,status,event_date\n9,invalid_status_0,not-a-date\n13,invalid_status_1,not-a-date\n9,invalid_status_2,not-a-date\n13,invalid_status_3,not-a-date\n",
        },
    );

    super::validation::validate_outputs(temp.path()).expect("valid outputs");
}

fn write_valid_summary(root: &std::path::Path) {
    super::files::write_file(
        &root.join(VALID_SUMMARY),
        &format!(
            "{}\n",
            serde_json::json!({
                "dataset": "orders",
                "rows": super::VALID_ROW_TOTAL,
                "seed": super::SEED_DETERMINISTIC,
                "mode": "valid",
                "input": root.join(super::SCHEMA_FILE_NAME).display().to_string(),
                "output_format": "csv",
                "columns": ["amount", "status", "event_date"],
                "warnings": []
            })
        ),
    )
    .expect("summary");
}

fn write_output_fixture(root: &std::path::Path, fixture: OutputFixture) {
    super::files::write_file(&root.join(fixture.file_name), fixture.content)
        .expect("output fixture");
}
