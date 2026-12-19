//! Pure semantic descriptions for durable transformation types.
//!
//! This module owns non-execution transformation behavior used by inference,
//! logical lowering, streaming checks, and column tracking. It performs no I/O,
//! no registry mutation, no clock reads, and no DataFrame execution.
//!
//! r[impl transformations.trait-seams.semantic-provider]
//! r[impl transformations.trait-seams.semantic-provider.consumers]
//! r[verify transformations.trait-seams.semantic-provider.builtin-parity]
//! r[verify transformations.trait-seams.semantic-provider.fail-closed]

use crate::schema::Transformation;
use crate::type_inference::InferredType;
use seaglass_types::parsed::TransformationType;
use thiserror::Error;

const NO_REQUIRED_PARAMS: &[&str] = &[];
const REPLACE_REQUIRED_PARAMS: &[&str] = &["from", "to"];
const CONCATENATE_REQUIRED_PARAMS: &[&str] = &["other_column"];
const VALUE_MAP_EXPR_REQUIRED_PARAMS: &[&str] = &["expression"];

/// Transformation semantic lookup failed for a required decision.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransformationSemanticsError {
    /// No semantic entry exists for this transformation type.
    #[error("missing transformation semantics for '{type_name}'")]
    Missing { type_name: String },
}

/// Logical operation family used by logical IR lowering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalSemanticKind {
    Filter,
    Aggregate,
    Join,
    Sort,
    Expression,
}

/// Column-set effect used by column tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnSetEffect {
    PreservesColumns,
    MayProduceColumn,
}

/// Lazy execution shape used by query planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LazyExecutionShape {
    ColumnOperation,
    RowOperation,
    /// In-order executor-owned schema mutation or sink side effect.
    ExecutorManaged,
    PostExecution,
}

/// Streaming compatibility decision for a transformation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingCompatibility {
    Compatible,
    RequiresFullDataset { reason: &'static str },
}

impl StreamingCompatibility {
    /// Return whether this semantic decision permits streaming execution.
    pub const fn is_compatible(self) -> bool {
        matches!(self, Self::Compatible)
    }

    /// Return a stable human-readable reason when streaming is not supported.
    pub const fn reason(self) -> Option<&'static str> {
        match self {
            Self::Compatible => None,
            Self::RequiresFullDataset { reason } => Some(reason),
        }
    }
}

/// Pure semantic query surface for transformation behavior.
pub trait TransformationSemantics {
    /// Required input type for the transformation.
    fn required_input_type(&self, transformation: &Transformation) -> InferredType;

    /// Output type for the transformation.
    fn output_type(&self, transformation: &Transformation) -> InferredType;

    /// Streaming compatibility decision.
    fn streaming_compatibility(
        &self,
        transformation_type: &TransformationType,
    ) -> StreamingCompatibility;

    /// Logical lowering family.
    fn logical_kind(&self, transformation_type: &TransformationType) -> LogicalSemanticKind;

    /// Column-set effect used by column tracking.
    fn column_set_effect(&self, transformation_type: &TransformationType) -> ColumnSetEffect;

    /// Lazy execution shape used by query planning.
    fn lazy_execution_shape(&self, transformation_type: &TransformationType) -> LazyExecutionShape;

    /// Required parameters for validation.
    fn required_params(&self, transformation_type: &TransformationType) -> &'static [&'static str];

    /// Require an explicit semantic entry for fail-closed callers.
    fn require_entry(
        &self,
        transformation_type: &TransformationType,
    ) -> Result<(), TransformationSemanticsError>;
}

/// Built-in semantic registry for durable transformation types.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltinTransformationSemantics;

impl BuiltinTransformationSemantics {
    pub const fn new() -> Self {
        Self
    }
}

