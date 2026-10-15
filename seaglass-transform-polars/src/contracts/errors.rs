fn missing(parameter: &str) -> DataParamContractError {
    DataParamContractError::MissingParameter {
        parameter: parameter.to_string(),
    }
}

fn invalid(parameter: &str, reason: String) -> DataParamContractError {
    DataParamContractError::InvalidParameter {
        parameter: parameter.to_string(),
        reason,
    }
}
