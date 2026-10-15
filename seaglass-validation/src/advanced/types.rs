//! Functional core: type definitions and error types for advanced validation.

#[derive(thiserror::Error, Debug)]
pub enum AdvancedValidationError {
    #[error("Rule compilation error: {0}")]
    RuleCompilation(String),

    #[error("Rule execution error: {0}")]
    RuleExecution(String),

    #[error("Data access error: {0}")]
    DataAccess(String),

    #[error("Statistical analysis error: {0}")]
    StatisticalAnalysis(String),

    #[error("Cross-pipeline validation error: {0}")]
    CrossPipelineValidation(String),

    #[error("Rule parsing error: {0}")]
    RuleParsing(String),

    #[error("Validation expression exceeds maximum nesting depth of {0}")]
    ExpressionDepthExceeded(u32),
}

/// Types of advanced validation rules
#[derive(
    Debug, Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord,
)]
pub enum RuleCategory {
    /// Custom user-defined logic rule
    Custom,
    /// Statistical data quality rule
    DataQuality,
    /// Cross-pipeline consistency rule
    CrossPipeline,
    /// Schema validation rule
    Schema,
    /// Business logic rule
    BusinessLogic,
}

/// Expression language for custom validation rules
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ValidationExpression {
    /// Column reference (e.g., "age", "price")
    Column(String),
    /// Literal value
    Literal(ValidationValue),
    /// Function call (e.g., count(), avg(), max())
    Function {
        name: String,
        args: Vec<ValidationExpression>,
    },
    /// Binary operation (e.g., >, <, =, AND, OR)
    BinaryOp {
        left: Box<ValidationExpression>,
        operator: String,
        right: Box<ValidationExpression>,
    },
    /// Unary operation (e.g., NOT, -)
    UnaryOp {
        operator: String,
        operand: Box<ValidationExpression>,
    },
    /// Conditional expression (IF-THEN-ELSE)
    Conditional {
        condition: Box<ValidationExpression>,
        if_true: Box<ValidationExpression>,
        if_false: Box<ValidationExpression>,
    },
}

/// Values that can be used in validation expressions
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ValidationValue {
    String(String),
    Integer(i64),
    Float(f64),
    Boolean(bool),
    Null,
}

/// When validation rules should be executed
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum ExecutionContext {
    /// Before pipeline execution starts
    PreExecution,
    /// After each node completes
    PostNode,
    /// After entire pipeline completes
    PostExecution,
    /// Whenever data changes (real-time)
    OnDataChange,
}