impl TransformationSemantics for BuiltinTransformationSemantics {
    fn required_input_type(&self, transformation: &Transformation) -> InferredType {
        match transformation.type_name {
            TransformationType::UpperCase
            | TransformationType::LowerCase
            | TransformationType::Capitalize
            | TransformationType::Trim
            | TransformationType::Replace
            | TransformationType::RegexReplace
            | TransformationType::Concatenate
            | TransformationType::Substring
            | TransformationType::NormalizeWhitespace
            | TransformationType::RemoveNonAlphanumeric
            | TransformationType::Split
            | TransformationType::Length
            | TransformationType::PadLeft
            | TransformationType::PadRight
            | TransformationType::Contains
            | TransformationType::StartsWith
            | TransformationType::EndsWith
            | TransformationType::RegexExtract
            | TransformationType::RegexValidate
            | TransformationType::ParseDate => InferredType::String,
            TransformationType::Add
            | TransformationType::Subtract
            | TransformationType::Multiply
            | TransformationType::Divide
            | TransformationType::Power
            | TransformationType::Sqrt
            | TransformationType::Abs
            | TransformationType::Round
            | TransformationType::Floor
            | TransformationType::Ceil
            | TransformationType::Log
            | TransformationType::Mod => InferredType::Float,
            TransformationType::ExtractYear
            | TransformationType::ExtractMonth
            | TransformationType::ExtractDay
            | TransformationType::ExtractHour
            | TransformationType::ExtractMinute
            | TransformationType::ExtractWeekday
            | TransformationType::ExtractQuarter
            | TransformationType::FormatDate
            | TransformationType::DateDiff
            | TransformationType::AddDays
            | TransformationType::SubtractDays => InferredType::Date,
            TransformationType::ToInt
            | TransformationType::ToFloat
            | TransformationType::ToString
            | TransformationType::ToBoolean
            | TransformationType::ToDate
            | TransformationType::ToDateTime
            | TransformationType::ConditionalReplace
            | TransformationType::ConditionalTransform
            | TransformationType::ConditionalCast
            | TransformationType::ConditionalNull
            | TransformationType::FillNull
            | TransformationType::Filter
            | TransformationType::Sort
            | TransformationType::Deduplicate
            | TransformationType::Export
            | TransformationType::SqlQuery
            | TransformationType::Aggregate
            | TransformationType::ComputedColumn
            | TransformationType::Join
            | TransformationType::ConditionalSplit
            | TransformationType::Sum
            | TransformationType::Count
            | TransformationType::Average
            | TransformationType::Min
            | TransformationType::Max
            | TransformationType::GroupBy
            | TransformationType::RenameColumn
            | TransformationType::RemoveColumn
            | TransformationType::ReorderColumns
            | TransformationType::ValueMap
            | TransformationType::ValueMapExpr
            | TransformationType::Mapping
            | TransformationType::Custom(_) => InferredType::Any,
        }
    }

    fn output_type(&self, transformation: &Transformation) -> InferredType {
        match transformation.type_name {
            TransformationType::ToInt => InferredType::Integer,
            TransformationType::ToFloat => InferredType::Float,
            TransformationType::ToString => InferredType::String,
            TransformationType::ToBoolean => InferredType::Boolean,
            TransformationType::ToDate | TransformationType::ParseDate => InferredType::Date,
            TransformationType::ToDateTime => InferredType::Datetime,
            TransformationType::Add
            | TransformationType::Subtract
            | TransformationType::Multiply
            | TransformationType::Divide
            | TransformationType::Power
            | TransformationType::Sqrt
            | TransformationType::Abs
            | TransformationType::Round
            | TransformationType::Floor
            | TransformationType::Ceil
            | TransformationType::Log
            | TransformationType::Mod => InferredType::Float,
            TransformationType::ExtractYear
            | TransformationType::ExtractMonth
            | TransformationType::ExtractDay
            | TransformationType::ExtractHour
            | TransformationType::ExtractMinute
            | TransformationType::ExtractWeekday
            | TransformationType::ExtractQuarter => InferredType::Integer,
            TransformationType::UpperCase
            | TransformationType::LowerCase
            | TransformationType::Capitalize
            | TransformationType::Trim
            | TransformationType::Replace
            | TransformationType::RegexReplace
            | TransformationType::Concatenate
            | TransformationType::Substring
            | TransformationType::NormalizeWhitespace
            | TransformationType::RemoveNonAlphanumeric
            | TransformationType::Split
            | TransformationType::PadLeft
            | TransformationType::PadRight
            | TransformationType::RegexExtract
            | TransformationType::FormatDate => InferredType::String,
            TransformationType::Length
            | TransformationType::DateDiff
            | TransformationType::Count => InferredType::Integer,
            TransformationType::Contains
            | TransformationType::StartsWith
            | TransformationType::EndsWith
            | TransformationType::RegexValidate => InferredType::Boolean,
            TransformationType::ConditionalCast => conditional_cast_output_type(transformation),
            _ => InferredType::Any,
        }
    }

