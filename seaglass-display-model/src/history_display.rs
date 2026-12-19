//! Pure display logic for command history UI components.
//!
//! Functional core: testable business logic extracted from UI rendering.
//! No framework dependencies — consumed by any frontend.

use crate::format_helpers::format_timestamp;
use chrono::{DateTime, Utc};
use seaglass_command_model::history::{CommandActionKind, CommandEntry};
use seaglass_ui_model::history::HistoryActionType;
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

const HISTORY_EXPORT_HEADER: &str = "Command History Export\n=====================\n\n";
const HISTORY_EXPORT_INDEX_OFFSET: usize = 1;

/// Display-model-owned action vocabulary for command history presentation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryDisplayAction {
    NodeAdded,
    NodeRemoved,
    NodeModified,
    NodeMoved,
    TransformationAdded,
    TransformationRemoved,
    TransformationModified,
    ConnectionCreated,
    ConnectionRemoved,
    ValidationModified,
    FileLoaded,
    DataImported,
    PipelineImported,
    Initial,
}

impl From<&HistoryActionType> for HistoryDisplayAction {
    fn from(action_type: &HistoryActionType) -> Self {
        match action_type {
            HistoryActionType::NodeAdded => Self::NodeAdded,
            HistoryActionType::NodeRemoved => Self::NodeRemoved,
            HistoryActionType::NodeModified => Self::NodeModified,
            HistoryActionType::NodeMoved => Self::NodeMoved,
            HistoryActionType::TransformationAdded => Self::TransformationAdded,
            HistoryActionType::TransformationRemoved => Self::TransformationRemoved,
            HistoryActionType::TransformationModified => Self::TransformationModified,
            HistoryActionType::ConnectionCreated => Self::ConnectionCreated,
            HistoryActionType::ConnectionRemoved => Self::ConnectionRemoved,
            HistoryActionType::ValidationModified => Self::ValidationModified,
            HistoryActionType::FileLoaded => Self::FileLoaded,
            HistoryActionType::DataImported => Self::DataImported,
            HistoryActionType::PipelineImported => Self::PipelineImported,
            HistoryActionType::Initial => Self::Initial,
        }
    }
}

impl From<HistoryActionType> for HistoryDisplayAction {
    fn from(action_type: HistoryActionType) -> Self {
        Self::from(&action_type)
    }
}

impl From<CommandActionKind> for HistoryDisplayAction {
    fn from(action_kind: CommandActionKind) -> Self {
        match action_kind {
            CommandActionKind::NodeAdded => Self::NodeAdded,
            CommandActionKind::NodeRemoved => Self::NodeRemoved,
            CommandActionKind::NodeModified => Self::NodeModified,
            CommandActionKind::NodeMoved => Self::NodeMoved,
            CommandActionKind::TransformationAdded => Self::TransformationAdded,
            CommandActionKind::TransformationRemoved => Self::TransformationRemoved,
            CommandActionKind::TransformationModified => Self::TransformationModified,
            CommandActionKind::ConnectionCreated => Self::ConnectionCreated,
            CommandActionKind::ConnectionRemoved => Self::ConnectionRemoved,
            CommandActionKind::ValidationModified => Self::ValidationModified,
            CommandActionKind::FileLoaded => Self::FileLoaded,
            CommandActionKind::DataImported => Self::DataImported,
            CommandActionKind::PipelineImported => Self::PipelineImported,
            CommandActionKind::Initial => Self::Initial,
        }
    }
}

/// Invalid display facts rejected by strict history presentation adapters.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum HistoryDisplayEntryError {
    #[error("history entry description must not be empty")]
    EmptyDescription,
    #[error("history entry affected node id must not be empty")]
    EmptyAffectedNodeId,
}

/// Timeline-level adapter error with a stable one-based entry number.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("history entry {entry_number} is invalid: {source}")]
pub struct HistoryDisplayTimelineError {
    pub entry_number: usize,
    pub source: HistoryDisplayEntryError,
}

/// Display-model-owned facts for rendering one history entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryDisplayEntry {
    timestamp: DateTime<Utc>,
    description: String,
    action: HistoryDisplayAction,
    affected_node_id: Option<String>,
}

impl HistoryDisplayEntry {
    /// Build validated display-owned facts for a history entry.
    pub fn new(
        timestamp: DateTime<Utc>,
        description: impl Into<String>,
        action: HistoryDisplayAction,
        affected_node_id: Option<String>,
    ) -> Result<Self, HistoryDisplayEntryError> {
        let description = description.into();
        validate_description(&description)?;
        validate_affected_node_id(affected_node_id.as_deref())?;
        Ok(Self {
            timestamp,
            description,
            action,
            affected_node_id,
        })
    }

    fn new_unchecked(
        timestamp: DateTime<Utc>,
        description: String,
        action: HistoryDisplayAction,
        affected_node_id: Option<String>,
    ) -> Self {
        Self {
            timestamp,
            description,
            action,
            affected_node_id,
        }
    }

    /// Entry timestamp used by history export formatting.
    pub fn timestamp(&self) -> &DateTime<Utc> {
        &self.timestamp
    }

    /// Human-readable command description used by history export formatting.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Display action used by icon and export presentation.
    pub fn action(&self) -> HistoryDisplayAction {
        self.action
    }

    /// Optional affected node id displayed below the export row.
    pub fn affected_node_id(&self) -> Option<&str> {
        self.affected_node_id.as_deref()
    }
}

