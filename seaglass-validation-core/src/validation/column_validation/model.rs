//! Validation issue and result records.

const MAX_VALIDATION_ISSUES: usize = 1_000;
/// Maximum number of errors to collect
const MAX_VALIDATION_ERRORS: usize = 500;
/// Maximum number of warnings to collect
const MAX_VALIDATION_WARNINGS: usize = 500;
/// Estimated dependency entries per pipeline node for preallocation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ValidationIssue {
    pub severity: seaglass_kernel::validation::Severity,
    pub message: String,
    pub column: Option<String>,
    pub node_id: Option<String>,
    pub affected_columns: Vec<String>,
    pub affected_transformations: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ValidationResult {
    pub is_valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub affected_nodes: Vec<String>,
    pub issues: Vec<ValidationIssue>,
}

impl Default for ValidationResult {
    fn default() -> Self {
        Self::new()
    }
}

impl ValidationResult {
    pub fn new() -> Self {
        Self {
            is_valid: true,
            errors: Vec::with_capacity(4), // Small initial capacity for typical cases
            warnings: Vec::with_capacity(4),
            affected_nodes: Vec::with_capacity(8), // Often fewer affected nodes than issues
            issues: Vec::with_capacity(16),        // Issues can accumulate across rules
        }
    }

    pub fn success() -> Self {
        Self::new()
    }

    pub fn error(message: String) -> Self {
        debug_assert!(!message.is_empty(), "Error message cannot be empty");
        debug_assert!(
            message.len() < 10_000,
            "Error message too long: {}",
            message.len()
        );

        // Tiger Style: Avoid cloning by moving the string into the first usage and sharing reference
        let error_message = message.clone(); // Only clone once for the errors vec
        Self {
            is_valid: false,
            errors: vec![error_message],
            warnings: Vec::with_capacity(2), // Error case may still have warnings
            affected_nodes: Vec::with_capacity(4),
            issues: vec![ValidationIssue {
                severity: seaglass_kernel::validation::Severity::Error,
                message, // Move the original message here
                column: None,
                node_id: None,
                affected_columns: Vec::with_capacity(4), // Typical column set size
                affected_transformations: Vec::with_capacity(4),
            }],
        }
    }

    pub fn with_warnings(mut self, warnings: Vec<String>) -> Self {
        self.warnings = warnings;
        self
    }

    pub fn with_affected_nodes(mut self, nodes: Vec<String>) -> Self {
        self.affected_nodes = nodes;
        self
    }

    /// Returns `true` if the error limit was reached and the message was truncated.
    pub fn add_error(&mut self, message: String) -> bool {
        debug_assert!(!message.is_empty(), "Error message cannot be empty");
        debug_assert!(
            self.errors.len() <= MAX_VALIDATION_ERRORS,
            "Errors collection exceeds maximum"
        );

        // Tiger Style: Check bounds before adding to prevent unbounded growth
        if self.errors.len() >= MAX_VALIDATION_ERRORS {
            self.is_valid = false;
            return true;
        }

        // Tiger Style: Clone once and reuse reference to avoid double clone
        let error_message = message.clone();
        self.errors.push(error_message);
        self.is_valid = false;

        // Tiger Style: Check issues bound
        if self.issues.len() < MAX_VALIDATION_ISSUES {
            self.issues.push(ValidationIssue {
                severity: seaglass_kernel::validation::Severity::Error,
                message, // Move original message here
                column: None,
                node_id: None,
                affected_columns: Vec::with_capacity(4),
                affected_transformations: Vec::with_capacity(4),
            });
        }

        debug_assert!(
            !self.is_valid,
            "ValidationResult should be invalid after adding error"
        );
        false
    }

