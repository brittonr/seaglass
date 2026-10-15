mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const TIMESTAMP: &str = "2026-08-25T00:00:00Z";
    const DESTINATION: &str = "report.txt";
    const FAILURE_REASON: &str = "injected failure";
    const CSV_HEADER_TEXT: &str =
        "node_id,node_name,column,row,original_row,value,condition,message\n";

    #[test]
    fn formatters_preserve_kv_and_csv_report_facts() {
        let mut report = seaglass_types::pipeline::ValidationReport::new();
        report.add_error("bad value".to_string());

        let kv = format_kv_report(&report, TIMESTAMP);
        let csv = format_csv_report(&report).expect("CSV payload must format");
        let kv_text = std::str::from_utf8(kv.as_bytes()).expect("KV payload must be UTF-8");
        let csv_text = std::str::from_utf8(csv.as_bytes()).expect("CSV payload must be UTF-8");

        assert!(kv_text.contains(TIMESTAMP));
        assert!(kv_text.contains("bad value"));
        assert!(csv_text
            .starts_with("node_id,node_name,column,row,original_row,value,condition,message\n"));
        assert!(csv_text.contains("unknown,unknown,unknown,,,N/A,unknown,bad value"));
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
        assert_eq!(records[0].get(0), Some(""));
        assert_eq!(
            records[0].get(7),
            Some("Validation 'age' failed at row 3 (column: age): expected 0..150, got -5")
        );
        assert_eq!(
            records[1].get(7),
            Some("Validation 'age' failed at row 4 (column: age): expected 0..150, got 200")
        );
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
