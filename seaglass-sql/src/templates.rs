//! WHERE clause template constants for SQL transformation builder
//!
//! FCIS: Functional core - pure template constants only

/// Common WHERE clause patterns organized by category
#[derive(Debug, Clone)]
pub struct WhereClauseTemplate {
    pub name: &'static str,
    pub pattern: &'static str,
    pub description: &'static str,
    pub category: &'static str,
}

/// Common WHERE clause patterns for data filtering
pub const WHERE_TEMPLATES: &[WhereClauseTemplate] = &[
    // Range filters
    WhereClauseTemplate {
        name: "Between Range",
        pattern: "{column} >= {min} AND {column} <= {max}",
        description: "Filter values within a range",
        category: "Range",
    },
    WhereClauseTemplate {
        name: "Not in Range",
        pattern: "{column} < {min} OR {column} > {max}",
        description: "Filter values outside a range",
        category: "Range",
    },
    // String patterns
    WhereClauseTemplate {
        name: "Starts With",
        pattern: "{column} MATCHES '{prefix}.*'",
        description: "Text starting with specific characters",
        category: "Text",
    },
    WhereClauseTemplate {
        name: "Ends With",
        pattern: "{column} MATCHES '.*{suffix}'",
        description: "Text ending with specific characters",
        category: "Text",
    },
    WhereClauseTemplate {
        name: "Contains",
        pattern: "{column} MATCHES '.*{substring}.*'",
        description: "Text containing substring",
        category: "Text",
    },
    // NULL handling
    WhereClauseTemplate {
        name: "Is Null",
        pattern: "{column} IS NULL",
        description: "Check for null values",
        category: "Null",
    },
    WhereClauseTemplate {
        name: "Is Not Null",
        pattern: "{column} IS NOT NULL",
        description: "Check for non-null values",
        category: "Null",
    },
    // List operations
    WhereClauseTemplate {
        name: "In List",
        pattern: "{column} IN ['value1', 'value2', 'value3']",
        description: "Match any value in a list",
        category: "List",
    },
    WhereClauseTemplate {
        name: "Not In List",
        pattern: "NOT {column} IN ['value1', 'value2']",
        description: "Exclude values in a list",
        category: "List",
    },
    // Complex conditions
    WhereClauseTemplate {
        name: "Multiple AND",
        pattern: "{column1} = {value1} AND {column2} = {value2}",
        description: "All conditions must be true",
        category: "Complex",
    },
    WhereClauseTemplate {
        name: "Multiple OR",
        pattern: "{column1} = {value1} OR {column2} = {value2}",
        description: "Any condition can be true",
        category: "Complex",
    },
    WhereClauseTemplate {
        name: "Grouped Conditions",
        pattern: "({column1} = {value1} OR {column1} = {value2}) AND {column2} > {value3}",
        description: "Complex logic with grouping",
        category: "Complex",
    },
];