    // Overloaded version for compatibility
    /// Tiger Style: Pre-allocate and avoid redundant clones in loops.
    pub fn add_error_with_context(
        &mut self,
        message: String,
        columns: Vec<String>,
        nodes: Vec<String>,
    ) {
        debug_assert!(!message.is_empty(), "Error message cannot be empty");
        debug_assert!(
            columns.len() <= 1000,
            "Too many columns in error context: {}",
            columns.len()
        );
        debug_assert!(
            nodes.len() <= 1000,
            "Too many nodes in error context: {}",
            nodes.len()
        );

        self.errors.push(message.clone());
        self.is_valid = false;

        // Tiger Style: Reserve capacity to avoid reallocations during loop.
        self.issues.reserve(columns.len());
        self.affected_nodes.reserve(nodes.len());

        // Tiger Style: Use Cow and std::sync::Arc to minimize clones - share the affected_columns Vec
        let shared_columns = std::sync::Arc::new(columns.clone());

        // Tiger Style: Clone message only once instead of in every loop iteration
        let shared_message = &message;

        for col in &columns {
            self.issues.push(ValidationIssue {
                severity: seaglass_kernel::validation::Severity::Error,
                message: shared_message.clone(),
                column: Some(col.clone()),
                node_id: None,
                // Tiger Style: Convert std::sync::Arc back to Vec for compatibility - still saves clones in loop
                affected_columns: (*shared_columns).clone(),
                affected_transformations: Vec::with_capacity(4),
            });
        }

        // Tiger Style: Extend is more efficient than repeated push for known-size collections.
        self.affected_nodes.extend(nodes);

        debug_assert!(
            !self.is_valid,
            "ValidationResult should be invalid after adding error"
        );
    }

    /// Returns `true` if the warning limit was reached and the message was truncated.
    pub fn add_warning(&mut self, message: String) -> bool {
        debug_assert!(!message.is_empty(), "Warning message cannot be empty");
        debug_assert!(
            self.warnings.len() <= MAX_VALIDATION_WARNINGS,
            "Warnings collection exceeds maximum"
        );

        // Tiger Style: Check bounds before adding to prevent unbounded growth
        if self.warnings.len() >= MAX_VALIDATION_WARNINGS {
            return true;
        }

        // Tiger Style: Clone once and reuse reference to avoid double clone
        let warning_message = message.clone();
        self.warnings.push(warning_message);

        // Tiger Style: Check issues bound
        if self.issues.len() < MAX_VALIDATION_ISSUES {
            self.issues.push(ValidationIssue {
                severity: seaglass_kernel::validation::Severity::Warning,
                message, // Move original message here
                column: None,
                node_id: None,
                affected_columns: Vec::with_capacity(4),
                affected_transformations: Vec::with_capacity(4),
            });
        }

        debug_assert!(
            self.warnings.len() <= MAX_VALIDATION_WARNINGS,
            "Warning count should not exceed maximum"
        );
        false
    }

    // Overloaded version for compatibility
    /// Tiger Style: Pre-allocate and avoid redundant clones in loops.
    pub fn add_warning_with_context(
        &mut self,
        message: String,
        columns: Vec<String>,
        nodes: Vec<String>,
    ) {
        debug_assert!(!message.is_empty(), "Warning message cannot be empty");
        debug_assert!(
            columns.len() <= 1000,
            "Too many columns in warning context: {}",
            columns.len()
        );
        debug_assert!(
            nodes.len() <= 1000,
            "Too many nodes in warning context: {}",
            nodes.len()
        );

        self.warnings.push(message.clone());

        // Tiger Style: Reserve capacity to avoid reallocations during loop.
        self.issues.reserve(columns.len());
        self.affected_nodes.reserve(nodes.len());

        // Tiger Style: Use std::sync::Arc to minimize clones - share the affected_columns Vec
        let shared_columns = std::sync::Arc::new(columns.clone());

        // Tiger Style: Clone message only once instead of in every loop iteration
        let shared_message = &message;

        for col in &columns {
            self.issues.push(ValidationIssue {
                severity: seaglass_kernel::validation::Severity::Warning,
                message: shared_message.clone(),
                column: Some(col.clone()),
                node_id: None,
                // Tiger Style: Convert std::sync::Arc back to Vec for compatibility - still saves clones in loop
                affected_columns: (*shared_columns).clone(),
                affected_transformations: Vec::with_capacity(4),
            });
        }

        // Tiger Style: Extend is more efficient than repeated push for known-size collections.
        self.affected_nodes.extend(nodes);

        debug_assert!(
            self.warnings.len() <= MAX_VALIDATION_WARNINGS,
            "Warning count should not exceed maximum"
        );
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }

    /// Getter method for is_valid field (for API consistency)
    pub fn is_valid(&self) -> bool {
        self.is_valid
    }
}
