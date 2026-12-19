use std::collections::{HashMap, HashSet};

const PARAMETER_ADDITIONAL_TABLES: &str = "additional_tables";
const STREAMING_REASON_SORT: &str = "sort needs all rows before producing output";
const STREAMING_REASON_DEDUPLICATE: &str = "deduplicate needs all rows to find duplicates";
const STREAMING_REASON_AGGREGATE: &str = "aggregate transformation needs the full dataset";
const STREAMING_REASON_EXPORT: &str =
    "export publishes one file per run, so it needs the whole dataset";
const CAPABILITY_PLANNER: &str = "planner_capabilities";
const CAPABILITY_ADDITIONAL_TABLES: &str = "cross_node_dependencies.additional_tables_parameter";
const DUPLICATE_CAPABILITY_NAME: &str = "duplicate capability record";
const EMPTY_DEPENDENCY_PARAMETER: &str = "dependency parameter must not be empty";

const FULL_DATASET_AGGREGATE_TRANSFORMS: &[&str] = &[
    "Aggregate",
    "GroupBy",
    "Sum",
    "Count",
    "Average",
    "Min",
    "Max",
];

const KNOWN_COMPATIBLE_TRANSFORMS: &[&str] = &[
    "Replace",
    "Trim",
    "UpperCase",
    "LowerCase",
    "Capitalize",
    "Substring",
    "Concatenate",
    "PadLeft",
    "PadRight",
    "Split",
    "Length",
    "Contains",
    "StartsWith",
    "EndsWith",
    "NormalizeWhitespace",
    "RemoveNonAlphanumeric",
    "Round",
    "Ceil",
    "Floor",
    "Abs",
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "Mod",
    "Power",
    "Sqrt",
    "Log",
    "FormatDate",
    "ParseDate",
    "DateDiff",
    "AddDays",
    "SubtractDays",
    "ExtractYear",
    "ExtractMonth",
    "ExtractDay",
    "ExtractHour",
    "ExtractMinute",
    "ExtractQuarter",
    "ExtractWeekday",
    "Filter",
    "ComputedColumn",
    "Join",
    "ConditionalSplit",
    "RenameColumn",
    "RemoveColumn",
    "ReorderColumns",
    "FillNull",
    "ConditionalReplace",
    "ConditionalCast",
    "ConditionalNull",
    "ConditionalTransform",
    "ValueMap",
    "ValueMapExpr",
    "Mapping",
    "RegexReplace",
    "RegexExtract",
    "RegexValidate",
    "ToString",
    "ToInt",
    "ToFloat",
    "ToBoolean",
    "ToDate",
    "ToDateTime",
];

/// Streaming compatibility facts consumed by the pipeline planner.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlannerStreamingCapability {
    Compatible,
    RequiresFullDataset { reason: String },
}

impl PlannerStreamingCapability {
    pub fn compatible(&self) -> bool {
        matches!(self, Self::Compatible)
    }
}

/// Parameter-owned cross-node dependency declarations for planning.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossNodeDependencyCapability {
    None,
    AdditionalTablesParameter { parameter: String },
}

/// Typed capability facts needed by planner optimization decisions.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlannerCapabilities {
    pub streaming: PlannerStreamingCapability,
    pub materialization_barrier: bool,
    pub cross_node_dependencies: CrossNodeDependencyCapability,
    pub parallel_safe: bool,
    pub cache_replay_safe: bool,
    pub provenance_stable: bool,
}

impl Default for PlannerCapabilities {
    fn default() -> Self {
        Self {
            streaming: PlannerStreamingCapability::Compatible,
            materialization_barrier: false,
            cross_node_dependencies: CrossNodeDependencyCapability::None,
            parallel_safe: true,
            cache_replay_safe: true,
            provenance_stable: true,
        }
    }
}

/// One deterministic capability record keyed by transformation name.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TransformationCapabilityRecord {
    pub name: String,
    pub capabilities: PlannerCapabilities,
}

/// Explicit capability snapshot supplied to planner cores.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TransformationCapabilitySnapshot {
    records: Vec<TransformationCapabilityRecord>,
}

