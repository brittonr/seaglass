use super::*;

pub(super) fn boundary_self_test(repo_root: &std::path::Path) -> Result<Report> {
    required::validate(repo_root)?;
    validate_current_receipt(repo_root)?;
    println!("{BOUNDARY_SELF_TEST_MESSAGE}");
    Ok(Report {
        required_tests: required_tests().len(),
        nextest_invocations: 0,
    })
}

fn validate_current_receipt(repo_root: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!CURRENT_PROFILE_RECEIPT.is_empty());

    let receipt =
        std::fs::read_to_string(repo_root.join(CURRENT_PROFILE_RECEIPT)).map_err(|source| {
            Error::ReadFile {
                path: CURRENT_PROFILE_RECEIPT.to_string(),
                source,
            }
        })?;
    if receipt.contains(SUCCESS_MESSAGE) {
        Ok(())
    } else {
        Err(Error::MissingReceiptMarker {
            path: CURRENT_PROFILE_RECEIPT,
            marker: SUCCESS_MESSAGE,
        })
    }
}