    fn streaming_compatibility(
        &self,
        transformation_type: &TransformationType,
    ) -> StreamingCompatibility {
        if transformation_type.as_str() == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME {
            return StreamingCompatibility::RequiresFullDataset {
                reason: "ProviderTransform requires bounded in-memory execution",
            };
        }
        match transformation_type {
            TransformationType::Sort => StreamingCompatibility::RequiresFullDataset {
                reason: "sort needs all rows before producing output",
            },
            TransformationType::Deduplicate => StreamingCompatibility::RequiresFullDataset {
                reason: "deduplicate needs all rows to find duplicates",
            },
            TransformationType::Export => StreamingCompatibility::RequiresFullDataset {
                reason: "export publishes one file per run, so it needs the whole dataset",
            },
            TransformationType::Aggregate
            | TransformationType::GroupBy
            | TransformationType::Sum
            | TransformationType::Count
            | TransformationType::Average
            | TransformationType::Min
            | TransformationType::Max => StreamingCompatibility::RequiresFullDataset {
                reason: "aggregate transformation needs the full dataset",
            },
            _ => StreamingCompatibility::Compatible,
        }
    }

    fn logical_kind(&self, transformation_type: &TransformationType) -> LogicalSemanticKind {
        match transformation_type {
            TransformationType::Filter => LogicalSemanticKind::Filter,
            TransformationType::Aggregate
            | TransformationType::Sum
            | TransformationType::Count
            | TransformationType::Average
            | TransformationType::Min
            | TransformationType::Max
            | TransformationType::GroupBy => LogicalSemanticKind::Aggregate,
            TransformationType::Join => LogicalSemanticKind::Join,
            TransformationType::Sort => LogicalSemanticKind::Sort,
            _ => LogicalSemanticKind::Expression,
        }
    }

    fn column_set_effect(&self, transformation_type: &TransformationType) -> ColumnSetEffect {
        match transformation_type {
            TransformationType::Filter
            | TransformationType::Sort
            | TransformationType::Deduplicate => ColumnSetEffect::PreservesColumns,
            _ => ColumnSetEffect::MayProduceColumn,
        }
    }

    fn lazy_execution_shape(&self, transformation_type: &TransformationType) -> LazyExecutionShape {
        if matches!(transformation_type, TransformationType::ConditionalSplit) {
            return LazyExecutionShape::PostExecution;
        }
        if transformation_type.is_executor_managed()
            || transformation_type.as_str()
                == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME
        {
            return LazyExecutionShape::ExecutorManaged;
        }
        match transformation_type {
            TransformationType::Filter
            | TransformationType::Sort
            | TransformationType::Deduplicate
            | TransformationType::SqlQuery
            | TransformationType::Aggregate
            | TransformationType::Sum
            | TransformationType::Count
            | TransformationType::Average
            | TransformationType::Min
            | TransformationType::Max
            | TransformationType::GroupBy => LazyExecutionShape::RowOperation,
            _ => LazyExecutionShape::ColumnOperation,
        }
    }

    // Hand-listed rather than read from registry `required`: Sort accepts legacy
    // `by`/`descending`, a cross Join has no keys, and Filter may use `where_clause`.
    fn required_params(&self, transformation_type: &TransformationType) -> &'static [&'static str] {
        match transformation_type {
            TransformationType::Replace => REPLACE_REQUIRED_PARAMS,
            TransformationType::Concatenate => CONCATENATE_REQUIRED_PARAMS,
            TransformationType::ValueMapExpr => VALUE_MAP_EXPR_REQUIRED_PARAMS,
            _ => NO_REQUIRED_PARAMS,
        }
    }

    fn require_entry(
        &self,
        transformation_type: &TransformationType,
    ) -> Result<(), TransformationSemanticsError> {
        match transformation_type {
            TransformationType::Custom(type_name)
                if type_name == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME =>
            {
                Ok(())
            }
            TransformationType::Custom(type_name) => Err(TransformationSemanticsError::Missing {
                type_name: type_name.clone(),
            }),
            _ => Ok(()),
        }
    }
}

