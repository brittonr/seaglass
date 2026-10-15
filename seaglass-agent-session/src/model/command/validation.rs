/// Validation payload for agent edit commands.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentValidationSpec {
    pub name: String,
    pub expression: Option<String>,
    pub message: String,
    pub enabled: bool,
}

impl AgentValidationSpec {
    /// Validate validation payload fields.
    pub fn validate(&self) -> AgentResult<()> {
        require_non_empty(RequiredText {
            path: "validation.name",
            value: &self.name,
        })?;
        require_non_empty(RequiredText {
            path: "validation.message",
            value: &self.message,
        })?;
        if let Some(expression) = &self.expression {
            require_non_empty(RequiredText {
                path: "validation.expression",
                value: expression,
            })?;
        }
        Ok(())
    }
}
