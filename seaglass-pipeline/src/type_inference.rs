use crate::schema::{Node, Pipeline, Transformation};
use crate::transformation_semantics::{BuiltinTransformationSemantics, TransformationSemantics};
use polars::prelude::{DataFrame, DataType, TimeUnit};
use seaglass_types::parsed::TransformationType;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

/// Per-node output schema facts; `None` means an operation made the schema unprovable.
type ColumnTypes = HashMap<String, InferredType>;
type ConversionResult = Result<
    (
        Vec<(usize, Transformation)>,
        Vec<String>,
        Option<ColumnTypes>,
    ),
    TypeInferenceError,
>;

/// Type inference error types
#[derive(Error, Debug)]
pub enum TypeInferenceError {
    #[error("Schema fact column '{0}' not found")]
    ColumnNotFound(String),

    #[error("Type conflict for column '{column}': cannot convert from {from} to {to}")]
    TypeConflict {
        column: String,
        from: String,
        to: String,
    },

    #[error("Unsupported type conversion: {0}")]
    UnsupportedConversion(String),

    #[error("Invalid transformation: {0}")]
    InvalidTransformation(String),
}

/// Represents the inferred type requirements for a column
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InferredType {
    String,
    Integer,
    Float,
    Boolean,
    Date,
    Datetime,
    Any, // No specific type requirement
}

impl InferredType {
    /// Convert to Polars DataType through the explicit Polars type adapter.
    pub fn to_polars_type(&self) -> Option<DataType> {
        PolarsTypeAdapter::inferred_to_polars_type(self).ok()
    }

    /// Check if this type can be converted to another type
    pub fn can_convert_to(&self, target: &InferredType) -> bool {
        match (self, target) {
            // Any type can remain as Any
            (_, InferredType::Any) => true,
            // Any can be converted to a specific type
            (InferredType::Any, _) => true,
            // Same type conversions
            (a, b) if a == b => true,
            // String can be parsed to any type
            (InferredType::String, _) => true,
            // Numbers can be converted between each other
            (InferredType::Integer, InferredType::Float) => true,
            (InferredType::Float, InferredType::Integer) => true,
            // Numbers can be converted to string
            (InferredType::Integer | InferredType::Float, InferredType::String) => true,
            // Boolean can be converted to string
            (InferredType::Boolean, InferredType::String) => true,
            // Date/Datetime conversions
            (InferredType::Date, InferredType::Datetime) => true,
            (InferredType::Datetime, InferredType::Date) => true,
            (InferredType::Date | InferredType::Datetime, InferredType::String) => true,
            // Everything else cannot be converted
            _ => false,
        }
    }
}

/// Backend-neutral schema fact for one input column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnSchemaFact {
    name: String,
    inferred_type: InferredType,
}

impl ColumnSchemaFact {
    /// Build a backend-neutral schema fact from a caller-owned column name and type.
    pub fn new(name: impl Into<String>, inferred_type: InferredType) -> Self {
        Self {
            name: name.into(),
            inferred_type,
        }
    }

    /// Return the schema fact column name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Return the backend-neutral inferred type for this column.
    pub fn inferred_type(&self) -> &InferredType {
        &self.inferred_type
    }
}

/// Backend-neutral input schema facts consumed by the inference core.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchemaFacts {
    columns: Vec<ColumnSchemaFact>,
}

impl SchemaFacts {
    /// Build schema facts from already-normalized column facts.
    pub fn from_columns(columns: Vec<ColumnSchemaFact>) -> Self {
        Self { columns }
    }

    /// Return ordered schema facts for audit and tests.
    pub fn columns(&self) -> &[ColumnSchemaFact] {
        &self.columns
    }

    /// Resolve a column type or return an explicit schema-fact diagnostic.
    pub fn column_type(&self, column: &str) -> Result<&InferredType, TypeInferenceError> {
        self.columns
            .iter()
            .find(|fact| fact.name() == column)
            .map(ColumnSchemaFact::inferred_type)
            .ok_or_else(|| TypeInferenceError::ColumnNotFound(column.to_string()))
    }

    fn to_type_map(&self) -> HashMap<String, InferredType> {
        let mut actual_types = HashMap::with_capacity(self.columns.len());
        for fact in &self.columns {
            actual_types.insert(fact.name().to_string(), fact.inferred_type().clone());
        }
        actual_types
    }
}

/// Explicit adapter boundary for Polars datatype mapping.
pub struct PolarsTypeAdapter;

impl PolarsTypeAdapter {
    /// Convert a Polars DataFrame schema into backend-neutral schema facts.
    pub fn schema_facts_from_dataframe(data_frame: &DataFrame) -> SchemaFacts {
        let mut columns = Vec::with_capacity(data_frame.width());
        for (name, data_type) in data_frame.schema().iter() {
            columns.push(ColumnSchemaFact::new(
                name.to_string(),
                Self::inferred_from_polars_type(data_type),
            ));
        }
        SchemaFacts::from_columns(columns)
    }

    /// Convert a Polars datatype into the inference-owned type fact.
    pub fn inferred_from_polars_type(data_type: &DataType) -> InferredType {
        match data_type {
            DataType::String => InferredType::String,
            DataType::Int8
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64 => InferredType::Integer,
            DataType::Float32 | DataType::Float64 => InferredType::Float,
            DataType::Boolean => InferredType::Boolean,
            DataType::Date => InferredType::Date,
            DataType::Datetime(_, _) => InferredType::Datetime,
            _ => InferredType::Any,
        }
    }

