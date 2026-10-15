use crate::schema::{Node, Pipeline, Transformation};
use crate::transformation_semantics::{BuiltinTransformationSemantics, TransformationSemantics};
use polars::prelude::{DataFrame, DataType, TimeUnit};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

// Tiger Style: Named constants for capacity hints and limits.
// These document typical expected sizes and prevent unbounded growth.

/// Default capacity for column requirements and actual types HashMap.
/// Based on typical DataFrame column counts (5-50 columns).
const INITIAL_COLUMN_CAPACITY: usize = 32;

/// Default capacity for column types per node analysis.
/// Most transformations work on a subset of columns.
const NODE_COLUMN_CAPACITY: usize = 16;

/// Default capacity for type conversion messages.
/// Usually fewer than 10 conversions needed per node.
const CONVERSION_MESSAGES_CAPACITY: usize = 10;

/// Default capacity for conversion insertions.
/// Most nodes need few type conversions.
const CONVERSIONS_TO_INSERT_CAPACITY: usize = 5;

/// Default capacity for all pipeline messages.
/// Based on typical number of type inference messages across all nodes.
const PIPELINE_MESSAGES_CAPACITY: usize = 20;

/// Type alias for conversion collection results
/// Simplifies the return type for conversion tracking
type ConversionResult = Result<(Vec<(u32, Transformation)>, Vec<String>), TypeInferenceError>;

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
            // Tiger Style: Use named constant for capacity hint
            column_requirements: HashMap::with_capacity(INITIAL_COLUMN_CAPACITY),
            actual_types: HashMap::with_capacity(INITIAL_COLUMN_CAPACITY),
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
        // Tiger Style: Use named constant for capacity hint
        let mut column_types: HashMap<String, InferredType> =
            HashMap::with_capacity(NODE_COLUMN_CAPACITY);

        // Process transformations in order - sort during iteration to avoid collection
        let mut enabled_transformations: Vec<&Transformation> =
            node.transformations.iter().filter(|t| t.enabled).collect();
        enabled_transformations.sort_by_key(|t| t.index);

        for transformation in &enabled_transformations {
            let required_type = Self::infer_transformation_type_with(transformation, semantics);
            let output_type = Self::get_transformation_output_type_with(transformation, semantics);

            // Record the requirement for this column
            if required_type != InferredType::Any {
                self.column_requirements
                    .entry(transformation.column.clone())
                    .or_default()
                    .insert(required_type);
            }

            // Update the column's type after this transformation
            if output_type != InferredType::Any {
                column_types.insert(transformation.column.clone(), output_type);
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

    /// Determine if a type conversion is needed, preserving the legacy unknown-column no-op.
    pub fn needs_conversion(&self, column: &str, target_type: &InferredType) -> bool {
        matches!(self.try_needs_conversion(column, target_type), Ok(true))
    }

    /// Determine if a type conversion is needed with explicit schema-fact failures.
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
    fn initialize_column_types(&self) -> HashMap<String, InferredType> {
        let mut current_column_types: HashMap<String, InferredType> =
            HashMap::with_capacity(self.actual_types.len().max(NODE_COLUMN_CAPACITY));

        for (column, inferred_type) in &self.actual_types {
            current_column_types.insert(column.clone(), inferred_type.clone());
        }

        current_column_types
    }

    /// Collect needed conversions using an explicit semantics provider.
    fn collect_needed_conversions_with_semantics<S>(
        &self,
        node: &Node,
        current_column_types: &HashMap<String, InferredType>,
        semantics: &S,
    ) -> ConversionResult
    where
        S: TransformationSemantics,
    {
        let mut messages = Vec::with_capacity(CONVERSION_MESSAGES_CAPACITY);
        let mut conversions_to_insert: Vec<(u32, Transformation)> =
            Vec::with_capacity(CONVERSIONS_TO_INSERT_CAPACITY);

        let mut enabled_transformations: Vec<&Transformation> =
            node.transformations.iter().filter(|t| t.enabled).collect();
        enabled_transformations.sort_by_key(|t| t.index);

        for transformation in enabled_transformations.iter() {
            let required_type = Self::infer_transformation_type_with(transformation, semantics);

            if required_type != InferredType::Any {
                if let Some(current_type) = current_column_types.get(&transformation.column) {
                    // Check for incompatible type conversion
                    if current_type != &required_type
                        && !current_type.can_convert_to(&required_type)
                    {
                        return Err(TypeInferenceError::TypeConflict {
                            column: transformation.column.clone(),
                            from: format!("{current_type:?}"),
                            to: format!("{required_type:?}"),
                        });
                    }

                    // Need to insert conversion if types differ
                    if current_type != &required_type {
                        if let Some(conversion) = Self::create_conversion_transformation(
                            &transformation.column,
                            &required_type,
                            0, // Index set later
                        ) {
                            messages.push(format!(
                                "Auto-inserting {} for column '{}' before {}",
                                conversion.type_name,
                                transformation.column,
                                transformation.type_name
                            ));
                            conversions_to_insert.push((transformation.index, conversion));
                        }
                    }
                }
            }
        }

        Ok((conversions_to_insert, messages))
    }

    /// Insert conversions and adjust transformation indices
    fn insert_and_reindex_conversions(
        node: &mut Node,
        conversions_to_insert: Vec<(u32, Transformation)>,
    ) {
        // Insert conversions with index adjustment
        for (target_index, mut conversion) in conversions_to_insert {
            for trans in node.transformations.iter_mut() {
                if trans.index >= target_index {
                    trans.index += 1;
                }
            }
            conversion.index = target_index;
            node.transformations.push(conversion);
        }

        // Sort and re-index for consecutive indices
        node.transformations.sort_by_key(|t| t.index);
        for (i, trans) in node.transformations.iter_mut().enumerate() {
            trans.index = i as u32;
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
        let current_column_types = self.initialize_column_types();
        let (conversions_to_insert, messages) =
            self.collect_needed_conversions_with_semantics(node, &current_column_types, semantics)?;

        Self::insert_and_reindex_conversions(node, conversions_to_insert);

        Ok(messages)
    }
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
    // Tiger Style: Use named constant for capacity hint
    let mut all_messages = Vec::with_capacity(PIPELINE_MESSAGES_CAPACITY);

    // Analyze input data types
    engine.analyze_input(input_df)?;

    // Analyze the entire pipeline
    engine.analyze_pipeline_with_semantics(pipeline, semantics)?;

    // Apply conversions to each node
    for node in &mut pipeline.pipeline {
        let messages = engine.insert_conversions_with_semantics(node, semantics)?;
        if verbose && !messages.is_empty() {
            all_messages.extend(messages);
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
    fn schema_fact_analysis_drives_conversion_decisions_without_polars_schema() {
        let schema_facts = single_column_facts(TEST_COLUMN, InferredType::Integer);
        let mut engine = TypeInferenceEngine::new();

        let result = engine.analyze_schema_facts(&schema_facts);

        assert!(result.is_ok(), "schema facts should analyze: {result:?}");
        assert!(!engine.needs_conversion(TEST_COLUMN, &InferredType::Integer));
        assert!(engine.needs_conversion(TEST_COLUMN, &InferredType::Float));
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
    fn compatibility_wrapper_keeps_unknown_column_noop() {
        let engine = TypeInferenceEngine::new();

        assert!(!engine.needs_conversion(TEST_MISSING_COLUMN, &InferredType::String));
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
        let mut node = Node::new(TEST_NODE_ID, TEST_NODE_NAME);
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
    fn injected_builtin_type_inference_matches_default_wrappers() {
        let semantics = BuiltinTransformationSemantics::new();
        let transformations = [
            transformation("UpperCase"),
            transformation("Add"),
            transformation("Filter"),
            transformation("Aggregate"),
            transformation("SqlQuery"),
            Transformation {
                type_name: TransformationType::Custom("PluginTransform".to_string()),
                column: TEST_COLUMN.to_string(),
                ..Default::default()
            },
        ];

        for transformation in transformations {
            assert_eq!(
                TypeInferenceEngine::infer_transformation_type(&transformation),
                TypeInferenceEngine::infer_transformation_type_with(&transformation, &semantics)
            );
            assert_eq!(
                TypeInferenceEngine::get_transformation_output_type(&transformation),
                TypeInferenceEngine::get_transformation_output_type_with(
                    &transformation,
                    &semantics,
                )
            );
        }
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
