//! Dependency discovery.

const ESTIMATED_DEPENDENCIES_PER_NODE: usize = 4;
/// Maximum expected removal errors per requested column.
impl super::ColumnValidationService {
    pub fn new() -> Self {
        Self
    }

    /// Get list of protected columns that shouldn't be modified
    pub fn get_protected_columns(_pipeline: &super::PipelineColumnFacts) -> Vec<String> {
        // Currently no protected columns by default
        // This could be extended to read from pipeline configuration
        vec![]
    }

    /// Find all dependencies for a given column across the pipeline.
    /// Returns a list of (node_id, list of descriptions) pairs for each node that uses the column.
    ///
    /// Returns an empty list if `column` is empty or the pipeline has no nodes.
    pub fn find_detailed_column_dependencies(
        column: &str,
        pipeline: &super::PipelineColumnFacts,
    ) -> Vec<(String, Vec<String>)> {
        if column.is_empty() || pipeline.nodes.is_empty() {
            return Vec::new();
        }

        let dependencies = Self::find_column_dependencies(column, pipeline);

        // Group dependencies by node_id
        let mut node_deps: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();

        for dep in dependencies {
            node_deps
                .entry(dep.node_id.clone())
                .or_default()
                .push(dep.description);
        }

        // Convert to Vec of tuples, sorted by node_id for consistent output
        let mut result: Vec<(String, Vec<String>)> = node_deps.into_iter().collect();
        result.sort_by(|a, b| a.0.cmp(&b.0));

        debug_assert!(
            result.len() <= pipeline.nodes.len(),
            "Result cannot have more nodes than pipeline"
        );
        result
    }

    /// Find all column dependencies with full detail.
    ///
    /// Returns an empty list if `column` is empty.
    pub fn find_column_dependencies(
        column: &str,
        pipeline: &super::PipelineColumnFacts,
    ) -> Vec<super::ColumnDependency> {
        if column.is_empty() {
            return Vec::new();
        }
        debug_assert!(
            column.len() <= 255,
            "Column name too long: {}",
            column.len()
        );

        let dependency_item_count = pipeline
            .nodes
            .len()
            .saturating_mul(ESTIMATED_DEPENDENCIES_PER_NODE);
        let mut dependencies = Vec::with_capacity(dependency_item_count);

        for node in &pipeline.nodes {
            // Check transformations
            for transform in &node.transformations {
                if !transform.enabled {
                    continue;
                }

                // Check primary column
                if transform.column == column {
                    dependencies.push(super::ColumnDependency {
                        node_id: node.id.clone(),
                        node_name: node.name.clone(),
                        reference_type: super::ColumnReferenceType::TransformationColumn,
                        description: format!(
                            "Transformation '{}' targets column '{}'",
                            transform.type_name, column
                        ),
                        index: Some(transform.index),
                    });
                }

                // Check WHERE clause
                if let Some(where_clause) = &transform.where_clause {
                    let where_columns =
                        seaglass_kernel::validation::extract_where_clause_columns(where_clause);
                    if where_columns.contains(column) {
                        dependencies.push(super::ColumnDependency {
                            node_id: node.id.clone(),
                            node_name: node.name.clone(),
                            reference_type: super::ColumnReferenceType::WhereClause,
                            description: format!(
                                "Transformation '{}' WHERE clause references '{}'",
                                transform.type_name, column
                            ),
                            index: Some(transform.index),
                        });
                    }
                }

                // Check parameters for column references
                if let Some(params) = &transform.params {
                    let param_columns = Self::extract_columns_from_params(params);
                    if param_columns.contains(column) {
                        dependencies.push(super::ColumnDependency {
                            node_id: node.id.clone(),
                            node_name: node.name.clone(),
                            reference_type: super::ColumnReferenceType::TransformationParameter,
                            description: format!(
                                "Transformation '{}' parameter references '{}'",
                                transform.type_name, column
                            ),
                            index: Some(transform.index),
                        });
                    }
                }
            }

            // Check validations
            for validation in &node.validations {
                if !validation.enabled {
                    continue;
                }

                // Check explicit column field
                if validation.column.as_deref() == Some(column) {
                    dependencies.push(super::ColumnDependency {
                        node_id: node.id.clone(),
                        node_name: node.name.clone(),
                        reference_type: super::ColumnReferenceType::ValidationColumn,
                        description: format!(
                            "Validation '{}' targets column '{}'",
                            validation.name, column
                        ),
                        index: Some(validation.index),
                    });
                }

                // Check expression for column references
                if let Some(expression) = &validation.expression {
                    let expr_columns =
                        seaglass_kernel::validation::extract_where_clause_columns(expression);
                    if expr_columns.contains(column) {
                        dependencies.push(super::ColumnDependency {
                            node_id: node.id.clone(),
                            node_name: node.name.clone(),
                            reference_type: super::ColumnReferenceType::ValidationExpression,
                            description: format!(
                                "Validation '{}' expression references '{}'",
                                validation.name, column
                            ),
                            index: Some(validation.index),
                        });
                    }
                }

                // Check WHERE clause in validations
                if let Some(where_clause) = &validation.where_clause {
                    let where_columns =
                        seaglass_kernel::validation::extract_where_clause_columns(where_clause);
                    if where_columns.contains(column) {
                        dependencies.push(super::ColumnDependency {
                            node_id: node.id.clone(),
                            node_name: node.name.clone(),
                            reference_type: super::ColumnReferenceType::WhereClause,
                            description: format!(
                                "Validation '{}' WHERE clause references '{}'",
                                validation.name, column
                            ),
                            index: Some(validation.index),
                        });
                    }
                }
            }
        }

        debug_assert!(
            dependencies.len() <= 10000,
            "Too many dependencies found: {}",
            dependencies.len()
        );
        dependencies
    }

    /// Extract column names from transformation parameters
    fn extract_columns_from_params(
        params: &std::collections::HashMap<String, String>,
    ) -> std::collections::HashSet<String> {
        debug_assert!(params.len() <= 100, "Too many parameters: {}", params.len());

        let mut columns = std::collections::HashSet::new();

        // Check common column reference parameters
        if let Some(other_col) = params.get("other_column") {
            columns.insert(other_col.clone());
        }

        // Sort columns (by parameter)
        if let Some(by_str) = params.get("by") {
            if let Ok(by_cols) = serde_json::from_str::<Vec<String>>(by_str) {
                columns.extend(by_cols);
            }
        }

        // Deduplicate subset
        if let Some(subset_str) = params.get("subset") {
            if let Ok(subset) = serde_json::from_str::<Vec<String>>(subset_str) {
                columns.extend(subset);
            }
        }

        // Multi-column transforms (Concatenate, etc.)
        if let Some(columns_str) = params.get("columns") {
            if let Ok(cols) = serde_json::from_str::<Vec<String>>(columns_str) {
                columns.extend(cols);
            }
        }

        // Source column for copy operations
        if let Some(source_col) = params.get("source_column") {
            columns.insert(source_col.clone());
        }

        // Condition parameter (may contain column references)
        if let Some(condition) = params.get("condition") {
            columns.extend(seaglass_kernel::validation::extract_where_clause_columns(
                condition,
            ));
        }

        debug_assert!(
            columns.len() <= 1000,
            "Too many columns extracted: {}",
            columns.len()
        );
        columns
    }
}