fn validate_description(description: &str) -> Result<(), HistoryDisplayEntryError> {
    if description.trim().is_empty() {
        return Err(HistoryDisplayEntryError::EmptyDescription);
    }
    Ok(())
}

fn validate_affected_node_id(node_id: Option<&str>) -> Result<(), HistoryDisplayEntryError> {
    if matches!(node_id, Some(value) if value.trim().is_empty()) {
        return Err(HistoryDisplayEntryError::EmptyAffectedNodeId);
    }
    Ok(())
}

/// Map display-owned history action facts to an icon class string.
/// Pure function: no I/O, no side effects.
pub fn display_action_icon(action: HistoryDisplayAction) -> &'static str {
    match action {
        HistoryDisplayAction::NodeAdded => "mdi-plus-circle",
        HistoryDisplayAction::NodeRemoved => "mdi-minus-circle",
        HistoryDisplayAction::NodeModified => "mdi-pencil",
        HistoryDisplayAction::NodeMoved => "mdi-arrow-all",
        HistoryDisplayAction::TransformationAdded => "mdi-function-variant",
        HistoryDisplayAction::TransformationRemoved => "mdi-function-variant",
        HistoryDisplayAction::TransformationModified => "mdi-function",
        HistoryDisplayAction::ConnectionCreated => "mdi-link-variant-plus",
        HistoryDisplayAction::ConnectionRemoved => "mdi-link-variant-minus",
        HistoryDisplayAction::ValidationModified => "mdi-shield-check",
        HistoryDisplayAction::FileLoaded => "mdi-file-import",
        HistoryDisplayAction::DataImported => "mdi-database-import",
        HistoryDisplayAction::PipelineImported => "mdi-package-down",
        HistoryDisplayAction::Initial => "mdi-flag",
    }
}

/// Map UI-model action type to icon class string.
/// Compatibility adapter: use [`display_action_icon`] for display-owned facts.
pub fn action_type_icon(action_type: &HistoryActionType) -> &'static str {
    display_action_icon(HistoryDisplayAction::from(action_type))
}

/// Map command-model action kind to icon class string.
/// Compatibility adapter: use [`display_action_icon`] for display-owned facts.
pub fn command_action_kind_icon(action_kind: CommandActionKind) -> &'static str {
    display_action_icon(HistoryDisplayAction::from(action_kind))
}

/// Strictly adapt one command-model compatibility entry into display facts.
pub fn try_history_display_entry_from_command_entry(
    entry: &CommandEntry,
) -> Result<HistoryDisplayEntry, HistoryDisplayEntryError> {
    HistoryDisplayEntry::new(
        entry.timestamp,
        entry.description.clone(),
        HistoryDisplayAction::from(&entry.action_type),
        entry.affected_node_id.clone(),
    )
}

/// Losslessly adapt one command-model compatibility entry into display facts.
///
/// This preserves the historical infallible export API; strict callers that need
/// adapter failure reporting should use [`try_history_display_entry_from_command_entry`].
pub fn history_display_entry_from_command_entry(entry: &CommandEntry) -> HistoryDisplayEntry {
    HistoryDisplayEntry::new_unchecked(
        entry.timestamp,
        entry.description.clone(),
        HistoryDisplayAction::from(&entry.action_type),
        entry.affected_node_id.clone(),
    )
}

/// Format display-owned history facts as an export string.
/// Pure function: no I/O, no side effects.
pub fn format_history_display_export(entries: &[HistoryDisplayEntry]) -> String {
    let mut content = String::from(HISTORY_EXPORT_HEADER);

    for (index, entry) in entries.iter().enumerate() {
        content.push_str(&format!(
            "{}: {} - {} ({:?})\n",
            index.saturating_add(HISTORY_EXPORT_INDEX_OFFSET),
            format_timestamp(entry.timestamp()),
            entry.description(),
            entry.action()
        ));

        if let Some(node_id) = entry.affected_node_id() {
            content.push_str(&format!("   Affected Node: {node_id}\n"));
        }

        content.push('\n');
    }

    content
}

/// Format command history timeline as export string.
/// Compatibility adapter: use [`format_history_display_export`] for display-owned facts.
pub fn format_history_export(timeline: &[CommandEntry]) -> String {
    let entries = timeline
        .iter()
        .map(history_display_entry_from_command_entry)
        .collect::<Vec<_>>();
    format_history_display_export(&entries)
}

/// Strictly format command history timeline as export string.
pub fn try_format_history_export(
    timeline: &[CommandEntry],
) -> Result<String, HistoryDisplayTimelineError> {
    let mut entries = Vec::with_capacity(timeline.len());

    for (index, entry) in timeline.iter().enumerate() {
        let display_entry =
            try_history_display_entry_from_command_entry(entry).map_err(|source| {
                HistoryDisplayTimelineError {
                    entry_number: index.saturating_add(HISTORY_EXPORT_INDEX_OFFSET),
                    source,
                }
            })?;
        entries.push(display_entry);
    }

    Ok(format_history_display_export(&entries))
}

/// Compute CSS class string for a history entry.
/// Pure function: no side effects.
pub fn entry_css_class(is_current: bool, is_selected: bool) -> String {
    let mut class = "history-entry".to_string();
    if is_current {
        class.push_str(" current");
    }
    if is_selected {
        class.push_str(" selected");
    }
    class
}

