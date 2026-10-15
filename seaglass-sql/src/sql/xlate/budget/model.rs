/// Default maximum recursive AST depth accepted before Polars translation.
pub const DEFAULT_MAX_SQL_TRANSLATION_DEPTH: u32 = 128;

/// Default maximum AST nodes accepted before Polars translation.
pub const DEFAULT_MAX_SQL_TRANSLATION_NODES: u32 = 10_000;

/// Default maximum items accepted in one SQL `IN (...)` list.
pub const DEFAULT_MAX_SQL_IN_LIST_ITEMS: u32 = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationLimits {
    pub max_depth: u32,
    pub max_nodes: u32,
    pub max_in_list_items: u32,
}

impl Default for TranslationLimits {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_SQL_TRANSLATION_DEPTH,
            max_nodes: DEFAULT_MAX_SQL_TRANSLATION_NODES,
            max_in_list_items: DEFAULT_MAX_SQL_IN_LIST_ITEMS,
        }
    }
}
