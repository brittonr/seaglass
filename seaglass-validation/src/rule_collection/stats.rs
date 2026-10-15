#[derive(Debug, Clone, PartialEq)]
pub struct LibraryStats {
    pub total_collections: usize,
    pub total_rules: usize,
    pub total_tags: usize,
    pub tag_usage: std::collections::HashMap<String, usize>,
    pub recent_collections: Vec<String>,
}

/// Result of creating a collection with rules
#[derive(Debug, Clone)]
pub struct CreateCollectionResult {
    pub collection_id: String,
    pub collections: Vec<RuleCollection>,
    pub stats: LibraryStats,
    pub message: String,
}