const NODE_DIFF_PATH_NODE_NAME: &str = "node.name";
const NODE_DIFF_PATH_INPUT_SOURCE: &str = "node.input_source";
const NODE_DIFF_PATH_JOIN_SOURCE: &str = "node.join_source";
const NODE_DIFF_PATH_POSITION: &str = "node.position";
const NODE_DIFF_PATH_OUTPUT_SHAPE: &str = "runtime.output_shape";
const NODE_DIFF_PATH_CACHE: &str = "runtime.cache";
const NODE_DIFF_PATH_EXECUTION: &str = "runtime.execution";
const NODE_DIFF_PATH_VALIDATION_REPORT: &str = "runtime.validation_report";
const NODE_DIFF_PATH_SNAPSHOT_BEFORE: &str = "node.snapshot.before";
const NODE_DIFF_PATH_SNAPSHOT_AFTER: &str = "node.snapshot.after";
const NODE_DIFF_PATH_TIMELINE_SNAPSHOT: &str = "history.timeline.snapshot";
const NODE_DIFF_UNAVAILABLE_SEVERITY: NodeDiffSeverity = NodeDiffSeverity::Warning;
const NODE_DIFF_INFO_SEVERITY: NodeDiffSeverity = NodeDiffSeverity::Info;
const EMPTY_PROVENANCE_VALUE: &str = "";
const REDACTED_PROVENANCE_SUMMARY: &str = "redacted";
const MISSING_SNAPSHOT_SUMMARY: &str = "snapshot unavailable";

/// Node-history diff section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeDiffSection {
    DurableConfig,
    Runtime,
    Provenance,
    Unavailable,
}

/// Node-history diff kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeDiffKind {
    Added,
    Removed,
    Updated,
    Reordered,
    Unavailable,
    Redacted,
}

/// Severity for display treatment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeDiffSeverity {
    Info,
    Warning,
}

/// Structured node diff entry for UI rendering.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeDiffEntry {
    pub section: NodeDiffSection,
    pub kind: NodeDiffKind,
    pub path: String,
    pub old_summary: Option<String>,
    pub new_summary: Option<String>,
    pub detail: String,
    pub severity: NodeDiffSeverity,
}

impl NodeDiffEntry {
    fn updated(
        section: NodeDiffSection,
        path: impl Into<String>,
        old_summary: impl Into<String>,
        new_summary: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            section,
            kind: NodeDiffKind::Updated,
            path: path.into(),
            old_summary: Some(old_summary.into()),
            new_summary: Some(new_summary.into()),
            detail: detail.into(),
            severity: NODE_DIFF_INFO_SEVERITY,
        }
    }

    fn added(
        section: NodeDiffSection,
        path: impl Into<String>,
        new_summary: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            section,
            kind: NodeDiffKind::Added,
            path: path.into(),
            old_summary: None,
            new_summary: Some(new_summary.into()),
            detail: detail.into(),
            severity: NODE_DIFF_INFO_SEVERITY,
        }
    }

    fn removed(
        section: NodeDiffSection,
        path: impl Into<String>,
        old_summary: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            section,
            kind: NodeDiffKind::Removed,
            path: path.into(),
            old_summary: Some(old_summary.into()),
            new_summary: None,
            detail: detail.into(),
            severity: NODE_DIFF_INFO_SEVERITY,
        }
    }

    fn reordered(
        path: impl Into<String>,
        old_summary: impl Into<String>,
        new_summary: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            section: NodeDiffSection::DurableConfig,
            kind: NodeDiffKind::Reordered,
            path: path.into(),
            old_summary: Some(old_summary.into()),
            new_summary: Some(new_summary.into()),
            detail: detail.into(),
            severity: NODE_DIFF_INFO_SEVERITY,
        }
    }

    fn unavailable(path: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            section: NodeDiffSection::Unavailable,
            kind: NodeDiffKind::Unavailable,
            path: path.into(),
            old_summary: None,
            new_summary: Some(MISSING_SNAPSHOT_SUMMARY.to_string()),
            detail: detail.into(),
            severity: NODE_DIFF_UNAVAILABLE_SEVERITY,
        }
    }

    fn redacted(path: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            section: NodeDiffSection::Provenance,
            kind: NodeDiffKind::Redacted,
            path: path.into(),
            old_summary: None,
            new_summary: Some(REDACTED_PROVENANCE_SUMMARY.to_string()),
            detail: detail.into(),
            severity: NODE_DIFF_UNAVAILABLE_SEVERITY,
        }
    }
}

/// Durable transformation summary for node diffs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeTransformSummary {
    pub order: u32,
    pub label: String,
    pub detail: String,
}

/// Durable validation summary for node diffs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeValidationSummary {
    pub order: u32,
    pub label: String,
    pub detail: String,
}

/// Durable node snapshot facts used by the diff core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeDurableSnapshot {
    pub node_id: String,
    pub label: String,
    pub input_source: String,
    pub join_source: Option<String>,
    pub position: Option<String>,
    pub transformations: Vec<NodeTransformSummary>,
    pub validations: Vec<NodeValidationSummary>,
}

/// Runtime output shape summary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NodeOutputShapeSummary {
    pub rows: u64,
    pub columns: u64,
}

impl NodeOutputShapeSummary {
    fn label(self) -> String {
        format!("{} rows × {} columns", self.rows, self.columns)
    }
}