    /// Convert an inference-owned type into a concrete Polars datatype.
    pub fn inferred_to_polars_type(
        inferred_type: &InferredType,
    ) -> Result<DataType, TypeInferenceError> {
        match inferred_type {
            InferredType::String => Ok(DataType::String),
            InferredType::Integer => Ok(DataType::Int64),
            InferredType::Float => Ok(DataType::Float64),
            InferredType::Boolean => Ok(DataType::Boolean),
            InferredType::Date => Ok(DataType::Date),
            InferredType::Datetime => Ok(DataType::Datetime(TimeUnit::Microseconds, None)),
            InferredType::Any => Err(TypeInferenceError::UnsupportedConversion(
                "Polars type adapter cannot map InferredType::Any to a concrete DataType"
                    .to_string(),
            )),
        }
    }
}

/// Type inference engine for pipeline transformations
pub struct TypeInferenceEngine {
    /// Map of column names to their required types based on transformations
    column_requirements: HashMap<String, HashSet<InferredType>>,
    /// Map of column names to their actual schema-fact types from input data
    actual_types: HashMap<String, InferredType>,
}

impl Default for TypeInferenceEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeInferenceEngine {
    /// Create a new type inference engine
    pub fn new() -> Self {
        Self {
            column_requirements: HashMap::new(),
            actual_types: HashMap::new(),
        }
    }

    /// Analyze the input DataFrame by adapting its schema into backend-neutral facts.
    pub fn analyze_input(&mut self, df: &DataFrame) -> Result<(), TypeInferenceError> {
        let schema_facts = PolarsTypeAdapter::schema_facts_from_dataframe(df);
        self.analyze_schema_facts(&schema_facts)
    }

    /// Analyze backend-neutral input schema facts.
    pub fn analyze_schema_facts(
        &mut self,
        schema_facts: &SchemaFacts,
    ) -> Result<(), TypeInferenceError> {
        self.actual_types = schema_facts.to_type_map();
        Ok(())
    }

    /// Infer required type for a transformation using built-in semantics.
    pub fn infer_transformation_type(transformation: &Transformation) -> InferredType {
        Self::infer_transformation_type_with(transformation, &BuiltinTransformationSemantics::new())
    }

    /// Infer required type for a transformation using an explicit semantics provider.
    pub fn infer_transformation_type_with<S>(
        transformation: &Transformation,
        semantics: &S,
    ) -> InferredType
    where
        S: TransformationSemantics,
    {
        semantics.required_input_type(transformation)
    }

    /// Get the output type of a transformation using built-in semantics.
    pub fn get_transformation_output_type(transformation: &Transformation) -> InferredType {
        Self::get_transformation_output_type_with(
            transformation,
            &BuiltinTransformationSemantics::new(),
        )
    }

    /// Get the output type of a transformation using an explicit semantics provider.
    pub fn get_transformation_output_type_with<S>(
        transformation: &Transformation,
        semantics: &S,
    ) -> InferredType
    where
        S: TransformationSemantics,
    {
        semantics.output_type(transformation)
    }

    /// Analyze a node's transformations to determine type requirements.
    pub fn analyze_node(&mut self, node: &Node) -> Result<(), TypeInferenceError> {
        self.analyze_node_with_semantics(node, &BuiltinTransformationSemantics::new())
    }

    /// Analyze a node's transformations with an explicit semantics provider.
    pub fn analyze_node_with_semantics<S>(
        &mut self,
        node: &Node,
        semantics: &S,
    ) -> Result<(), TypeInferenceError>
    where
        S: TransformationSemantics,
    {
        // Input requirements are a set; their authored order does not affect the result.
        // Conversion planning separately follows effective index order.
        for transformation in node.transformations.iter().filter(|t| t.enabled) {
            let required_type = Self::infer_transformation_type_with(transformation, semantics);

            // Record the requirement for this column
            if required_type != InferredType::Any {
                self.column_requirements
                    .entry(transformation.column.clone())
                    .or_default()
                    .insert(required_type);
            }
        }

        Ok(())
    }

    /// Analyze an entire pipeline using built-in semantics.
    pub fn analyze_pipeline(&mut self, pipeline: &Pipeline) -> Result<(), TypeInferenceError> {
        self.analyze_pipeline_with_semantics(pipeline, &BuiltinTransformationSemantics::new())
    }

    /// Analyze an entire pipeline using an explicit semantics provider.
    pub fn analyze_pipeline_with_semantics<S>(
        &mut self,
        pipeline: &Pipeline,
        semantics: &S,
    ) -> Result<(), TypeInferenceError>
    where
        S: TransformationSemantics,
    {
        for node in &pipeline.pipeline {
            self.analyze_node_with_semantics(node, semantics)?;
        }
        Ok(())
    }

    /// Get required type conversions for a column
    pub fn get_required_conversions(&self, column: &str) -> Vec<InferredType> {
        self.column_requirements
            .get(column)
            .map(|types| {
                // Pre-allocate with known capacity
                let mut conversions = Vec::with_capacity(types.len());
                conversions.extend(types.iter().cloned());
                conversions
            })
            .unwrap_or_default()
    }

    /// Determine if a type conversion is needed; missing columns fail explicitly.
    pub fn try_needs_conversion(
        &self,
        column: &str,
        target_type: &InferredType,
    ) -> Result<bool, TypeInferenceError> {
        let actual_type = self
            .actual_types
            .get(column)
            .ok_or_else(|| TypeInferenceError::ColumnNotFound(column.to_string()))?;
        Ok(Self::schema_fact_needs_conversion(actual_type, target_type))
    }

    fn schema_fact_needs_conversion(
        actual_type: &InferredType,
        target_type: &InferredType,
    ) -> bool {
        target_type != &InferredType::Any && actual_type != target_type
    }

