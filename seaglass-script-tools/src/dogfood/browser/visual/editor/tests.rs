use super::*;

#[test]
fn propagates_child_status_when_available() {
    let error = Error::NextestFailed {
        source: crate::command::Error::Failed {
            program: "cargo".to_string(),
            status: Some(101),
            stdout: String::new(),
            stderr: String::new(),
        },
    };

    assert_eq!(
        exit_code_for_error(&error),
        std::process::ExitCode::from(101)
    );
}