/// Runtime facts kept distinct from durable node config.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct NodeRuntimeSummary {
    pub output_shape: Option<NodeOutputShapeSummary>,
    pub cache_summary: Option<String>,
    pub execution_summary: Option<String>,
    pub validation_report_summary: Option<String>,
}

/// Provenance display fact. Redacted values never enter diff summaries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeProvenanceFact {
    pub label: String,
    pub value: String,
    pub redacted: bool,
}

/// Complete node history snapshot.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct NodeHistorySnapshot {
    pub durable: Option<NodeDurableSnapshot>,
    pub runtime: Option<NodeRuntimeSummary>,
    pub provenance: Vec<NodeProvenanceFact>,
}

/// Node-focused command timeline entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeHistoryTimelineEntry {
    pub global_index: u64,
    pub timestamp: DateTime<Utc>,
    pub description: String,
    pub action: HistoryDisplayAction,
    pub affected_node_id: String,
    pub diff_summaries: Vec<NodeDiffEntry>,
}

/// Node history/diff derivation errors.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum NodeHistoryDiffError {
    #[error("selected node id must not be empty")]
    EmptyNodeId,
    #[error("history index overflow while deriving node timeline")]
    IndexOverflow,
}

/// Adapt a runtime node into durable snapshot facts.
pub fn node_durable_snapshot_from_node(
    node: &seaglass_types::pipeline::Node,
) -> NodeDurableSnapshot {
    NodeDurableSnapshot {
        node_id: node.id.to_string(),
        label: node.name.clone(),
        input_source: node.input_source.display_string(),
        join_source: node
            .join_source
            .as_ref()
            .map(|source| source.display_string()),
        position: node.position.map(position_summary),
        transformations: transformation_summaries(&node.transformations),
        validations: validation_summaries(&node.validations),
    }
}

/// Adapt runtime-only node facts into a runtime summary.
pub fn node_runtime_summary_from_node(node: &seaglass_types::pipeline::Node) -> NodeRuntimeSummary {
    NodeRuntimeSummary {
        output_shape: node
            .output_df
            .as_ref()
            .map(|dataframe| NodeOutputShapeSummary {
                rows: usize_to_u64_saturating(dataframe.height()),
                columns: usize_to_u64_saturating(dataframe.width()),
            }),
        cache_summary: Some(if node.dirty { "dirty" } else { "clean" }.to_string()),
        execution_summary: Some(format!("{:?}", node.execution_state)),
        validation_report_summary: node.validation_report.as_ref().map(|report| {
            let counts = report.issue_counts();
            format!("{} errors, {} warnings", counts.errors, counts.warnings)
        }),
    }
}

/// Derive structured node diff entries from optional snapshots.
pub fn diff_node_snapshots(
    before: Option<&NodeHistorySnapshot>,
    after: Option<&NodeHistorySnapshot>,
) -> Vec<NodeDiffEntry> {
    let mut entries = Vec::new();
    let Some(before) = before else {
        entries.push(NodeDiffEntry::unavailable(
            NODE_DIFF_PATH_SNAPSHOT_BEFORE,
            "before snapshot is unavailable",
        ));
        return entries;
    };
    let Some(after) = after else {
        entries.push(NodeDiffEntry::unavailable(
            NODE_DIFF_PATH_SNAPSHOT_AFTER,
            "after snapshot is unavailable",
        ));
        return entries;
    };

    match (&before.durable, &after.durable) {
        (Some(before_durable), Some(after_durable)) => {
            diff_durable_node(before_durable, after_durable, &mut entries);
        }
        (None, Some(_)) => entries.push(NodeDiffEntry::unavailable(
            NODE_DIFF_PATH_SNAPSHOT_BEFORE,
            "before durable node snapshot is unavailable",
        )),
        (Some(_), None) => entries.push(NodeDiffEntry::unavailable(
            NODE_DIFF_PATH_SNAPSHOT_AFTER,
            "after durable node snapshot is unavailable",
        )),
        (None, None) => entries.push(NodeDiffEntry::unavailable(
            NODE_DIFF_PATH_SNAPSHOT_BEFORE,
            "durable node snapshots are unavailable",
        )),
    }

    diff_runtime(
        before.runtime.as_ref(),
        after.runtime.as_ref(),
        &mut entries,
    );
    diff_provenance(&before.provenance, &after.provenance, &mut entries);
    entries
}

/// Explicit entry for unknown diff paths.
pub fn unknown_node_diff_path(path: &str) -> NodeDiffEntry {
    NodeDiffEntry::unavailable(path, "unknown node diff path encountered")
}

/// Filter a global command timeline down to one selected node.
pub fn node_timeline_entries(
    timeline: &[CommandEntry],
    selected_node_id: &str,
) -> Result<Vec<NodeHistoryTimelineEntry>, NodeHistoryDiffError> {
    let selected = selected_node_id.trim();
    if selected.is_empty() {
        return Err(NodeHistoryDiffError::EmptyNodeId);
    }

    let mut entries = Vec::new();
    for (index, entry) in timeline.iter().enumerate() {
        if entry.affected_node_id.as_deref() != Some(selected) {
            continue;
        }
        let global_index = u64::try_from(index).map_err(|_| NodeHistoryDiffError::IndexOverflow)?;
        entries.push(NodeHistoryTimelineEntry {
            global_index,
            timestamp: entry.timestamp,
            description: entry.description.clone(),
            action: HistoryDisplayAction::from(&entry.action_type),
            affected_node_id: selected.to_string(),
            diff_summaries: vec![NodeDiffEntry::unavailable(
                NODE_DIFF_PATH_TIMELINE_SNAPSHOT,
                "command history entry has no before/after node snapshots",
            )],
        });
    }

    Ok(entries)
}

