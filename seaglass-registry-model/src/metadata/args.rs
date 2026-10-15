/// Arguments passed to transformation execution.
pub struct TransformationArgs {
    pub column: std::string::String,
    pub params: std::collections::HashMap<std::string::String, std::string::String>,
    pub where_clause: Option<std::string::String>,
}