    /// Create a type conversion transformation
    pub fn create_conversion_transformation(
        column: &str,
        target_type: &InferredType,
        index: u32,
    ) -> Option<Transformation> {
        let type_name = match target_type {
            InferredType::String => seaglass_types::parsed::TransformationType::ToString,
            InferredType::Integer => seaglass_types::parsed::TransformationType::ToInt,
            InferredType::Float => seaglass_types::parsed::TransformationType::ToFloat,
            InferredType::Boolean => seaglass_types::parsed::TransformationType::ToBoolean,
            InferredType::Date => seaglass_types::parsed::TransformationType::ToDate,
            InferredType::Datetime => seaglass_types::parsed::TransformationType::ToDateTime,
            _ => return None,
        };

        Some(Transformation {
            type_name: type_name.clone(),
            description: format!("Auto-generated {} conversion", type_name.as_str()),
            column: column.to_string(),
            params: None,
            enabled: true,
            where_clause: None,
            validate: None,
            output_mode: crate::schema::OutputMode::Replace,
            index,
        })
    }

    /// Initialize column types from backend-neutral schema facts.
    fn initialize_column_types(&self) -> ColumnTypes {
        self.actual_types.clone()
    }

    /// Collect needed conversions while carrying only provable column types.
    fn collect_needed_conversions_with_semantics<S>(
        &self,
        node: &Node,
        mut current_column_types: Option<ColumnTypes>,
        semantics: &S,
        collect_messages: bool,
    ) -> ConversionResult
    where
        S: TransformationSemantics,
    {
        let mut messages = Vec::new();
        let mut conversions_to_insert = Vec::new();

        let mut enabled_transformations: Vec<(usize, &Transformation)> = node
            .transformations
            .iter()
            .enumerate()
            .filter(|(_, transformation)| transformation.enabled)
            .collect();
        enabled_transformations.sort_by_key(|(_, transformation)| transformation.index);

        for (position, transformation) in enabled_transformations {
            let required_type = Self::infer_transformation_type_with(transformation, semantics);

            if required_type != InferredType::Any {
                let current_type = current_column_types
                    .as_ref()
                    .ok_or_else(|| {
                        TypeInferenceError::InvalidTransformation(format!(
                            "Cannot infer column '{}' in node '{}' after a schema-changing transformation",
                            transformation.column, node.id
                        ))
                    })?
                    .get(&transformation.column)
                    .ok_or_else(|| {
                        TypeInferenceError::ColumnNotFound(transformation.column.clone())
                    })?;
                if current_type != &required_type && !current_type.can_convert_to(&required_type) {
                    return Err(TypeInferenceError::TypeConflict {
                        column: transformation.column.clone(),
                        from: format!("{current_type:?}"),
                        to: format!("{required_type:?}"),
                    });
                }

                if current_type != &required_type {
                    if let Some(conversion) = Self::create_conversion_transformation(
                        &transformation.column,
                        &required_type,
                        transformation.index,
                    ) {
                        if collect_messages {
                            messages.push(format!(
                                "Auto-inserting {} for column '{}' before {}",
                                conversion.type_name,
                                transformation.column,
                                transformation.type_name
                            ));
                        }
                        conversions_to_insert.push((position, conversion));
                        if let Some(types) = current_column_types.as_mut() {
                            types.insert(transformation.column.clone(), required_type);
                        }
                    }
                }
            }
            let output_type = Self::get_transformation_output_type_with(transformation, semantics);
            if output_type != InferredType::Any {
                if let Some(types) = current_column_types.as_mut() {
                    // Count is a row operation: it retains the input columns
                    // and writes a separate alias, regardless of output_mode.
                    let output_column = if transformation.type_name
                        == seaglass_types::parsed::TransformationType::Count
                    {
                        transformation
                            .params
                            .as_ref()
                            .and_then(|params| params.get("alias"))
                            .cloned()
                            .unwrap_or_else(|| "count".to_string())
                    } else {
                        match &transformation.output_mode {
                            crate::schema::OutputMode::Replace => transformation.column.clone(),
                            crate::schema::OutputMode::NewColumn => {
                                format!("{}_{}", transformation.column, transformation.type_name)
                            }
                            crate::schema::OutputMode::CustomColumn(name) => name.clone(),
                        }
                    };
                    types.insert(output_column, output_type);
                }
            } else {
                match &transformation.type_name {
                    TransformationType::Filter
                    | TransformationType::Sort
                    | TransformationType::Deduplicate
                    | TransformationType::ConditionalSplit
                    | TransformationType::ReorderColumns => {}
                    TransformationType::RenameColumn => {
                        // The executor renames `column` to `new_name` in place,
                        // irrespective of output_mode. An absent source or a
                        // destination collision cannot prove an output schema.
                        current_column_types = current_column_types.and_then(|mut types| {
                            let new_name = transformation.params.as_ref()?.get("new_name")?;
                            if new_name.trim().is_empty()
                                || (new_name != &transformation.column
                                    && types.contains_key(new_name))
                            {
                                return None;
                            }
                            let old_type = types.remove(&transformation.column)?;
                            types.insert(new_name.clone(), old_type);
                            Some(types)
                        });
                    }
                    TransformationType::RemoveColumn => {
                        // Schema operations use the JSON `columns` list rather
                        // than the transformation's singular column field.
                        current_column_types = current_column_types.and_then(|mut types| {
                            let columns = transformation.params.as_ref()?.get("columns")?;
                            let removed: Vec<String> = serde_json::from_str(columns).ok()?;
                            for name in removed {
                                types.remove(&name);
                            }
                            (!types.is_empty()).then_some(types)
                        });
                    }
                    _ => {
                        // Unknown schema effects cannot feed downstream casts
                        // using stale column facts from the input.
                        current_column_types = None;
                    }
                }
            }
        }

        Ok((conversions_to_insert, messages, current_column_types))
    }

    /// Place each generated conversion immediately before its target in authored
    /// order. Equal indices remain stable without renumbering user-supplied indices.
    fn insert_planned_conversions(
        node: &mut Node,
        mut conversions_to_insert: Vec<(usize, Transformation)>,
    ) {
        if conversions_to_insert.is_empty() {
            return;
        }
        node.transformations.reserve(conversions_to_insert.len());
        conversions_to_insert.sort_unstable_by_key(|(position, _)| std::cmp::Reverse(*position));
        for (position, conversion) in conversions_to_insert {
            node.transformations.insert(position, conversion);
        }
    }