fn diff_durable_node(
    before: &NodeDurableSnapshot,
    after: &NodeDurableSnapshot,
    entries: &mut Vec<NodeDiffEntry>,
) {
    push_string_change(
        entries,
        NodeDiffSection::DurableConfig,
        NODE_DIFF_PATH_NODE_NAME,
        &before.label,
        &after.label,
        "node display name changed",
    );
    push_string_change(
        entries,
        NodeDiffSection::DurableConfig,
        NODE_DIFF_PATH_INPUT_SOURCE,
        &before.input_source,
        &after.input_source,
        "node input source changed",
    );
    push_option_change(
        entries,
        NodeDiffSection::DurableConfig,
        NODE_DIFF_PATH_JOIN_SOURCE,
        before.join_source.as_deref(),
        after.join_source.as_deref(),
        "node join source changed",
    );
    push_option_change(
        entries,
        NodeDiffSection::DurableConfig,
        NODE_DIFF_PATH_POSITION,
        before.position.as_deref(),
        after.position.as_deref(),
        "node position changed",
    );
    diff_ordered_summaries(
        "transformations",
        &before.transformations,
        &after.transformations,
        entries,
    );
    diff_ordered_summaries(
        "validations",
        &before.validations,
        &after.validations,
        entries,
    );
}

fn push_string_change(
    entries: &mut Vec<NodeDiffEntry>,
    section: NodeDiffSection,
    path: &str,
    before: &str,
    after: &str,
    detail: &str,
) {
    if before != after {
        entries.push(NodeDiffEntry::updated(section, path, before, after, detail));
    }
}

fn push_option_change(
    entries: &mut Vec<NodeDiffEntry>,
    section: NodeDiffSection,
    path: &str,
    before: Option<&str>,
    after: Option<&str>,
    detail: &str,
) {
    if before == after {
        return;
    }
    match (before, after) {
        (Some(old), Some(new)) => {
            entries.push(NodeDiffEntry::updated(section, path, old, new, detail));
        }
        (None, Some(new)) => entries.push(NodeDiffEntry::added(section, path, new, detail)),
        (Some(old), None) => entries.push(NodeDiffEntry::removed(section, path, old, detail)),
        (None, None) => {}
    }
}

fn diff_ordered_summaries<T>(
    path_prefix: &str,
    before: &[T],
    after: &[T],
    entries: &mut Vec<NodeDiffEntry>,
) where
    T: OrderedNodeSummary,
{
    let before_map = summary_map(path_prefix, before, entries);
    let after_map = summary_map(path_prefix, after, entries);
    let mut labels = BTreeSet::new();
    labels.extend(before_map.keys().cloned());
    labels.extend(after_map.keys().cloned());

    for label in labels {
        let path = format!("{path_prefix}.{label}");
        match (before_map.get(&label), after_map.get(&label)) {
            (Some(old), Some(new)) => {
                if old.order() != new.order() {
                    entries.push(NodeDiffEntry::reordered(
                        format!("{path}.order"),
                        old.order().to_string(),
                        new.order().to_string(),
                        format!("{path_prefix} entry order changed"),
                    ));
                }
                if old.detail() != new.detail() {
                    entries.push(NodeDiffEntry::updated(
                        NodeDiffSection::DurableConfig,
                        path,
                        old.detail(),
                        new.detail(),
                        format!("{path_prefix} entry details changed"),
                    ));
                }
            }
            (None, Some(new)) => entries.push(NodeDiffEntry::added(
                NodeDiffSection::DurableConfig,
                path,
                new.detail(),
                format!("{path_prefix} entry added"),
            )),
            (Some(old), None) => entries.push(NodeDiffEntry::removed(
                NodeDiffSection::DurableConfig,
                path,
                old.detail(),
                format!("{path_prefix} entry removed"),
            )),
            (None, None) => {}
        }
    }
}

trait OrderedNodeSummary {
    fn label(&self) -> &str;
    fn order(&self) -> u32;
    fn detail(&self) -> &str;
}

impl OrderedNodeSummary for NodeTransformSummary {
    fn label(&self) -> &str {
        &self.label
    }

    fn order(&self) -> u32 {
        self.order
    }

    fn detail(&self) -> &str {
        &self.detail
    }
}

impl OrderedNodeSummary for NodeValidationSummary {
    fn label(&self) -> &str {
        &self.label
    }

    fn order(&self) -> u32 {
        self.order
    }

    fn detail(&self) -> &str {
        &self.detail
    }
}

fn summary_map<'a, T>(
    path_prefix: &str,
    values: &'a [T],
    entries: &mut Vec<NodeDiffEntry>,
) -> BTreeMap<String, &'a T>
where
    T: OrderedNodeSummary,
{
    let mut map = BTreeMap::new();
    for value in values {
        let label = value.label().to_string();
        if map.insert(label.clone(), value).is_some() {
            entries.push(NodeDiffEntry::unavailable(
                format!("{path_prefix}.{label}"),
                format!("duplicate {path_prefix} label prevents stable diff"),
            ));
        }
    }
    map
}

