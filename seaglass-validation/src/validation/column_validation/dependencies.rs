use seaglass_validation_core::validation::column_validation as owner_column_validation;

fn pipeline_column_facts(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> owner_column_validation::PipelineColumnFacts {
    owner_column_validation::PipelineColumnFacts {
        nodes: pipeline
            .pipeline
            .iter()
            .map(|node| owner_column_validation::NodeColumnFacts {
                id: node.id.to_string(),
                name: node.name.clone(),
                transformations: node
                    .transformations
                    .iter()
                    .map(
                        |transformation| owner_column_validation::TransformationColumnFacts {
                            enabled: transformation.enabled,
                            column: transformation.column.clone(),
                            type_name: transformation.type_name.to_string(),
                            index: transformation.index,
                            where_clause: transformation.where_clause.clone(),
                            params: transformation.params.clone(),
                        },
                    )
                    .collect(),
                validations: node
                    .validations
                    .iter()
                    .map(
                        |validation| owner_column_validation::ValidationColumnFacts {
                            enabled: validation.enabled,
                            name: validation.name.clone(),
                            index: validation.index,
                            column: validation.column.clone(),
                            expression: validation.expression.clone(),
                            where_clause: validation.where_clause.clone(),
                        },
                    )
                    .collect(),
                output_columns: node.output_df.as_ref().map_or_else(Vec::new, |dataframe| {
                    dataframe
                        .get_column_names()
                        .into_iter()
                        .map(|name| name.as_str().to_string())
                        .collect()
                }),
            })
            .collect(),
    }
}

impl ColumnValidationService {
    pub fn new() -> Self {
        Self
    }

    pub fn get_protected_columns(pipeline: &seaglass_types::pipeline::Pipeline) -> Vec<String> {
        let facts = pipeline_column_facts(pipeline);
        owner_column_validation::ColumnValidationService::get_protected_columns(&facts)
    }

    pub fn find_detailed_column_dependencies(
        column: &str,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Vec<(String, Vec<String>)> {
        let facts = pipeline_column_facts(pipeline);
        owner_column_validation::ColumnValidationService::find_detailed_column_dependencies(
            column, &facts,
        )
    }

    pub fn find_column_dependencies(
        column: &str,
        pipeline: &seaglass_types::pipeline::Pipeline,
    ) -> Vec<ColumnDependency> {
        let facts = pipeline_column_facts(pipeline);
        owner_column_validation::ColumnValidationService::find_column_dependencies(column, &facts)
    }
}
