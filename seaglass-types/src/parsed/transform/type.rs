//! TransformationType enum covering all registered transformation types.
//!
//! Replaces `type_name: String` in `Transformation`. Unknown type names
//! deserialize to `Custom(String)` instead of failing, supporting plugins
//! and future additions without code changes.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Enum covering all registered transformation types.
///
/// Organized by category matching `TransformationCategory`:
/// String, Numeric, DateTime, Data, Conditional, Regex, DataType.
/// Default is Custom("") to support #[derive(Default)] on Transformation.
/// Construction through TransformationType::from_str() is the intended path.
impl Default for TransformationType {
    fn default() -> Self {
        Self::Custom(String::new())
    }
}

macro_rules! transformation_types {
    ($($variant:ident),+ $(,)?) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub enum TransformationType {
            $($variant,)+
            /// Plugin-provided or future transformation types.
            Custom(String),
        }

        impl TransformationType {
            /// Every named type, from the same declaration that defines the enum.
            pub const BUILTINS: &'static [Self] = &[$(Self::$variant,)+];
        }
    };
}

transformation_types!(
    Replace, Trim, UpperCase, LowerCase, Capitalize, Substring, Concatenate, Split,
    Length, Contains, StartsWith, EndsWith, NormalizeWhitespace, RemoveNonAlphanumeric,
    PadLeft, PadRight,
    Round, Ceil, Floor, Abs, Add, Subtract, Multiply, Divide, Mod, Power, Sqrt, Log,
    FormatDate, ParseDate, DateDiff, AddDays, SubtractDays, ExtractYear, ExtractMonth,
    ExtractDay, ExtractHour, ExtractMinute, ExtractQuarter, ExtractWeekday,
    Filter, Sort, Deduplicate, Export, SqlQuery, Aggregate, ComputedColumn, Join,
    ConditionalSplit, Sum, Count, Average, Min, Max, GroupBy,
    RenameColumn, RemoveColumn, ReorderColumns, FillNull,
    ConditionalReplace, ConditionalCast, ConditionalNull, ConditionalTransform,
    ValueMap, ValueMapExpr, Mapping,
    RegexReplace, RegexExtract, RegexValidate,
    ToString, ToInt, ToFloat, ToBoolean, ToDate, ToDateTime,
);

