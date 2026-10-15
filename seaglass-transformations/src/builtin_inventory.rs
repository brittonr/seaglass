//! Functional core: built-in transformation registration inventory.
//!
//! Native and WASM registries use this single owner list to keep registration
//! group order and parity explicit.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinTransformationGroup {
    String,
    Numeric,
    Datetime,
    Data,
    Conditional,
    Regex,
    Type,
}

pub const BUILTIN_TRANSFORMATION_GROUP_COUNT: usize = 7;

type BuiltinTransformationGroups = [BuiltinTransformationGroup; BUILTIN_TRANSFORMATION_GROUP_COUNT];

const BUILTIN_TRANSFORMATION_GROUPS: BuiltinTransformationGroups = [
    BuiltinTransformationGroup::String,
    BuiltinTransformationGroup::Numeric,
    BuiltinTransformationGroup::Datetime,
    BuiltinTransformationGroup::Data,
    BuiltinTransformationGroup::Conditional,
    BuiltinTransformationGroup::Regex,
    BuiltinTransformationGroup::Type,
];

impl BuiltinTransformationGroup {
    pub const fn label(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Numeric => "numeric",
            Self::Datetime => "datetime",
            Self::Data => "data",
            Self::Conditional => "conditional",
            Self::Regex => "regex",
            Self::Type => "type",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "string" => Some(Self::String),
            "numeric" => Some(Self::Numeric),
            "datetime" => Some(Self::Datetime),
            "data" => Some(Self::Data),
            "conditional" => Some(Self::Conditional),
            "regex" => Some(Self::Regex),
            "type" => Some(Self::Type),
            _ => None,
        }
    }
}

pub fn builtin_transformation_groups() -> &'static [BuiltinTransformationGroup] {
    &BUILTIN_TRANSFORMATION_GROUPS
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_LABELS: &[&str] = &[
        "string",
        "numeric",
        "datetime",
        "data",
        "conditional",
        "regex",
        "type",
    ];
    const UNKNOWN_GROUP_LABEL: &str = "adapter";

    #[test]
    fn builtin_group_inventory_lists_native_wasm_order() {
        let labels = builtin_transformation_groups()
            .iter()
            .map(|group| group.label())
            .collect::<Vec<_>>();

        assert_eq!(labels, EXPECTED_LABELS);
        assert_eq!(labels.len(), BUILTIN_TRANSFORMATION_GROUP_COUNT);
    }

    #[test]
    fn builtin_group_inventory_rejects_unknown_label() {
        assert_eq!(
            BuiltinTransformationGroup::from_label(UNKNOWN_GROUP_LABEL),
            None
        );
    }
}