impl TransformationCapabilitySnapshot {
    pub fn from_records(
        records: Vec<TransformationCapabilityRecord>,
    ) -> Result<Self, RegistryModelError> {
        let mut seen = HashSet::with_capacity(records.len());
        for record in &records {
            validate_record(record)?;
            if !seen.insert(record.name.clone()) {
                return Err(RegistryModelError::InvalidPlannerCapability {
                    name: record.name.clone(),
                    reason: DUPLICATE_CAPABILITY_NAME.to_string(),
                });
            }
        }

        let mut snapshot = Self { records };
        snapshot
            .records
            .sort_by(|left, right| left.name.cmp(&right.name));
        Ok(snapshot)
    }

    pub fn from_metadata_inventory(
        metadata: &[TransformationMetadata],
    ) -> Result<Self, RegistryModelError> {
        let mut records = Vec::with_capacity(metadata.len());
        for entry in metadata {
            records.push(TransformationCapabilityRecord {
                name: entry.name.clone(),
                capabilities: planner_capabilities_for_metadata(entry)?,
            });
        }
        Self::from_records(records)
    }

    pub fn from_transform_names(names: &[String]) -> Result<Self, RegistryModelError> {
        let mut unique_names = names.to_vec();
        unique_names.sort();
        unique_names.dedup();

        let mut records = Vec::with_capacity(unique_names.len());
        for name in unique_names {
            records.push(TransformationCapabilityRecord {
                capabilities: builtin_planner_capabilities_for_name(name.as_str())?,
                name,
            });
        }
        Self::from_records(records)
    }

    pub fn get(&self, name: &str) -> Option<&PlannerCapabilities> {
        self.records
            .binary_search_by(|record| record.name.as_str().cmp(name))
            .ok()
            .map(|index| &self.records[index].capabilities)
    }

    pub fn records(&self) -> &[TransformationCapabilityRecord] {
        &self.records
    }

    pub fn to_map(&self) -> HashMap<String, PlannerCapabilities> {
        self.records
            .iter()
            .map(|record| (record.name.clone(), record.capabilities.clone()))
            .collect()
    }
}

/// Return registry-owned planner capabilities for one metadata entry.
pub fn planner_capabilities_for_metadata(
    metadata: &TransformationMetadata,
) -> Result<PlannerCapabilities, RegistryModelError> {
    builtin_planner_capabilities_for_name(metadata.name.as_str())
}

/// Return built-in planner capability facts by canonical transformation name.
pub fn builtin_planner_capabilities_for_name(
    name: &str,
) -> Result<PlannerCapabilities, RegistryModelError> {
    if name.trim().is_empty() {
        return Err(RegistryModelError::EmptyTransformationName);
    }

    let mut capabilities = PlannerCapabilities::default();
    match name {
        "Sort" => {
            capabilities.streaming = PlannerStreamingCapability::RequiresFullDataset {
                reason: STREAMING_REASON_SORT.to_string(),
            };
        }
        "Deduplicate" => {
            capabilities.streaming = PlannerStreamingCapability::RequiresFullDataset {
                reason: STREAMING_REASON_DEDUPLICATE.to_string(),
            };
        }
        "Export" => {
            // Each chunk would publish its own rows to the same path, so the second chunk
            // refused the file its own run had just written and the export stayed partial.
            capabilities.streaming = PlannerStreamingCapability::RequiresFullDataset {
                reason: STREAMING_REASON_EXPORT.to_string(),
            };
        }
        "SqlQuery" => {
            capabilities.materialization_barrier = true;
            capabilities.cross_node_dependencies =
                CrossNodeDependencyCapability::AdditionalTablesParameter {
                    parameter: PARAMETER_ADDITIONAL_TABLES.to_string(),
                };
        }
        aggregate if FULL_DATASET_AGGREGATE_TRANSFORMS.contains(&aggregate) => {
            capabilities.streaming = PlannerStreamingCapability::RequiresFullDataset {
                reason: STREAMING_REASON_AGGREGATE.to_string(),
            };
        }
        compatible if KNOWN_COMPATIBLE_TRANSFORMS.contains(&compatible) => {}
        unknown => {
            return Err(RegistryModelError::MissingPlannerCapability {
                name: unknown.to_string(),
                capability: CAPABILITY_PLANNER.to_string(),
            });
        }
    }

    Ok(capabilities)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "capability validation normalizes and clones owned transformation metadata through non-const APIs"
    )
)]
fn validate_record(record: &TransformationCapabilityRecord) -> Result<(), RegistryModelError> {
    if record.name.trim().is_empty() {
        return Err(RegistryModelError::EmptyTransformationName);
    }

    match &record.capabilities.cross_node_dependencies {
        CrossNodeDependencyCapability::None => Ok(()),
        CrossNodeDependencyCapability::AdditionalTablesParameter { parameter } => {
            if parameter.trim().is_empty() {
                return Err(RegistryModelError::InvalidPlannerCapability {
                    name: record.name.clone(),
                    reason: EMPTY_DEPENDENCY_PARAMETER.to_string(),
                });
            }
            Ok(())
        }
    }
}

