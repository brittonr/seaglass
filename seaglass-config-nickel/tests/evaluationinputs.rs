#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

type TestResult = Result<(), Box<dyn std::error::Error>>;
const EXACT_CONTRACT: &str = "{ Exact = Number }";

fn assert_invalid_request(result: Result<serde_json::Value, seaglass_config_nickel::NickelError>) {
    assert!(
        matches!(
            result,
            Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
        ),
        "invalid evaluator arguments must be rejected: {result:?}"
    );
}

#[test]
fn blank_inline_source_returns_a_request_error() {
    for source in ["", " \t\r\n\u{2003}"] {
        assert_invalid_request(seaglass_config_nickel::evaluator::evaluate_str(source));
    }
}

#[test]
fn typed_configuration_rejects_blank_source_without_panicking() {
    assert_invalid_request(seaglass_config_nickel::evaluator::evaluate_theme_str(
        " \t\n",
    ));
}

#[test]
fn blank_named_contract_arguments_return_request_errors() {
    for (contract, type_name) in [(" \t\n", "Exact"), (EXACT_CONTRACT, " \t")] {
        assert_invalid_request(seaglass_config_nickel::evaluator::evaluate_with_contract(
            seaglass_config_nickel::evaluator::ContractSource {
                source: "40 + 2",
                contract,
                type_name,
            },
        ));
    }
}

#[test]
fn empty_file_paths_return_request_errors() {
    let path = std::path::Path::new("");
    assert!(matches!(
        seaglass_config_nickel::evaluator::evaluate_file::<serde_json::Value>(path),
        Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
    ));
    assert!(matches!(
        seaglass_config_nickel::evaluator::evaluate_theme_file::<serde_json::Value>(path),
        Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
    ));
    assert!(matches!(
        seaglass_config_nickel::evaluator::evaluate_file_with_contract::<serde_json::Value>(
            seaglass_config_nickel::evaluator::ContractFile {
                path,
                contract: EXACT_CONTRACT,
                type_name: "Exact",
            },
        ),
        Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
    ));
    assert!(matches!(
        seaglass_config_nickel::evaluator::evaluate_file_with_contract_and_paths::<serde_json::Value>(
            seaglass_config_nickel::evaluator::ContractFileWithPaths {
                path,
                contract: EXACT_CONTRACT,
                type_name: "Exact",
                import_paths: &[],
            }
        ),
        Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
    ));
}

#[test]
fn file_contract_argument_errors_precede_file_io() -> TestResult {
    let directory = tempfile::tempdir()?;
    let missing = directory.path().join("missing.ncl");
    assert!(!missing.exists(), "fixture path must not exist");
    for (contract, type_name) in [("", "Exact"), (EXACT_CONTRACT, "\n\t")] {
        let direct = seaglass_config_nickel::evaluator::evaluate_file_with_contract::<
            serde_json::Value,
        >(seaglass_config_nickel::evaluator::ContractFile {
            path: &missing,
            contract,
            type_name,
        });
        assert!(matches!(
            direct,
            Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
        ));
        let with_paths = seaglass_config_nickel::evaluator::evaluate_file_with_contract_and_paths::<
            serde_json::Value,
        >(seaglass_config_nickel::evaluator::ContractFileWithPaths {
            path: &missing,
            contract,
            type_name,
            import_paths: &[],
        });
        assert!(matches!(
            with_paths,
            Err(seaglass_config_nickel::NickelError::InvalidRequest(_))
        ));
    }
    Ok(())
}