fn diff_runtime(
    before: Option<&NodeRuntimeSummary>,
    after: Option<&NodeRuntimeSummary>,
    entries: &mut Vec<NodeDiffEntry>,
) {
    let before = before.cloned().unwrap_or_default();
    let after = after.cloned().unwrap_or_default();
    push_option_change(
        entries,
        NodeDiffSection::Runtime,
        NODE_DIFF_PATH_OUTPUT_SHAPE,
        before
            .output_shape
            .map(NodeOutputShapeSummary::label)
            .as_deref(),
        after
            .output_shape
            .map(NodeOutputShapeSummary::label)
            .as_deref(),
        "runtime output shape changed",
    );
    push_option_change(
        entries,
        NodeDiffSection::Runtime,
        NODE_DIFF_PATH_CACHE,
        before.cache_summary.as_deref(),
        after.cache_summary.as_deref(),
        "runtime cache state changed",
    );
    push_option_change(
        entries,
        NodeDiffSection::Runtime,
        NODE_DIFF_PATH_EXECUTION,
        before.execution_summary.as_deref(),
        after.execution_summary.as_deref(),
        "runtime execution state changed",
    );
    push_option_change(
        entries,
        NodeDiffSection::Runtime,
        NODE_DIFF_PATH_VALIDATION_REPORT,
        before.validation_report_summary.as_deref(),
        after.validation_report_summary.as_deref(),
        "runtime validation report changed",
    );
}

fn diff_provenance(
    before: &[NodeProvenanceFact],
    after: &[NodeProvenanceFact],
    entries: &mut Vec<NodeDiffEntry>,
) {
    let before_map = provenance_map(before);
    let after_map = provenance_map(after);
    let mut labels = BTreeSet::new();
    labels.extend(before_map.keys().cloned());
    labels.extend(after_map.keys().cloned());

    for label in labels {
        let path = format!("provenance.{label}");
        match (before_map.get(&label), after_map.get(&label)) {
            (Some(old), Some(new)) if old.redacted || new.redacted => {
                entries.push(NodeDiffEntry::redacted(path, "provenance fact is redacted"));
            }
            (Some(old), Some(new)) if old.value != new.value => {
                entries.push(NodeDiffEntry::updated(
                    NodeDiffSection::Provenance,
                    path,
                    &old.value,
                    &new.value,
                    "provenance fact changed",
                ));
            }
            (None, Some(new)) if new.redacted => entries.push(NodeDiffEntry::redacted(
                path,
                "added provenance fact is redacted",
            )),
            (None, Some(new)) => entries.push(NodeDiffEntry::added(
                NodeDiffSection::Provenance,
                path,
                &new.value,
                "provenance fact added",
            )),
            (Some(old), None) if old.redacted => entries.push(NodeDiffEntry::redacted(
                path,
                "removed provenance fact was redacted",
            )),
            (Some(old), None) => entries.push(NodeDiffEntry::removed(
                NodeDiffSection::Provenance,
                path,
                &old.value,
                "provenance fact removed",
            )),
            _ => {}
        }
    }
}

fn provenance_map(facts: &[NodeProvenanceFact]) -> BTreeMap<String, &NodeProvenanceFact> {
    let mut map = BTreeMap::new();
    for fact in facts {
        map.insert(fact.label.clone(), fact);
    }
    map
}

fn transformation_summaries(
    transformations: &[seaglass_types::pipeline::Transformation],
) -> Vec<NodeTransformSummary> {
    let mut summaries = transformations
        .iter()
        .map(|transformation| NodeTransformSummary {
            order: transformation.index,
            label: format!(
                "{}:{}",
                transformation.type_name.as_str(),
                transformation.column
            ),
            detail: format!(
                "description={} enabled={} params={} where={} output={:?}",
                transformation.description,
                transformation.enabled,
                params_summary(transformation.params.as_ref()),
                transformation
                    .where_clause
                    .as_deref()
                    .unwrap_or(EMPTY_PROVENANCE_VALUE),
                transformation.output_mode,
            ),
        })
        .collect::<Vec<_>>();
    summaries.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then(left.label.cmp(&right.label))
    });
    summaries
}

fn validation_summaries(
    validations: &[seaglass_types::pipeline::Validation],
) -> Vec<NodeValidationSummary> {
    let mut summaries = validations
        .iter()
        .map(|validation| NodeValidationSummary {
            order: validation.index,
            label: validation.name.clone(),
            detail: format!(
                "expression={} active={} enabled={} mode={:?} severity={} tags={}",
                validation
                    .expression
                    .as_deref()
                    .unwrap_or(EMPTY_PROVENANCE_VALUE),
                validation.active,
                validation.enabled,
                validation.mode,
                validation
                    .severity
                    .as_deref()
                    .unwrap_or(EMPTY_PROVENANCE_VALUE),
                validation.tags.join(","),
            ),
        })
        .collect::<Vec<_>>();
    summaries.sort_by(|left, right| {
        left.order
            .cmp(&right.order)
            .then(left.label.cmp(&right.label))
    });
    summaries
}

fn params_summary(params: Option<&std::collections::HashMap<String, String>>) -> String {
    let Some(params) = params else {
        return String::new();
    };
    let mut pairs = params
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>();
    pairs.sort();
    pairs.join(",")
}

fn position_summary(position: seaglass_types::pipeline::Position) -> String {
    format!("{},{}", position.x, position.y)
}