pub fn missing_planner_capability_error(name: &str) -> RegistryModelError {
    RegistryModelError::MissingPlannerCapability {
        name: name.to_string(),
        capability: CAPABILITY_PLANNER.to_string(),
    }
}

pub fn missing_additional_tables_capability_error(name: &str) -> RegistryModelError {
    RegistryModelError::MissingPlannerCapability {
        name: name.to_string(),
        capability: CAPABILITY_ADDITIONAL_TABLES.to_string(),
    }
}

#[cfg(test)]
mod planner_capability_tests {
    use super::*;

    const SQL_QUERY: &str = "SqlQuery";
    const UPPER_CASE: &str = "UpperCase";
    const SORT: &str = "Sort";
    const UNKNOWN: &str = "PluginTransform";

    fn metadata(name: &str) -> TransformationMetadata {
        TransformationMetadata::new(name, Vec::new())
    }

    #[test]
    fn builtin_metadata_exposes_sql_planner_capabilities() {
        let capabilities = planner_capabilities_for_metadata(&metadata(SQL_QUERY))
            .expect("SqlQuery planner capabilities should exist");

        assert!(capabilities.materialization_barrier);
        assert_eq!(
            capabilities.cross_node_dependencies,
            CrossNodeDependencyCapability::AdditionalTablesParameter {
                parameter: PARAMETER_ADDITIONAL_TABLES.to_string()
            }
        );
        assert!(capabilities.streaming.compatible());
    }

    #[test]
    fn builtin_metadata_exposes_streaming_rejection_capabilities() {
        let capabilities = planner_capabilities_for_metadata(&metadata(SORT))
            .expect("Sort planner capabilities should exist");

        assert_eq!(
            capabilities.streaming,
            PlannerStreamingCapability::RequiresFullDataset {
                reason: STREAMING_REASON_SORT.to_string()
            }
        );
        assert!(!capabilities.materialization_barrier);
    }

    #[test]
    fn capability_snapshot_sorts_and_resolves_records() {
        let snapshot = TransformationCapabilitySnapshot::from_metadata_inventory(&[
            metadata(UPPER_CASE),
            metadata(SQL_QUERY),
        ])
        .expect("metadata inventory should build capability snapshot");

        let names: Vec<_> = snapshot
            .records()
            .iter()
            .map(|record| record.name.as_str())
            .collect();
        assert_eq!(names, vec![SQL_QUERY, UPPER_CASE]);
        assert!(snapshot.get(SQL_QUERY).is_some());
        assert!(snapshot.get(UNKNOWN).is_none());
    }

    #[test]
    fn unknown_metadata_fails_closed_for_planner_capabilities() {
        let error = planner_capabilities_for_metadata(&metadata(UNKNOWN))
            .expect_err("unknown transform should not get fail-open capabilities");

        assert_eq!(
            error,
            RegistryModelError::MissingPlannerCapability {
                name: UNKNOWN.to_string(),
                capability: CAPABILITY_PLANNER.to_string()
            }
        );
    }

    #[test]
    fn malformed_capability_record_fails_closed() {
        let error =
            TransformationCapabilitySnapshot::from_records(vec![TransformationCapabilityRecord {
                name: SQL_QUERY.to_string(),
                capabilities: PlannerCapabilities {
                    cross_node_dependencies:
                        CrossNodeDependencyCapability::AdditionalTablesParameter {
                            parameter: String::new(),
                        },
                    ..PlannerCapabilities::default()
                },
            }])
            .expect_err("empty dependency parameter should fail closed");

        assert_eq!(
            error,
            RegistryModelError::InvalidPlannerCapability {
                name: SQL_QUERY.to_string(),
                reason: EMPTY_DEPENDENCY_PARAMETER.to_string()
            }
        );
    }
}