impl TransformationType {
    /// Returns the canonical string name for this transformation type.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Replace => "Replace",
            Self::Trim => "Trim",
            Self::UpperCase => "UpperCase",
            Self::LowerCase => "LowerCase",
            Self::Capitalize => "Capitalize",
            Self::Substring => "Substring",
            Self::Concatenate => "Concatenate",
            Self::Split => "Split",
            Self::Length => "Length",
            Self::Contains => "Contains",
            Self::StartsWith => "StartsWith",
            Self::EndsWith => "EndsWith",
            Self::NormalizeWhitespace => "NormalizeWhitespace",
            Self::RemoveNonAlphanumeric => "RemoveNonAlphanumeric",
            Self::PadLeft => "PadLeft",
            Self::PadRight => "PadRight",
            Self::Round => "Round",
            Self::Ceil => "Ceil",
            Self::Floor => "Floor",
            Self::Abs => "Abs",
            Self::Add => "Add",
            Self::Subtract => "Subtract",
            Self::Multiply => "Multiply",
            Self::Divide => "Divide",
            Self::Mod => "Mod",
            Self::Power => "Power",
            Self::Sqrt => "Sqrt",
            Self::Log => "Log",
            Self::FormatDate => "FormatDate",
            Self::ParseDate => "ParseDate",
            Self::DateDiff => "DateDiff",
            Self::AddDays => "AddDays",
            Self::SubtractDays => "SubtractDays",
            Self::ExtractYear => "ExtractYear",
            Self::ExtractMonth => "ExtractMonth",
            Self::ExtractDay => "ExtractDay",
            Self::ExtractHour => "ExtractHour",
            Self::ExtractMinute => "ExtractMinute",
            Self::ExtractQuarter => "ExtractQuarter",
            Self::ExtractWeekday => "ExtractWeekday",
            Self::Filter => "Filter",
            Self::Sort => "Sort",
            Self::Deduplicate => "Deduplicate",
            Self::Export => "Export",
            Self::SqlQuery => "SqlQuery",
            Self::Aggregate => "Aggregate",
            Self::ComputedColumn => "ComputedColumn",
            Self::Join => "Join",
            Self::ConditionalSplit => "ConditionalSplit",
            Self::Sum => "Sum",
            Self::Count => "Count",
            Self::Average => "Average",
            Self::Min => "Min",
            Self::Max => "Max",
            Self::GroupBy => "GroupBy",
            Self::RenameColumn => "RenameColumn",
            Self::RemoveColumn => "RemoveColumn",
            Self::ReorderColumns => "ReorderColumns",
            Self::FillNull => "FillNull",
            Self::ConditionalReplace => "ConditionalReplace",
            Self::ConditionalCast => "ConditionalCast",
            Self::ConditionalNull => "ConditionalNull",
            Self::ConditionalTransform => "ConditionalTransform",
            Self::ValueMap => "ValueMap",
            Self::ValueMapExpr => "ValueMapExpr",
            Self::Mapping => "Mapping",
            Self::RegexReplace => "RegexReplace",
            Self::RegexExtract => "RegexExtract",
            Self::RegexValidate => "RegexValidate",
            Self::ToString => "ToString",
            Self::ToInt => "ToInt",
            Self::ToFloat => "ToFloat",
            Self::ToBoolean => "ToBoolean",
            Self::ToDate => "ToDate",
            Self::ToDateTime => "ToDateTime",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Returns true for whole-DataFrame operations, including aggregates that read a source column.
    pub fn is_data_operation(&self) -> bool {
        matches!(
            self,
            Self::Filter
                | Self::Sort
                | Self::Deduplicate
                | Self::Export
                | Self::SqlQuery
                | Self::Aggregate
                | Self::ComputedColumn
                | Self::Join
                | Self::ConditionalSplit
                | Self::Sum
                | Self::Count
                | Self::Average
                | Self::Min
                | Self::Max
                | Self::GroupBy
        )
    }

    /// Whether creating this transform needs an input column selected.
    /// Aggregates operate on rows, but still read a source column. `RemoveColumn` and
    /// `ReorderColumns` take their column lists from params and act on the whole dataset, so
    /// a blank or `*` column is their normal shape.
    pub fn requires_source_column(&self) -> bool {
        if matches!(self, Self::RemoveColumn | Self::ReorderColumns) {
            return false;
        }
        !self.is_data_operation()
            || matches!(self, Self::Sum | Self::Count | Self::Average | Self::Min | Self::Max)
    }

    /// Whether this transform reshapes rows or the whole frame, so it cannot be nested
    /// inside a column-scoped conditional expression.
    pub fn is_frame_shaping(&self) -> bool {
        self.is_data_operation() || self.is_executor_managed() || self.is_external()
    }

    /// Returns true if this transform is handled by executor special-case code
    /// rather than the global transformation registry.
    ///
    /// These transforms cannot express their logic as a single Polars `Expr`
    /// (they reshape the DataFrame, produce multiple outputs, or require I/O).
    pub fn is_executor_managed(&self) -> bool {
        matches!(
            self,
            Self::Export
                | Self::ConditionalSplit
                | Self::RenameColumn
                | Self::RemoveColumn
                | Self::ReorderColumns
        )
    }

    /// Returns true if this transform is registered by an external crate
    /// (not by the default init path in seaglass-transformations).
    ///
    /// ValueMap and Mapping require `seaglass-mapping` to call
    /// `register_mapping_transformations()` before use.
    pub fn is_external(&self) -> bool {
        matches!(self, Self::ValueMap | Self::Mapping)
    }
}