    /// Insert automatic type conversions into a node using built-in semantics.
    pub fn insert_conversions(&self, node: &mut Node) -> Result<Vec<String>, TypeInferenceError> {
        self.insert_conversions_with_semantics(node, &BuiltinTransformationSemantics::new())
    }

    /// Insert automatic type conversions into a node using an explicit semantics provider.
    pub fn insert_conversions_with_semantics<S>(
        &self,
        node: &mut Node,
        semantics: &S,
    ) -> Result<Vec<String>, TypeInferenceError>
    where
        S: TransformationSemantics,
    {
        self.insert_conversions_with_semantics_impl(node, semantics, true)
    }

    fn insert_conversions_with_semantics_impl<S>(
        &self,
        node: &mut Node,
        semantics: &S,
        collect_messages: bool,
    ) -> Result<Vec<String>, TypeInferenceError>
    where
        S: TransformationSemantics,
    {
        let (messages, _) = self.insert_conversions_for_input(
            node,
            semantics,
            collect_messages,
            Some(self.initialize_column_types()),
        )?;
        Ok(messages)
    }

    fn insert_conversions_for_input<S>(
        &self,
        node: &mut Node,
        semantics: &S,
        collect_messages: bool,
        input_types: Option<ColumnTypes>,
    ) -> Result<(Vec<String>, Option<ColumnTypes>), TypeInferenceError>
    where
        S: TransformationSemantics,
    {
        // Join execution bypasses every other transformation in this node and
        // merges two input schemas; never pretend it preserves the primary.
        if node.transformations.iter().any(|transformation| {
            transformation.enabled
                && transformation.type_name == seaglass_types::parsed::TransformationType::Join
        }) {
            return Ok((Vec::new(), None));
        }
        if input_types.is_none() {
            // A node fed by a join inherits its unprovable schema. The authored steps run as
            // written (the executor coerces where it can); planning a conversion here would
            // have to guess, so skip the node instead of failing a pipeline that runs without
            // `--enable-type-inference`. Explicit conversions after the join remain possible.
            let messages = if collect_messages {
                vec![format!(
                    "Skipping type inference for node '{}': its input schema is not statically provable (for example a join output)",
                    node.id
                )]
            } else {
                Vec::new()
            };
            return Ok((messages, None));
        }
        let (conversions_to_insert, messages, output_types) = self
            .collect_needed_conversions_with_semantics(
                node,
                input_types,
                semantics,
                collect_messages,
            )?;

        Self::insert_planned_conversions(node, conversions_to_insert);

        Ok((messages, output_types))
    }
}

/// Only upstream outputs referenced by a later node need retained schema facts.
struct NodeTypeFacts {
    columns: Option<ColumnTypes>,
    has_unmatched_output: bool,
}

/// Apply type inference and automatic conversions to a pipeline.
pub fn apply_type_inference(
    pipeline: &mut Pipeline,
    input_df: &DataFrame,
    verbose: bool,
) -> Result<Vec<String>, TypeInferenceError> {
    apply_type_inference_with_semantics(
        pipeline,
        input_df,
        verbose,
        &BuiltinTransformationSemantics::new(),
    )
}