fn conditional_cast_output_type(transformation: &Transformation) -> InferredType {
    transformation
        .params
        .as_ref()
        .and_then(|params| params.get("target"))
        .map_or(InferredType::Any, |target| match target.as_str() {
            "int" => InferredType::Integer,
            "float" => InferredType::Float,
            "string" => InferredType::String,
            "bool" => InferredType::Boolean,
            _ => InferredType::Any,
        })
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    const TEST_REJECTION_REASON: &str = "test semantics rejected transformation";
    const TEST_REQUIRED_PARAMS: &[&str] = &["semantic_test_required"];

    #[derive(Debug, Clone)]
    pub(crate) struct RejectingTransformationSemantics {
        rejected_type: TransformationType,
        builtin: BuiltinTransformationSemantics,
    }

    impl RejectingTransformationSemantics {
        pub(crate) const fn new(rejected_type: TransformationType) -> Self {
            Self {
                rejected_type,
                builtin: BuiltinTransformationSemantics::new(),
            }
        }

        fn rejects(&self, transformation_type: &TransformationType) -> bool {
            transformation_type == &self.rejected_type
        }
    }

    impl TransformationSemantics for RejectingTransformationSemantics {
        fn required_input_type(&self, transformation: &Transformation) -> InferredType {
            if self.rejects(&transformation.type_name) {
                return InferredType::Boolean;
            }
            self.builtin.required_input_type(transformation)
        }

        fn output_type(&self, transformation: &Transformation) -> InferredType {
            if self.rejects(&transformation.type_name) {
                return InferredType::String;
            }
            self.builtin.output_type(transformation)
        }

        fn streaming_compatibility(
            &self,
            transformation_type: &TransformationType,
        ) -> StreamingCompatibility {
            if self.rejects(transformation_type) {
                return StreamingCompatibility::RequiresFullDataset {
                    reason: TEST_REJECTION_REASON,
                };
            }
            self.builtin.streaming_compatibility(transformation_type)
        }

        fn logical_kind(&self, transformation_type: &TransformationType) -> LogicalSemanticKind {
            if self.rejects(transformation_type) {
                return LogicalSemanticKind::Sort;
            }
            self.builtin.logical_kind(transformation_type)
        }

        fn column_set_effect(&self, transformation_type: &TransformationType) -> ColumnSetEffect {
            if self.rejects(transformation_type) {
                return ColumnSetEffect::PreservesColumns;
            }
            self.builtin.column_set_effect(transformation_type)
        }

        fn lazy_execution_shape(
            &self,
            transformation_type: &TransformationType,
        ) -> LazyExecutionShape {
            if self.rejects(transformation_type) {
                return LazyExecutionShape::PostExecution;
            }
            self.builtin.lazy_execution_shape(transformation_type)
        }

        fn required_params(
            &self,
            transformation_type: &TransformationType,
        ) -> &'static [&'static str] {
            if self.rejects(transformation_type) {
                return TEST_REQUIRED_PARAMS;
            }
            self.builtin.required_params(transformation_type)
        }

        fn require_entry(
            &self,
            transformation_type: &TransformationType,
        ) -> Result<(), TransformationSemanticsError> {
            if self.rejects(transformation_type) {
                return Err(TransformationSemanticsError::Missing {
                    type_name: transformation_type.as_str().to_string(),
                });
            }
            self.builtin.require_entry(transformation_type)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Transformation;

    fn transform(type_name: TransformationType) -> Transformation {
        Transformation {
            type_name,
            column: "value".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn semantics_cover_representative_families() {
        let semantics = BuiltinTransformationSemantics::new();

        assert_eq!(
            semantics.required_input_type(&transform(TransformationType::UpperCase)),
            InferredType::String
        );
        assert_eq!(
            semantics.output_type(&transform(TransformationType::ToInt)),
            InferredType::Integer
        );
        assert_eq!(
            semantics.logical_kind(&TransformationType::Filter),
            LogicalSemanticKind::Filter
        );
        assert_eq!(
            semantics.column_set_effect(&TransformationType::Deduplicate),
            ColumnSetEffect::PreservesColumns
        );
        assert_eq!(
            semantics.lazy_execution_shape(&TransformationType::SqlQuery),
            LazyExecutionShape::RowOperation
        );
        assert_eq!(
            semantics.required_params(&TransformationType::Replace),
            REPLACE_REQUIRED_PARAMS
        );
        assert!(!semantics
            .streaming_compatibility(&TransformationType::Sort)
            .is_compatible());
    }

    #[test]
    fn required_semantic_lookup_fails_closed_for_custom_types() {
        let semantics = BuiltinTransformationSemantics::new();
        let missing = TransformationType::Custom("FutureTransform".to_string());

        let result = semantics.require_entry(&missing);

        assert!(matches!(
            result,
            Err(TransformationSemanticsError::Missing { type_name })
                if type_name == "FutureTransform"
        ));
    }
}
