pub struct NumericExample<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub param_name: &'a str,
    pub param_value: &'a str,
    pub description: &'a str,
}

pub struct SimpleNumericExample<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub description: &'a str,
}

/// Helper function to create a numeric example with a single parameter
pub fn create_numeric_example(request: NumericExample<'_>) -> Example {
    let mut param_map = HashMap::new();
    param_map.insert(
        request.param_name.to_string(),
        request.param_value.to_string(),
    );

    Example {
        input: request.input.to_string(),
        params: param_map,
        output: request.output.to_string(),
        description: Some(request.description.to_string()),
    }
}

/// Helper function to create a simple example without parameters
pub fn create_simple_numeric_example(request: SimpleNumericExample<'_>) -> Example {
    Example {
        input: request.input.to_string(),
        params: HashMap::new(),
        output: request.output.to_string(),
        description: Some(request.description.to_string()),
    }
}
