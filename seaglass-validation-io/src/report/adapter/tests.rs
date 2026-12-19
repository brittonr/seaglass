mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const TIMESTAMP: &str = "2026-08-25T00:00:00Z";
    const DESTINATION: &str = "report.txt";
    const FAILURE_REASON: &str = "injected failure";
    const CSV_HEADER_TEXT: &str =
        "node_id,node_name,column,row,original_row,value,condition,message,rule\n";

    #[test]
    fn warning_rows_carry_the_row_and_column_the_text_names() {
        let warning = seaglass_types::pipeline::validation_report::format_failed_row_warning(
            "age_nonnegative",
            3,
            "age",
            "Age cannot be negative",
        );
        assert_eq!(
            warning_row(&warning),
            [
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed("age"),
                Cow::Owned("3".to_string()),
                Cow::Owned("3".to_string()),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed("Age cannot be negative"),
                Cow::Borrowed("age_nonnegative"),
            ]
        );

        // Text that is not a failed-row warning stays message-only.
        assert_eq!(
            warning_row("plain warning"),
            [
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed("plain warning"),
                Cow::Borrowed(""),
            ]
        );
    }

    #[test]
    fn aggregate_warning_rows_carry_the_rule_name() {
        let warning = "Validation 'unique_id': dup id (id: 1)";
        assert_eq!(
            warning_row(warning),
            [
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed("Validation 'unique_id': dup id (id: 1)"),
                Cow::Borrowed("unique_id"),
            ]
        );
        let mut report = seaglass_types::pipeline::ValidationReport::new();
        report.add_warning(warning.to_string());
        let kv = format_kv_report(&report, TIMESTAMP);
        let kv_text = std::str::from_utf8(kv.as_bytes()).expect("KV payload must be UTF-8");
        assert!(
            kv_text.contains("type=\"warning\" rule=\"unique_id\""),
            "{kv_text}"
        );
    }

    #[test]
    fn formatters_preserve_kv_and_csv_report_facts() {
        let mut report = seaglass_types::pipeline::ValidationReport::new();
        report.add_error("bad value".to_string());

        let kv = format_kv_report(&report, TIMESTAMP);
        let csv = format_csv_report(&report).expect("CSV payload must format");
        assert_eq!(kv.csv_formula_policy(), None);
        assert_eq!(
            csv.csv_formula_policy(),
            Some(seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape)
        );
        let kv_text = std::str::from_utf8(kv.as_bytes()).expect("KV payload must be UTF-8");
        let csv_text = std::str::from_utf8(csv.as_bytes()).expect("CSV payload must be UTF-8");

        assert!(kv_text.contains(TIMESTAMP));
        assert!(kv_text.contains("bad value"));
        assert!(
            csv_text
                .starts_with(
                    "node_id,node_name,column,row,original_row,value,condition,message,rule\n"
                )
        );
        assert!(csv_text.contains("unknown,unknown,unknown,,,N/A,unknown,bad value"));
        // A record without a value or row position keeps a sentinel in each format: the CSV
        // leaves the row cells empty and writes `N/A`, the key-value form writes `null`.
        assert!(kv_text.contains("row=null original_row=null value=\"null\""), "{kv_text}");
    }

    #[test]
    fn csv_export_preserves_advisory_findings_as_parseable_rows() {
        let mut report = seaglass_types::pipeline::ValidationReport::new();
        report.add_warning(
            "Validation 'age' failed at row 3 (column: age): expected 0..150, got -5".into(),
        );
        report.add_warning(
            "Validation 'age' failed at row 4 (column: age): expected 0..150, got 200".into(),
        );

        let payload = format_csv_report(&report).expect("warning CSV must format");
        let mut rows = csv::Reader::from_reader(payload.as_bytes());
        let records: Vec<_> = rows
            .records()
            .collect::<Result<_, _>>()
            .expect("warning CSV must parse");
        assert_eq!(records.len(), 2);
        // The row and column the warning text names reach their own columns, and the message
        // loses the location prefix, so a warning row means the same thing as an error row.
        assert_eq!(records[0].get(0), Some(""));
        assert_eq!(records[0].get(2), Some("age"));
        assert_eq!(records[0].get(3), Some("3"));
        assert_eq!(records[0].get(4), Some("3"));
        assert_eq!(records[0].get(7), Some("expected 0..150, got -5"));
        assert_eq!(records[0].get(8), Some("age"));
        assert_eq!(records[1].get(3), Some("4"));
        assert_eq!(records[1].get(7), Some("expected 0..150, got 200"));
        assert_eq!(records[1].get(8), Some("age"));
    }

    #[test]
    fn csv_report_neutralizes_formula_fields_before_encoding() {
        use seaglass_types::pipeline::validation_error::ValidationErrorRecord;

        let mut report = seaglass_types::pipeline::ValidationReport::new();
        report.add_error_record(ValidationErrorRecord::RowLevel {
            node_id: "node".into(),
            node_name: "=SUM(1,2)".into(),
            column: "benign".into(),
            row: Some(4),
            original_row: Some(8),
            value: Some("\t+lookup".into()),
            condition: "not empty".into(),
            message: "\r@command".into(),
            color: None,
            tags: Vec::new(),
        });
        report.add_warning("-warning".into());

        let payload = format_csv_report(&report).expect("format report");
        let records: Vec<_> = csv::Reader::from_reader(payload.as_bytes())
            .records()
            .collect::<Result<_, _>>()
            .expect("decode report");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].get(1), Some("'=SUM(1,2)"));
        assert_eq!(records[0].get(2), Some("benign"));
        assert_eq!(records[0].get(3), Some("4"));
        assert_eq!(records[0].get(4), Some("8"));
        assert_eq!(records[0].get(5), Some("'\t+lookup"));
        assert_eq!(records[0].get(7), Some("'\r@command"));
        assert_eq!(records[1].get(7), Some("'-warning"));
    }

    #[test]
    fn empty_csv_report_does_not_invent_issue_rows() {
        let payload = format_csv_report(&seaglass_types::pipeline::ValidationReport::new())
            .expect("empty CSV payload must format");
        let text = std::str::from_utf8(payload.as_bytes()).expect("CSV payload must be UTF-8");

        assert_eq!(text, CSV_HEADER_TEXT);
    }

    #[test]
    fn successful_publication_reaches_observed_commit() {
        let state = Rc::new(RefCell::new(FakeState::default()));
        let mut port = FakePort::new(Rc::clone(&state), None);
        let payload = format_kv_report(
            &seaglass_types::pipeline::ValidationReport::new(),
            TIMESTAMP,
        );

        publish_report_with_port(
            &mut port,
            ReportPublicationRequest {
                destination: std::path::Path::new(DESTINATION),
                payload: &payload,
            },
        )
        .expect("all publication stages must pass");

        assert!(state.borrow().committed);
    }

    #[test]
    fn each_failed_stage_denies_success_claim() {
        for stage in [
            ReportPublicationStage::Create,
            ReportPublicationStage::Write,
            ReportPublicationStage::Flush,
            ReportPublicationStage::Commit,
        ] {
            let state = Rc::new(RefCell::new(FakeState::default()));
            let mut port = FakePort::new(Rc::clone(&state), Some(stage));
            let payload = format_kv_report(
                &seaglass_types::pipeline::ValidationReport::new(),
                TIMESTAMP,
            );

            let error = publish_report_with_port(
                &mut port,
                ReportPublicationRequest {
                    destination: std::path::Path::new(DESTINATION),
                    payload: &payload,
                },
            )
            .expect_err("the injected publication stage must fail");

            assert_eq!(error.stage, stage);
            assert_eq!(error.reason, FAILURE_REASON);
            assert!(!state.borrow().committed);
        }
    }

    #[derive(Default)]
    struct FakeState {
        committed: bool,
    }

    struct FakePort {
        state: Rc<RefCell<FakeState>>,
        fail_stage: Option<ReportPublicationStage>,
    }

    impl FakePort {
        fn new(state: Rc<RefCell<FakeState>>, fail_stage: Option<ReportPublicationStage>) -> Self {
            Self { state, fail_stage }
        }
    }

    impl ReportPublicationPort for FakePort {
        type Handle = FakeHandle;

        fn create_report(
            &mut self,
            _destination: &std::path::Path,
        ) -> Result<Self::Handle, String> {
            fail_if(self.fail_stage, ReportPublicationStage::Create)?;
            Ok(FakeHandle {
                state: Rc::clone(&self.state),
                fail_stage: self.fail_stage,
            })
        }
    }

    struct FakeHandle {
        state: Rc<RefCell<FakeState>>,
        fail_stage: Option<ReportPublicationStage>,
    }

    impl ReportPublicationHandle for FakeHandle {
        fn write_payload(&mut self, _bytes: &[u8]) -> Result<(), String> {
            fail_if(self.fail_stage, ReportPublicationStage::Write)
        }

        fn flush_payload(&mut self) -> Result<(), String> {
            fail_if(self.fail_stage, ReportPublicationStage::Flush)
        }

        fn commit_payload(&mut self) -> Result<(), String> {
            fail_if(self.fail_stage, ReportPublicationStage::Commit)?;
            self.state.borrow_mut().committed = true;
            Ok(())
        }
    }

    fn fail_if(
        configured: Option<ReportPublicationStage>,
        current: ReportPublicationStage,
    ) -> Result<(), String> {
        if configured == Some(current) {
            return Err(FAILURE_REASON.to_string());
        }
        Ok(())
    }
}