/// Apply type inference and automatic conversions with an explicit semantics provider.
pub fn apply_type_inference_with_semantics<S>(
    pipeline: &mut Pipeline,
    input_df: &DataFrame,
    verbose: bool,
    semantics: &S,
) -> Result<Vec<String>, TypeInferenceError>
where
    S: TransformationSemantics,
{
    let mut engine = TypeInferenceEngine::new();
    let mut all_messages = Vec::new();

    // Analyze input data types
    engine.analyze_input(input_df)?;

    // Unconnected nodes each read the original schema; avoid DAG and output
    // caches on this common path.
    let referenced_sources: HashSet<String> = pipeline
        .pipeline
        .iter()
        .filter_map(|node| node.input_source.get_node_id().map(str::to_owned))
        .collect();
    if referenced_sources.is_empty() {
        for node in &mut pipeline.pipeline {
            let messages =
                engine.insert_conversions_with_semantics_impl(node, semantics, verbose)?;
            if verbose {
                all_messages.extend(messages);
            }
        }
        return Ok(all_messages);
    }

    // Conversion facts follow the same dependency graph as execution, not
    // authored node order. Join results have no statically provable schema.
    let ordered_ids = crate::dag::PipelineDag::from_pipeline(pipeline)
        .topological_sort()
        .map_err(TypeInferenceError::InvalidTransformation)?;
    let indices: HashMap<&str, usize> = pipeline
        .pipeline
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let ordered_nodes: Vec<(usize, String)> = ordered_ids
        .into_iter()
        .map(|id| {
            let index = indices
                .get(id.as_str())
                .copied()
                .ok_or_else(|| TypeInferenceError::InvalidTransformation(id.clone()))?;
            Ok((index, id))
        })
        .collect::<Result<_, _>>()?;
    drop(indices);

    let mut output_by_node: HashMap<String, NodeTypeFacts> = HashMap::new();
    for (index, id) in ordered_nodes {
        let node = &mut pipeline.pipeline[index];
        let input_types = match &node.input_source {
            crate::InputSource::Original | crate::InputSource::File => {
                Some(engine.initialize_column_types())
            }
            crate::InputSource::Node(source_id) | crate::InputSource::NodeUnmatched(source_id) => {
                let source = output_by_node.get(source_id.as_str()).ok_or_else(|| {
                    TypeInferenceError::InvalidTransformation(format!(
                        "Node '{}' has no inferred source '{}'",
                        node.id, source_id
                    ))
                })?;
                if node.input_source.is_unmatched() && !source.has_unmatched_output {
                    return Err(TypeInferenceError::InvalidTransformation(format!(
                        "Node '{}' references unavailable unmatched output of '{}'",
                        node.id, source_id
                    )));
                }
                source.columns.clone()
            }
        };
        let has_unmatched_output = node.transformations.iter().any(|transformation| {
            transformation.enabled
                && transformation.type_name
                    == seaglass_types::parsed::TransformationType::ConditionalSplit
        }) && !node.transformations.iter().any(|transformation| {
            transformation.enabled
                && transformation.type_name == seaglass_types::parsed::TransformationType::Join
        });
        let (messages, columns) =
            engine.insert_conversions_for_input(node, semantics, verbose, input_types)?;
        if verbose {
            all_messages.extend(messages);
        }
        if referenced_sources.contains(&id) {
            output_by_node.insert(
                id,
                NodeTypeFacts {
                    columns,
                    has_unmatched_output,
                },
            );
        }
    }

    Ok(all_messages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::parsed::TransformationType;

    const TEST_COLUMN: &str = "value";
    const TEST_BOOLEAN_COLUMN: &str = "flag";
    const TEST_MISSING_COLUMN: &str = "missing";
    const TEST_NODE_ID: &str = "schema-facts-node";
    const TEST_NODE_NAME: &str = "Schema Facts Node";
    const TEST_CONVERSION_INDEX: u32 = 7;

    fn transformation(type_name: &str) -> Transformation {
        Transformation::new(type_name, TEST_COLUMN, "convert value")
    }

    fn single_column_facts(column: &str, inferred_type: InferredType) -> SchemaFacts {
        SchemaFacts::from_columns(vec![ColumnSchemaFact::new(column, inferred_type)])
    }

    #[test]
    fn explicit_conversions_do_not_require_specific_input_types() {
        let conversions = [
            "ToInt",
            "ToFloat",
            "ToString",
            "ToBoolean",
            "ToDate",
            "ToDateTime",
        ];

        for type_name in conversions {
            assert_eq!(
                TypeInferenceEngine::infer_transformation_type(&transformation(type_name)),
                InferredType::Any,
                "{type_name} should accept any source type"
            );
        }
    }

    #[test]
    fn explicit_conversions_report_their_output_types() {
        let conversions = [
            ("ToInt", InferredType::Integer),
            ("ToFloat", InferredType::Float),
            ("ToString", InferredType::String),
            ("ToBoolean", InferredType::Boolean),
            ("ToDate", InferredType::Date),
            ("ToDateTime", InferredType::Datetime),
        ];

        for (type_name, expected_type) in conversions {
            assert_eq!(
                TypeInferenceEngine::get_transformation_output_type(&transformation(type_name)),
                expected_type,
                "{type_name} should update downstream type inference"
            );
        }
    }

    #[test]
    fn conversion_factory_covers_all_inferred_conversion_targets() {
        let conversions = [
            (InferredType::Integer, TransformationType::ToInt),
            (InferredType::Float, TransformationType::ToFloat),
            (InferredType::String, TransformationType::ToString),
            (InferredType::Boolean, TransformationType::ToBoolean),
            (InferredType::Date, TransformationType::ToDate),
            (InferredType::Datetime, TransformationType::ToDateTime),
        ];

        for (target_type, expected_name) in conversions {
            let conversion = TypeInferenceEngine::create_conversion_transformation(
                TEST_COLUMN,
                &target_type,
                TEST_CONVERSION_INDEX,
            )
            .expect("conversion target should be supported");

            assert_eq!(conversion.type_name, expected_name);
            assert_eq!(conversion.index, TEST_CONVERSION_INDEX);
            assert_eq!(conversion.column, TEST_COLUMN);
        }
    }

    #[test]
    fn schema_fact_analysis_drives_conversion_decisions_without_polars_schema(
    ) -> Result<(), TypeInferenceError> {
        let schema_facts = single_column_facts(TEST_COLUMN, InferredType::Integer);
        let mut engine = TypeInferenceEngine::new();

        engine.analyze_schema_facts(&schema_facts)?;
        assert!(!engine.try_needs_conversion(TEST_COLUMN, &InferredType::Integer)?);
        assert!(engine.try_needs_conversion(TEST_COLUMN, &InferredType::Float)?);
        Ok(())
    }

    #[test]
    fn schema_facts_report_missing_column_with_explicit_ownership() {
        let schema_facts = single_column_facts(TEST_COLUMN, InferredType::String);

        let result = schema_facts.column_type(TEST_MISSING_COLUMN);

        match result {
            Ok(found) => panic!("missing schema fact should fail, but found {found:?}"),
            Err(error) => {
                assert!(matches!(
                    &error,
                    TypeInferenceError::ColumnNotFound(column)
                        if column == TEST_MISSING_COLUMN
                ));
                assert!(error.to_string().contains("Schema fact"));
            }
        }
    }

    #[test]
    fn explicit_schema_fact_conversion_reports_missing_column() {
        let engine = TypeInferenceEngine::new();

        let result = engine.try_needs_conversion(TEST_MISSING_COLUMN, &InferredType::String);

        match result {
            Ok(needs_conversion) => {
                panic!("missing schema fact should fail, got {needs_conversion}")
            }
            Err(error) => assert!(matches!(
                &error,
                TypeInferenceError::ColumnNotFound(column)
                    if column == TEST_MISSING_COLUMN
            )),
        }
    }

    #[test]
    fn explicit_pipeline_analysis_preserves_required_types() -> Result<(), TypeInferenceError> {
        let mut node = Node::new(
            (TEST_NODE_ID).try_into().expect("valid fixture ID"),
            TEST_NODE_NAME,
        );
        node.add_transformation(transformation("Trim"));
        node.add_transformation(transformation("Round"));
        let mut disabled = transformation("DateDiff");
        disabled.enabled = false;
        node.add_transformation(disabled);
        let mut pipeline = Pipeline::new();
        pipeline.pipeline.push(node);

        let mut engine = TypeInferenceEngine::new();
        engine.analyze_pipeline(&pipeline)?;
        let requirements = engine.get_required_conversions(TEST_COLUMN);
        assert_eq!(requirements.len(), 2);
        assert!(requirements.contains(&InferredType::String));
        assert!(requirements.contains(&InferredType::Float));
        assert!(!requirements.contains(&InferredType::Date));
        assert_eq!(
            engine.get_required_conversions(TEST_MISSING_COLUMN).len(),
            0
        );
        Ok(())
    }

    #[test]
    fn polars_adapter_maps_datatypes_to_schema_facts() {
        assert_eq!(
            PolarsTypeAdapter::inferred_from_polars_type(&DataType::UInt16),
            InferredType::Integer
        );
        assert_eq!(
            PolarsTypeAdapter::inferred_from_polars_type(&DataType::Boolean),
            InferredType::Boolean
        );
    }

    #[test]
    fn polars_adapter_rejects_any_as_concrete_datatype() {
        let result = PolarsTypeAdapter::inferred_to_polars_type(&InferredType::Any);

        match result {
            Ok(data_type) => {
                panic!("Any is not a concrete Polars datatype, got {data_type:?}")
            }
            Err(error) => assert!(matches!(
                &error,
                TypeInferenceError::UnsupportedConversion(message)
                    if message.contains("Polars type adapter")
            )),
        }
    }

    #[test]
    fn conversion_planner_reports_incompatible_schema_fact_types() {
        let schema_facts = single_column_facts(TEST_BOOLEAN_COLUMN, InferredType::Boolean);
        let mut engine = TypeInferenceEngine::new();
        let analysis_result = engine.analyze_schema_facts(&schema_facts);
        assert!(
            analysis_result.is_ok(),
            "schema facts should analyze: {analysis_result:?}"
        );
        let mut node = Node::new(
            (TEST_NODE_ID).try_into().expect("valid fixture ID"),
            TEST_NODE_NAME,
        );
        node.add_transformation(Transformation::new(
            "Round",
            TEST_BOOLEAN_COLUMN,
            "round boolean",
        ));

        let result = engine.insert_conversions(&mut node);

        match result {
            Ok(messages) => {
                panic!("boolean to float conversion should fail, got {messages:?}")
            }
            Err(error) => assert!(matches!(
                &error,
                TypeInferenceError::TypeConflict { column, from, to }
                    if column == TEST_BOOLEAN_COLUMN
                        && from.contains("Boolean")
                        && to.contains("Float")
            )),
        }
    }

    #[test]
    fn automatic_conversion_uses_prior_output_type_and_preserves_index_ties(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::executor::materialization::NodeInput;
        use crate::executor::node_processor::{NodeProcessor, ProcessingContext};
        use polars::df;

        let mut engine = TypeInferenceEngine::new();
        engine.analyze_schema_facts(&single_column_facts(TEST_COLUMN, InferredType::Boolean))?;

        for (case, add_index, add_first) in [
            ("tied indices", 0, false),
            ("unsorted maximum index", u32::MAX, true),
        ] {
            let mut to_int = transformation("ToInt");
            to_int.index = 0;
            let mut add = transformation("Add");
            add.index = add_index;
            add.params = Some(HashMap::from([("value".to_string(), "2".to_string())]));
            let mut disabled = transformation("ToString");
            disabled.enabled = false;
            disabled.index = 0;

            let mut node = Node::new(
                (TEST_NODE_ID).try_into().expect("valid fixture ID"),
                TEST_NODE_NAME,
            );
            node.transformations = if add_first {
                vec![add, disabled, to_int]
            } else {
                vec![to_int, disabled, add]
            };
            let messages = engine.insert_conversions(&mut node)?;
            assert_eq!(
                messages.len(),
                1,
                "{case}: public insertion returns diagnostics"
            );

            assert!(
                node.transformations.iter().any(|transformation| {
                    transformation.type_name == TransformationType::ToFloat
                        && transformation.index == add_index
                }),
                "{case}: must insert a conversion after ToInt and before Add"
            );
            let input = df![TEST_COLUMN => &[true, false]]?;
            let result = NodeProcessor::process(
                &node,
                NodeInput::Materialized(input.into()),
                None,
                &ProcessingContext::default(),
            )?
            .primary
            .materialize()?;
            let values = result.column(TEST_COLUMN)?.f64()?;
            assert_eq!(values.get(0), Some(3.0), "{case}");
            assert_eq!(values.get(1), Some(2.0), "{case}");
        }

        Ok(())
    }

    #[test]
    fn pipeline_application_suppresses_only_unrequested_diagnostics(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df![TEST_COLUMN => &[true, false]]?;
        for verbose in [false, true] {
            let mut node = Node::new(
                (TEST_NODE_ID).try_into().expect("valid fixture ID"),
                TEST_NODE_NAME,
            );
            node.add_transformation(transformation("ToInt"));
            node.add_transformation(transformation("Add"));
            let mut pipeline = Pipeline::new();
            pipeline.pipeline.push(node);

            let messages = apply_type_inference(&mut pipeline, &input, verbose)?;
            let transformations = &pipeline.pipeline[0].transformations;
            assert_eq!(transformations.len(), 3);
            assert_eq!(transformations[0].type_name, TransformationType::ToInt);
            assert_eq!(transformations[1].type_name, TransformationType::ToFloat);
            assert_eq!(transformations[2].type_name, TransformationType::Add);
            assert_eq!(!messages.is_empty(), verbose);
        }

        Ok(())
    }

    #[test]
    fn dependent_nodes_infer_from_their_selected_upstream_schema(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df![TEST_COLUMN => &[true, false]]?;
        for (new_column, unmatched) in [(false, false), (true, false), (false, true)] {
            let mut upstream = Node::new(
                ("node_upstream").try_into().expect("valid fixture ID"),
                "Upstream",
            );
            let mut cast = transformation("ToInt");
            if new_column {
                cast.output_mode = crate::schema::OutputMode::NewColumn;
            }
            upstream.add_transformation(cast);
            let mut disabled = transformation("ToString");
            disabled.enabled = false;
            upstream.add_transformation(disabled);
            if unmatched {
                let mut split = transformation("ConditionalSplit");
                split.params = Some(HashMap::from([(
                    "where_clause".to_string(),
                    "value > 0".to_string(),
                )]));
                upstream.add_transformation(split);
            }

            let mut downstream = Node::new(
                ("node_downstream").try_into().expect("valid fixture ID"),
                "Downstream",
            );
            downstream.input_source = if unmatched {
                crate::InputSource::NodeUnmatched(upstream.id.clone())
            } else {
                crate::InputSource::Node(upstream.id.clone())
            };
            let column = if new_column {
                "value_ToInt"
            } else {
                TEST_COLUMN
            };
            downstream.add_transformation(Transformation::new("Add", column, "add two"));

            // Deliberately reverse authored order: execution follows dependencies.
            let mut pipeline = Pipeline::new();
            pipeline.pipeline = vec![downstream, upstream];
            apply_type_inference(&mut pipeline, &input, true)?;
            let transformations = &pipeline.pipeline[0].transformations;
            assert_eq!(transformations.len(), 2);
            assert_eq!(transformations[0].type_name, TransformationType::ToFloat);
            assert_eq!(transformations[0].column, column);
            assert_eq!(transformations[1].type_name, TransformationType::Add);
        }
        Ok(())
    }

    #[test]
    fn renamed_and_removed_columns_feed_same_node_and_downstream_branches(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::executor::materialization::NodeInput;
        use crate::executor::node_processor::{NodeProcessor, ProcessingContext};
        use polars::df;

        let input = df![
            "score" => &[7_i64, 8],
            "note" => &[" A ", " B "],
            "spare" => &["x", "y"],
        ]?;
        let mut source = Node::new(("source").try_into().expect("valid fixture ID"), "Source");
        let mut rename = Transformation::new("RenameColumn", "score", "rename score");
        rename.params = Some(HashMap::from([("new_name".into(), "renamed".into())]));
        rename.output_mode = crate::schema::OutputMode::CustomColumn("unused".into());
        source.add_transformation(rename);
        let mut remove = Transformation::new("RemoveColumn", "", "remove two columns");
        remove.params = Some(HashMap::from([(
            "columns".into(),
            r#"["note","spare"]"#.into(),
        )]));
        remove.output_mode = crate::schema::OutputMode::NewColumn;
        source.add_transformation(remove);
        source.add_transformation(Transformation::new("Trim", "renamed", "trim renamed"));

        let mut first = Node::new(
            ("first").try_into().expect("valid fixture ID"),
            "First branch",
        );
        first.input_source = crate::InputSource::Node(source.id.clone());
        first.add_transformation(Transformation::new("Trim", "renamed", "trim renamed"));
        let mut second = Node::new(
            ("second").try_into().expect("valid fixture ID"),
            "Second branch",
        );
        second.input_source = crate::InputSource::Node(source.id.clone());
        let mut add = Transformation::new("Add", "renamed", "add two");
        add.params = Some(HashMap::from([("value".into(), "2".into())]));
        second.add_transformation(add);

        // Reverse dependency order to ensure both branches inherit the source
        // output, not the original input or a sibling's conversion.
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![first, second, source];
        apply_type_inference(&mut pipeline, &input, false)?;
        let ctx = ProcessingContext::default();
        let upstream = NodeProcessor::process(
            &pipeline.pipeline[2],
            NodeInput::Materialized(input.into()),
            None,
            &ctx,
        )?
        .primary
        .materialize()?;
        assert_eq!(upstream.width(), 1);
        let upstream_values = upstream.column("renamed")?.str()?;
        assert_eq!(
            (upstream_values.get(0), upstream_values.get(1)),
            (Some("7"), Some("8"))
        );
        let first_output = NodeProcessor::process(
            &pipeline.pipeline[0],
            NodeInput::Materialized(upstream.clone()),
            None,
            &ctx,
        )?
        .primary
        .materialize()?;
        let first_values = first_output.column("renamed")?.str()?;
        assert_eq!(
            (first_values.get(0), first_values.get(1)),
            (Some("7"), Some("8"))
        );
        let second_output = NodeProcessor::process(
            &pipeline.pipeline[1],
            NodeInput::Materialized(upstream),
            None,
            &ctx,
        )?
        .primary
        .materialize()?;
        assert_eq!(
            second_output
                .column("renamed")?
                .f64()?
                .into_no_null_iter()
                .collect::<Vec<_>>(),
            [9.0, 10.0]
        );
        Ok(())
    }

    #[test]
    fn removed_and_unprovable_schema_columns_never_reuse_input_facts(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df!["score" => &[7_i64], "note" => &[" A "]]?;
        for (name, params, missing_column) in [
            (
                "RemoveColumn",
                Some(HashMap::from([("columns".into(), r#"["note"]"#.into())])),
                "note",
            ),
            (
                "RenameColumn",
                Some(HashMap::from([("new_name".into(), "renamed".into())])),
                "score",
            ),
        ] {
            let mut source = Node::new(("source").try_into().expect("valid fixture ID"), "Source");
            let mut change = Transformation::new(name, missing_column, "change schema");
            change.params = params;
            source.add_transformation(change);
            let mut dependent = Node::new(
                ("dependent").try_into().expect("valid fixture ID"),
                "Dependent",
            );
            dependent.input_source = crate::InputSource::Node(source.id.clone());
            dependent.add_transformation(Transformation::new(
                "Trim",
                missing_column,
                "trim removed",
            ));
            let mut pipeline = Pipeline::new();
            pipeline.pipeline = vec![dependent, source];
            assert!(matches!(
                apply_type_inference(&mut pipeline, &input, false),
                Err(TypeInferenceError::ColumnNotFound(column)) if column == missing_column
            ));
        }

        // A rename without `new_name` hides the output schema (`validate` and execution reject
        // the node itself); inference must not reuse the input facts, but it also must not fail
        // the pipeline: it skips the node and plans no conversion.
        let mut source = Node::new(
            ("source").try_into().expect("valid fixture ID"),
            "Unknown rename",
        );
        source.add_transformation(Transformation::new(
            "RenameColumn",
            "score",
            "missing new name",
        ));
        let mut dependent = Node::new(
            ("dependent").try_into().expect("valid fixture ID"),
            "Dependent",
        );
        dependent.input_source = crate::InputSource::Node(source.id.clone());
        dependent.add_transformation(Transformation::new("Trim", "score", "trim unprovable"));
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![source, dependent];
        apply_type_inference(&mut pipeline, &input, false)?;
        assert_eq!(pipeline.pipeline[1].transformations.len(), 1);
        Ok(())
    }

    #[test]
    fn invalid_schema_parameters_and_rename_collisions_do_not_preserve_stale_types(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df!["score" => &[7_i64], "note" => &[" A "]]?;
        for (type_name, column, key, value) in [
            ("RenameColumn", "missing", "new_name", "renamed"),
            ("RenameColumn", "score", "new_name", "note"),
            ("RenameColumn", "score", "new_name", "  "),
            ("RemoveColumn", "", "columns", "not JSON"),
        ] {
            let mut node = Node::new(("source").try_into().expect("valid fixture ID"), "Source");
            let mut change = Transformation::new(type_name, column, "invalid schema change");
            change.params = Some(HashMap::from([(key.into(), value.into())]));
            node.add_transformation(change);
            node.add_transformation(Transformation::new("Trim", "score", "uses stale input"));
            let mut pipeline = Pipeline::new();
            pipeline.pipeline.push(node);
            assert!(
                matches!(
                    apply_type_inference(&mut pipeline, &input, false),
                    Err(TypeInferenceError::InvalidTransformation(_))
                ),
                "{type_name} {column} {key}={value}"
            );
        }
        Ok(())
    }

    #[test]
    fn join_output_without_proven_schema_skips_downstream_inference(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df![TEST_COLUMN => &[true, false]]?;
        let mut join = Node::new(("node_join").try_into().expect("valid fixture ID"), "Join");
        join.join_source = Some(crate::InputSource::Original);
        let mut join_transform = transformation("Join");
        join_transform.params = Some(HashMap::from([
            ("join_type".to_string(), "inner".to_string()),
            ("left_on".to_string(), r#"["value"]"#.to_string()),
            ("right_on".to_string(), r#"["value"]"#.to_string()),
        ]));
        join.add_transformation(join_transform);
        let mut downstream = Node::new(
            ("node_downstream").try_into().expect("valid fixture ID"),
            "Downstream",
        );
        downstream.input_source = crate::InputSource::Node(join.id.clone());
        downstream.add_transformation(transformation("Add"));
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![join, downstream];

        // The flag must not fail a pipeline that runs without it; no conversion is planned
        // because the join output has no statically provable schema.
        apply_type_inference(&mut pipeline, &input, false)?;
        assert_eq!(pipeline.pipeline[1].transformations.len(), 1);
        assert_eq!(
            pipeline.pipeline[1].transformations[0].type_name.as_str(),
            "Add"
        );
        let messages = apply_type_inference(&mut pipeline, &input, true)?;
        assert!(
            messages
                .iter()
                .any(|message| message
                    .contains("Skipping type inference for node 'node_downstream'")),
            "{messages:?}"
        );
        Ok(())
    }

    #[test]
    fn count_alias_does_not_change_the_original_column_type(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use polars::df;

        let input = df![TEST_COLUMN => &[true, false]]?;
        let mut upstream = Node::new(
            ("node_upstream").try_into().expect("valid fixture ID"),
            "Count",
        );
        let mut count = transformation("Count");
        count.params = Some(HashMap::from([("alias".to_string(), "total".to_string())]));
        upstream.add_transformation(count);
        let mut downstream = Node::new(
            ("node_downstream").try_into().expect("valid fixture ID"),
            "Downstream",
        );
        downstream.input_source = crate::InputSource::Node(upstream.id.clone());
        downstream.add_transformation(transformation("Add"));
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = vec![upstream, downstream];

        assert!(matches!(
            apply_type_inference(&mut pipeline, &input, false),
            Err(TypeInferenceError::TypeConflict { column, .. })
                if column == TEST_COLUMN
        ));

        pipeline.pipeline[1].transformations[0].column = "total".to_string();
        apply_type_inference(&mut pipeline, &input, false)?;
        let transformations = &pipeline.pipeline[1].transformations;
        assert_eq!(transformations[0].type_name, TransformationType::ToFloat);
        assert_eq!(transformations[0].column, "total");
        assert_eq!(transformations[1].type_name, TransformationType::Add);
        Ok(())
    }

    #[test]
    fn injected_type_inference_provider_controls_required_type() {
        let semantics =
            crate::transformation_semantics::test_support::RejectingTransformationSemantics::new(
                TransformationType::Trim,
            );
        let transformation = transformation("Trim");

        assert_eq!(
            TypeInferenceEngine::infer_transformation_type_with(&transformation, &semantics),
            InferredType::Boolean
        );
        assert_eq!(
            TypeInferenceEngine::infer_transformation_type(&transformation),
            InferredType::String
        );
    }
}