impl FromStr for TransformationType {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "Replace" => Self::Replace,
            "Trim" => Self::Trim,
            "UpperCase" => Self::UpperCase,
            "LowerCase" => Self::LowerCase,
            "Capitalize" => Self::Capitalize,
            "Substring" => Self::Substring,
            "Concatenate" => Self::Concatenate,
            "Split" => Self::Split,
            "Length" => Self::Length,
            "Contains" => Self::Contains,
            "StartsWith" => Self::StartsWith,
            "EndsWith" => Self::EndsWith,
            "NormalizeWhitespace" => Self::NormalizeWhitespace,
            "RemoveNonAlphanumeric" => Self::RemoveNonAlphanumeric,
            "PadLeft" => Self::PadLeft,
            "PadRight" => Self::PadRight,
            "Round" => Self::Round,
            "Ceil" => Self::Ceil,
            "Floor" => Self::Floor,
            "Abs" => Self::Abs,
            "Add" => Self::Add,
            "Subtract" => Self::Subtract,
            "Multiply" => Self::Multiply,
            "Divide" => Self::Divide,
            "Mod" => Self::Mod,
            "Power" => Self::Power,
            "Sqrt" => Self::Sqrt,
            "Log" => Self::Log,
            "FormatDate" => Self::FormatDate,
            "ParseDate" => Self::ParseDate,
            "DateDiff" => Self::DateDiff,
            "AddDays" => Self::AddDays,
            "SubtractDays" => Self::SubtractDays,
            "ExtractYear" => Self::ExtractYear,
            "ExtractMonth" => Self::ExtractMonth,
            "ExtractDay" => Self::ExtractDay,
            "ExtractHour" => Self::ExtractHour,
            "ExtractMinute" => Self::ExtractMinute,
            "ExtractQuarter" => Self::ExtractQuarter,
            "ExtractWeekday" => Self::ExtractWeekday,
            "Filter" => Self::Filter,
            "Sort" => Self::Sort,
            "Deduplicate" => Self::Deduplicate,
            "Export" => Self::Export,
            "SqlQuery" => Self::SqlQuery,
            "Aggregate" => Self::Aggregate,
            "ComputedColumn" => Self::ComputedColumn,
            "Join" => Self::Join,
            "ConditionalSplit" => Self::ConditionalSplit,
            "Sum" => Self::Sum,
            "Count" => Self::Count,
            "Average" => Self::Average,
            "Min" => Self::Min,
            "Max" => Self::Max,
            "GroupBy" => Self::GroupBy,
            "RenameColumn" => Self::RenameColumn,
            "RemoveColumn" => Self::RemoveColumn,
            "ReorderColumns" => Self::ReorderColumns,
            "FillNull" => Self::FillNull,
            "ConditionalReplace" => Self::ConditionalReplace,
            "ConditionalCast" => Self::ConditionalCast,
            "ConditionalNull" => Self::ConditionalNull,
            "ConditionalTransform" => Self::ConditionalTransform,
            "ValueMap" => Self::ValueMap,
            "ValueMapExpr" => Self::ValueMapExpr,
            "Mapping" => Self::Mapping,
            "RegexReplace" => Self::RegexReplace,
            "RegexExtract" => Self::RegexExtract,
            "RegexValidate" => Self::RegexValidate,
            "ToString" => Self::ToString,
            "ToInt" => Self::ToInt,
            "ToFloat" => Self::ToFloat,
            "ToBoolean" => Self::ToBoolean,
            "ToDate" => Self::ToDate,
            "ToDateTime" => Self::ToDateTime,
            other => Self::Custom(other.to_string()),
        })
    }
}

impl fmt::Display for TransformationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Serde: serialize as the canonical string name.
impl Serialize for TransformationType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Serde: deserialize from string, unknown values become Custom.
impl<'de> Deserialize<'de> for TransformationType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        // FromStr is infallible for TransformationType (Err = Infallible)
        let parsed: Result<Self, std::convert::Infallible> = s.parse();
        match parsed {
            Ok(transformation_type) => Ok(transformation_type),
            Err(never) => match never {},
        }
    }
}
