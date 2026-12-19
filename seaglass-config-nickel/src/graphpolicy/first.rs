
const BUILTIN_INPUT_ORIGINAL: &str = "original";
const BUILTIN_INPUT_FILE: &str = "file";
const FIELD_ID: &str = "id";
const FIELD_NAME: &str = "name";
const FIELD_INPUT_SOURCE: &str = "input_source";
const FIELD_JOIN_SOURCE: &str = "join_source";
const FIELD_TRANSFORMATIONS: &str = "transformations";
const FIELD_VALIDATIONS: &str = "validations";
const FIELD_INDEX: &str = "index";
const FIELD_TYPE: &str = "type";
const FIELD_OUTPUT_MODE: &str = "output_mode";
const FIELD_CUSTOM_COLUMN: &str = "customcolumn";
const FIELD_COLOR: &str = "color";
const FIELD_TAGS: &str = "tags";
const FIELD_ENABLED: &str = "enabled";
const FIELD_PARAMS: &str = "params";
const FIELD_WHERE_CLAUSE: &str = "where_clause";
const FIELD_CONDITION: &str = "condition";
const FIELD_JOIN_TYPE: &str = "join_type";
const FIELD_LEFT_ON: &str = "left_on";
const FIELD_RIGHT_ON: &str = "right_on";
const FIELD_SUFFIX: &str = "suffix";
const FIELD_STATE_MACHINE: &str = "state_machine";
const FIELD_NODE_TRACES: &str = "node_traces";
const FIELD_NODE_ID: &str = "node_id";
const FIELD_INITIAL: &str = "initial";
const FIELD_FINAL_STATE: &str = "final";
const FIELD_FROM: &str = "from";
const FIELD_TO: &str = "to";
const FIELD_EVENT: &str = "event";
const FIELD_MESSAGE: &str = "message";
const FIELD_TRANSITIONS: &str = "transitions";
const FIELD_SINKS: &str = "sinks";
const FIELD_ROLE_METADATA: &str = "role_metadata";
const FIELD_ROLE: &str = "role";
const FIELD_PROVIDER: &str = "provider";
const FIELD_AUTHORITY: &str = "authority";
const FIELD_ACCEPTED_SCHEMA: &str = "accepted_schema";
const FIELD_COMPATIBILITY_NODE_ID: &str = "compatibility_node_id";
const FIELD_OUTPUT_POLICY: &str = "output_policy";
const FIELD_COLUMNS: &str = "columns";
const FIELD_INPUT_HASH: &str = "input_hash";
const FIELD_OUTPUT_HASH: &str = "output_hash";
const FIELD_DIRTY: &str = "dirty";
const NODE_ID_UNKNOWN: &str = "<unknown>";
const UNMATCHED_SUFFIX: &str = ":unmatched";
const PARENT_TRAVERSAL: &str = "..";
const PATH_SEPARATOR_UNIX: char = '/';
const PATH_SEPARATOR_WINDOWS: char = '\\';
const STATE_IDLE: &str = "idle";
const STATE_ERROR: &str = "error";
const STATE_COMPLETED: &str = "completed";
const STATE_CACHED: &str = "cached";
const EVENT_CACHE_HIT: &str = "cache_hit";
const EVENT_COMPLETE: &str = "complete";
const EVENT_MARK_DIRTY: &str = "mark_dirty";
const ROLE_SINK: &str = "sink";
const ROLE_OUTPUT_CONSUMES_ROWS: &str = "consumes_rows";
const TRANSFORM_CONDITIONAL_SPLIT: &str = "ConditionalSplit";
const TRANSFORM_FILTER: &str = "Filter";
const TRANSFORM_JOIN: &str = "Join";
const DECLARED_EXTENSION_PLUGIN_PREFIX: &str = "plugin:";
const DECLARED_EXTENSION_CUSTOM_PREFIX: &str = "custom:";
const DECLARED_EXTENSION_QUALIFIER_SEPARATOR: char = '.';
const DECLARED_EXTENSION_MARKERS: &str =
    "plugin:<provider>.<transform> or custom:<provider>.<transform>";
const BUILTIN_TRANSFORM_NAMES: &[&str] = &[
    "Replace",
    "Trim",
    "UpperCase",
    "LowerCase",
    "Capitalize",
    "Substring",
    "PadLeft",
    "PadRight",
    "Concatenate",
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
    "Sort",
    "Deduplicate",
    "Export",
    "SqlQuery",
    "ProviderTransform",
    "Aggregate",
    "ComputedColumn",
    "Join",
    "ConditionalSplit",
    "Sum",
    "Count",
    "Average",
    "Min",
    "Max",
    "GroupBy",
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
const JOIN_TYPE_INNER: &str = "inner";
const JOIN_TYPE_LEFT: &str = "left";
const JOIN_TYPE_RIGHT: &str = "right";
const JOIN_TYPE_FULL: &str = "full";
const JOIN_TYPE_OUTER: &str = "outer";
const JOIN_TYPE_FULL_OUTER: &str = "full_outer";
const JOIN_TYPE_CROSS: &str = "cross";
const MAX_JOIN_KEYS: usize = 16;
const MAX_JOIN_COLUMN_LIST_JSON_BYTES: usize = 10_000;
const INTEGER_FRACTION: f64 = 0.0;
const COLOR_PREFIX: char = '#';
const COLOR_HEX_DIGIT_COUNT: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineGraphFacts {
    pub nodes: Vec<NodeGraphFact>,
    pub sinks: Vec<SinkIntentFact>,
    pub state_machine: Option<PipelineStateMachineFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformNamePolicy {
    known_names: std::collections::BTreeSet<String>,
}

impl TransformNamePolicy {
    pub fn strict_builtin() -> Self {
        let mut known_names = std::collections::BTreeSet::new();
        known_names.extend(
            BUILTIN_TRANSFORM_NAMES
                .iter()
                .map(|name| (*name).to_string()),
        );
        Self { known_names }
    }

    pub fn with_additional_known_names<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.extend_known_names(names);
        self
    }

    pub fn extend_known_names<I, S>(&mut self, names: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        for name in names {
            let name = name.as_ref();
            if transform_name_has_supported_syntax(name) {
                self.known_names.insert(name.to_string());
            }
        }
    }

    fn is_known(&self, name: &str) -> bool {
        self.known_names.contains(name)
    }

    /// The known name a mistyped `name` most likely meant: one that differs only in
    /// letter case, otherwise the closest within the allowed edits. Ties go to the
    /// alphabetically first name, so the suggestion is deterministic.
    fn closest_known(&self, name: &str) -> Option<&str> {
        seaglass_kernel::suggest::closest_name(name, self.known_names.iter().map(String::as_str))
    }
}

impl Default for TransformNamePolicy {
    fn default() -> Self {
        Self::strict_builtin()
    }
}

