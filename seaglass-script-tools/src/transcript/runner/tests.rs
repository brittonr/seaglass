#[test]
fn executes_successful_workflow() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass
pipeline.new customer-cleanup
input.csv customers data/customers.csv rows=3 schema=name:string
transform.add normalize Passthrough source=customers
run
assert.output-schema normalize name:string
assert.rows normalize 3
assert.provenance schema.fingerprint blake3:schema:fixture
```
"#,
    )?;

    assert!(run.passed);
    assert_eq!(run.stanzas.len(), 1);
    assert_eq!(run.stanzas[0].outcome, super::StanzaOutcome::Success);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "provenance matched: schema.fingerprint"));
    Ok(())
}

#[test]
fn records_expected_failure_and_continues() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass:error
pipeline.new bad-transform
transform.add bad MissingTransform
assert.error unsupported-transformation
```

```seaglass
pipeline.new recovered
input.csv customers data/customers.csv rows=2 schema=name:string
run
assert.rows customers 2
```
"#,
    )?;

    assert!(run.passed);
    assert_eq!(run.stanzas.len(), 2);
    assert_eq!(
        run.stanzas[0].outcome,
        super::StanzaOutcome::ExpectedFailure
    );
    assert_eq!(run.stanzas[1].outcome, super::StanzaOutcome::Success);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "error matched: unsupported-transformation"));
    Ok(())
}

#[test]
fn fails_wrong_expected_error_assertion() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass:error
pipeline.new bad-transform
transform.add bad MissingTransform
assert.error wrong-code
```
"#,
    )?;

    assert!(!run.passed);
    assert_eq!(run.stanzas[0].outcome, super::StanzaOutcome::Failure);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "assertion-failed for error"));
    Ok(())
}

#[test]
fn fails_wrong_expected_error_diagnostic() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass:error
pipeline.new bad-transform
transform.add bad MissingTransform
assert.error unsupported-transformation
assert.contains unrelated-diagnostic
```
"#,
    )?;

    assert!(!run.passed);
    assert_eq!(run.stanzas[0].outcome, super::StanzaOutcome::Failure);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "assertion-failed for contains"));
    Ok(())
}

#[test]
fn fails_unexpected_success_in_error_stanza() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass:error
pipeline.new should-have-failed
run
```
"#,
    )?;

    assert!(!run.passed);
    assert_eq!(
        run.stanzas[0].outcome,
        super::StanzaOutcome::UnexpectedSuccess
    );
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "expected structured failure but stanza succeeded"));
    Ok(())
}

#[test]
fn hides_success_output_cosmetically() -> super::Result<()> {
    let hidden_success = super::run_fixture(
        r#"```seaglass:hide
pipeline.new quiet
input.csv customers data/customers.csv rows=1 schema=name:string
run
assert.rows customers 1
```
"#,
    )?;
    let hidden_failure = super::run_fixture(
        r#"```seaglass:hide
pipeline.new noisy-failure
input.csv customers data/customers.csv rows=1 schema=name:string
assert.rows customers 2
```
"#,
    )?;

    assert!(hidden_success.passed);
    assert!(hidden_success.stanzas[0].events.is_empty());
    assert_eq!(hidden_success.stanzas[0].hidden_success_events, 4);
    assert!(!hidden_failure.passed);
    assert_eq!(
        hidden_failure.stanzas[0].outcome,
        super::StanzaOutcome::Failure
    );
    assert!(hidden_failure.stanzas[0]
        .events
        .iter()
        .any(|event| event.kind == super::EventKind::Error));
    Ok(())
}

#[test]
fn marks_bug_failures_visible_without_passing_gate() -> super::Result<()> {
    let run = super::run_fixture(
        r#"```seaglass:bug
pipeline.new known-bug
input.csv customers data/customers.csv rows=1 schema=name:string
assert.rows customers 2
```
"#,
    )?;

    assert!(!run.passed);
    assert_eq!(
        run.stanzas[0].outcome,
        super::StanzaOutcome::AcknowledgedBug
    );
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "assertion-failed for rows"));
    Ok(())
}

#[test]
fn carries_state_between_stanzas_deterministically() -> super::Result<()> {
    let markdown = r#"```seaglass
pipeline.new stateful
input.csv customers data/customers.csv rows=5 schema=name:string
```

```seaglass
transform.add normalize Passthrough source=customers
run
assert.rows normalize 5
```
"#;

    let first_run = super::run_fixture(markdown)?;
    let second_run = super::run_fixture(markdown)?;

    assert!(first_run.passed);
    assert_eq!(first_run, second_run);
    assert_eq!(first_run.stanzas[1].outcome, super::StanzaOutcome::Success);
    Ok(())
}

#[test]
fn user_facing_customer_cleanup_example_executes() -> super::Result<()> {
    let markdown =
        include_str!("../../../../docs/fixtures/executable-transcripts/customer-cleanup.md");
    let run = super::run_fixture(markdown)?;

    assert!(run.passed);
    assert_eq!(run.stanzas.len(), 1);
    assert_eq!(run.stanzas[0].outcome, super::StanzaOutcome::Success);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "provenance matched: pipeline.fingerprint"));
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "provenance matched: node.fingerprint"));
    Ok(())
}

#[test]
fn bug_report_fixture_executes_and_recovers() -> super::Result<()> {
    let markdown =
        include_str!("../../../fixtures/transcripts/unsupported-transform-bug-report.md");
    let run = super::run_fixture(markdown)?;

    assert!(run.passed);
    assert_eq!(run.stanzas.len(), 2);
    assert_eq!(
        run.stanzas[0].outcome,
        super::StanzaOutcome::ExpectedFailure
    );
    assert_eq!(run.stanzas[1].outcome, super::StanzaOutcome::Success);
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "error matched: unsupported-transformation"));
    assert!(run.stanzas[0]
        .events
        .iter()
        .any(|event| event.message == "diagnostic contained: transform.kind"));
    Ok(())
}