fn usize_to_u64_saturating(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const TEST_YEAR: i32 = 2026;
    const TEST_MONTH: u32 = 6;
    const TEST_DAY: u32 = 23;
    const TEST_HOUR: u32 = 14;
    const TEST_MINUTE: u32 = 15;
    const TEST_SECOND: u32 = 16;
    const FIRST_HISTORY_ENTRY_NUMBER: usize = 1;

    fn fixed_timestamp() -> DateTime<Utc> {
        match Utc
            .with_ymd_and_hms(
                TEST_YEAR,
                TEST_MONTH,
                TEST_DAY,
                TEST_HOUR,
                TEST_MINUTE,
                TEST_SECOND,
            )
            .single()
        {
            Some(timestamp) => timestamp,
            None => panic!("fixed timestamp should be valid"),
        }
    }

    fn command_entry(description: &str, affected_node_id: Option<&str>) -> CommandEntry {
        CommandEntry {
            timestamp: fixed_timestamp(),
            description: description.to_string(),
            action_type: HistoryActionType::FileLoaded,
            affected_node_id: affected_node_id.map(str::to_string),
        }
    }

    fn display_entry() -> HistoryDisplayEntry {
        match HistoryDisplayEntry::new(
            fixed_timestamp(),
            "Loaded customers.csv",
            HistoryDisplayAction::FileLoaded,
            Some("node_1".to_string()),
        ) {
            Ok(entry) => entry,
            Err(error) => panic!("valid display facts should build: {error}"),
        }
    }

    #[test]
    fn display_action_icon_uses_display_owned_action() {
        assert_eq!(
            display_action_icon(HistoryDisplayAction::FileLoaded),
            "mdi-file-import"
        );
        assert_eq!(
            command_action_kind_icon(CommandActionKind::FileLoaded),
            "mdi-file-import"
        );
    }

    #[test]
    fn format_display_entries_uses_display_facts() {
        let output = format_history_display_export(&[display_entry()]);

        assert!(output.contains("Command History Export"));
        assert!(output.contains("Loaded customers.csv"));
        assert!(output.contains("FileLoaded"));
        assert!(output.contains("Affected Node: node_1"));
    }

    #[test]
    fn try_format_history_export_accepts_valid_command_entries() {
        let entry = command_entry("Loaded customers.csv", Some("node_1"));
        let output = match try_format_history_export(&[entry]) {
            Ok(output) => output,
            Err(error) => panic!("valid command entry should adapt: {error}"),
        };

        assert!(output.contains("Loaded customers.csv"));
        assert!(output.contains("Affected Node: node_1"));
    }

    #[test]
    fn strict_command_adapter_rejects_empty_description() {
        let entry = command_entry("   ", Some("node_1"));
        let error = match try_format_history_export(&[entry]) {
            Ok(output) => panic!("empty description should fail, got: {output}"),
            Err(error) => error,
        };

        assert_eq!(error.entry_number, FIRST_HISTORY_ENTRY_NUMBER);
        assert_eq!(error.source, HistoryDisplayEntryError::EmptyDescription);
    }

    #[test]
    fn strict_display_facts_reject_empty_affected_node_id() {
        let error = match HistoryDisplayEntry::new(
            fixed_timestamp(),
            "Loaded customers.csv",
            HistoryDisplayAction::FileLoaded,
            Some("  ".to_string()),
        ) {
            Ok(entry) => panic!("empty node id should fail, got: {entry:?}"),
            Err(error) => error,
        };

        assert_eq!(error, HistoryDisplayEntryError::EmptyAffectedNodeId);
    }

    #[test]
    fn compatibility_export_remains_infallible_for_invalid_legacy_entries() {
        let entry = command_entry("   ", Some(""));
        let output = format_history_export(&[entry]);

        assert!(output.contains("FileLoaded"));
        assert!(output.contains("Affected Node: "));
    }

    const TEST_NODE_ID: &str = "node_1";
    const OTHER_NODE_ID: &str = "node_2";
    const INITIAL_SOURCE: &str = "original";
    const UPDATED_SOURCE: &str = "node_0";
    const INITIAL_POSITION: &str = "10,20";
    const UPDATED_POSITION: &str = "30,40";
    const INITIAL_ROWS: u64 = 10;
    const UPDATED_ROWS: u64 = 12;
    const OUTPUT_COLUMNS: u64 = 3;
    const FIRST_DIFF_INDEX: usize = 0;

    fn transform(order: u32, label: &str, detail: &str) -> NodeTransformSummary {
        NodeTransformSummary {
            order,
            label: label.to_string(),
            detail: detail.to_string(),
        }
    }

    fn validation(order: u32, label: &str, detail: &str) -> NodeValidationSummary {
        NodeValidationSummary {
            order,
            label: label.to_string(),
            detail: detail.to_string(),
        }
    }

    fn durable_snapshot() -> NodeDurableSnapshot {
        NodeDurableSnapshot {
            node_id: TEST_NODE_ID.to_string(),
            label: "Clean customers".to_string(),
            input_source: INITIAL_SOURCE.to_string(),
            join_source: None,
            position: Some(INITIAL_POSITION.to_string()),
            transformations: vec![transform(0, "Trim:name", "trim whitespace")],
            validations: vec![validation(0, "Required name", "name is present")],
        }
    }

    fn history_snapshot(durable: NodeDurableSnapshot) -> NodeHistorySnapshot {
        NodeHistorySnapshot {
            durable: Some(durable),
            runtime: Some(NodeRuntimeSummary {
                output_shape: Some(NodeOutputShapeSummary {
                    rows: INITIAL_ROWS,
                    columns: OUTPUT_COLUMNS,
                }),
                cache_summary: Some("clean".to_string()),
                execution_summary: Some("Completed".to_string()),
                validation_report_summary: None,
            }),
            provenance: vec![NodeProvenanceFact {
                label: "adapter".to_string(),
                value: "csv".to_string(),
                redacted: false,
            }],
        }
    }

    fn has_path(entries: &[NodeDiffEntry], path: &str) -> bool {
        entries.iter().any(|entry| entry.path == path)
    }

    #[test]
    fn node_diff_classifies_durable_and_runtime_changes() {
        let before = history_snapshot(durable_snapshot());
        let mut after_durable = durable_snapshot();
        after_durable.input_source = UPDATED_SOURCE.to_string();
        after_durable.position = Some(UPDATED_POSITION.to_string());
        after_durable.transformations = vec![
            transform(1, "Trim:name", "trim whitespace aggressively"),
            transform(0, "Filter:active", "active only"),
        ];
        after_durable.validations =
            vec![validation(0, "Required name", "name is present and valid")];
        let mut after = history_snapshot(after_durable);
        after.runtime = Some(NodeRuntimeSummary {
            output_shape: Some(NodeOutputShapeSummary {
                rows: UPDATED_ROWS,
                columns: OUTPUT_COLUMNS,
            }),
            cache_summary: Some("dirty".to_string()),
            execution_summary: Some("Running".to_string()),
            validation_report_summary: Some("1 errors, 0 warnings".to_string()),
        });
        after.provenance = vec![NodeProvenanceFact {
            label: "adapter".to_string(),
            value: "parquet".to_string(),
            redacted: false,
        }];

        let entries = diff_node_snapshots(Some(&before), Some(&after));

        assert!(has_path(&entries, NODE_DIFF_PATH_INPUT_SOURCE));
        assert!(has_path(&entries, NODE_DIFF_PATH_POSITION));
        assert!(has_path(&entries, "transformations.Filter:active"));
        assert!(has_path(&entries, "transformations.Trim:name.order"));
        assert!(has_path(&entries, "validations.Required name"));
        assert!(has_path(&entries, NODE_DIFF_PATH_OUTPUT_SHAPE));
        assert!(has_path(&entries, "provenance.adapter"));
    }

    #[test]
    fn runtime_only_changes_do_not_create_durable_config_diffs() {
        let before = history_snapshot(durable_snapshot());
        let mut after = history_snapshot(durable_snapshot());
        after.runtime = Some(NodeRuntimeSummary {
            output_shape: Some(NodeOutputShapeSummary {
                rows: UPDATED_ROWS,
                columns: OUTPUT_COLUMNS,
            }),
            cache_summary: Some("dirty".to_string()),
            execution_summary: Some("Completed".to_string()),
            validation_report_summary: None,
        });

        let entries = diff_node_snapshots(Some(&before), Some(&after));

        assert!(entries
            .iter()
            .all(|entry| entry.section != NodeDiffSection::DurableConfig));
        assert!(has_path(&entries, NODE_DIFF_PATH_OUTPUT_SHAPE));
    }

    #[test]
    fn missing_duplicate_redacted_and_unknown_paths_fail_closed() {
        let before = history_snapshot(durable_snapshot());
        let mut duplicate = durable_snapshot();
        duplicate.transformations = vec![
            transform(0, "Trim:name", "first"),
            transform(1, "Trim:name", "second"),
        ];
        let mut after = history_snapshot(duplicate);
        after.provenance = vec![NodeProvenanceFact {
            label: "secret".to_string(),
            value: "should-not-render".to_string(),
            redacted: true,
        }];

        let missing = diff_node_snapshots(None, Some(&after));
        let entries = diff_node_snapshots(Some(&before), Some(&after));
        let unknown = unknown_node_diff_path("node.mystery");

        assert_eq!(missing[FIRST_DIFF_INDEX].kind, NodeDiffKind::Unavailable);
        assert!(entries.iter().any(|entry| {
            entry.kind == NodeDiffKind::Unavailable && entry.path == "transformations.Trim:name"
        }));
        assert!(entries.iter().any(|entry| {
            entry.kind == NodeDiffKind::Redacted && entry.path == "provenance.secret"
        }));
        assert_eq!(unknown.kind, NodeDiffKind::Unavailable);
    }

    #[test]
    fn node_timeline_filters_by_selected_node_and_rejects_empty_selection() {
        let timeline = vec![
            command_entry("Edit node", Some(TEST_NODE_ID)),
            command_entry("Edit other node", Some(OTHER_NODE_ID)),
            command_entry("Global command", None),
        ];

        let entries = node_timeline_entries(&timeline, TEST_NODE_ID)
            .expect("selected node timeline should derive");
        let error =
            node_timeline_entries(&timeline, "  ").expect_err("empty selected node id should fail");

        assert_eq!(entries.len(), FIRST_HISTORY_ENTRY_NUMBER);
        assert_eq!(entries[FIRST_DIFF_INDEX].global_index, 0);
        assert_eq!(entries[FIRST_DIFF_INDEX].affected_node_id, TEST_NODE_ID);
        assert_eq!(
            entries[FIRST_DIFF_INDEX].diff_summaries[FIRST_DIFF_INDEX].kind,
            NodeDiffKind::Unavailable,
        );
        assert_eq!(error, NodeHistoryDiffError::EmptyNodeId);
    }
}
