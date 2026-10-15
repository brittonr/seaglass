impl RuleCollectionService {
    pub fn new_at(now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            library: RuleLibrary {
                metadata: LibraryMetadata {
                    version: "1.0.0".to_string(),
                    created_at: now,
                    updated_at: now,
                    owner: None,
                    total_collections: 0,
                    total_rules: 0,
                },
                collections: std::collections::HashMap::new(),
                global_tags: Vec::with_capacity(20), // Common tags for rule collections
                search_index: std::collections::HashMap::with_capacity(100), // Search terms for collections
                recent_collections: Vec::with_capacity(10), // Recent collection IDs
            },
            export_service: crate::rule_export::ValidationRuleExportService::new(),
        }
    }

    fn sort_collections(mut collections: Vec<&RuleCollection>) -> Vec<&RuleCollection> {
        collections.sort_unstable_by(|left, right| {
            left.name
                .cmp(&right.name)
                .then_with(|| left.id.cmp(&right.id))
        });
        collections
    }

    /// Create a new rule collection with explicit shell-owned ID and timestamp.
    pub fn create_collection_at(
        &mut self,
        request: CreateRequest,
    ) -> Result<String, RuleCollectionError> {
        debug_assert!(
            !request.name.trim().is_empty(),
            "Collection name cannot be empty"
        );
        debug_assert!(request.tags.len() <= 20, "Too many tags for collection");

        let CreateRequest {
            name,
            description,
            tags,
            created_by,
            collection_id,
            now,
        } = request;

        // Validate collection name
        if name.trim().is_empty() {
            return Err(RuleCollectionError::InvalidCollectionName(
                "Name cannot be empty".to_string(),
            ));
        }

        if self.library.collections.values().any(|c| c.name == name) {
            return Err(RuleCollectionError::CollectionAlreadyExists(name));
        }

        let collection = RuleCollection {
            id: collection_id.clone(),
            name,
            description,
            tags: tags.clone(),
            rules: Vec::with_capacity(10), // Initial capacity for typical collections
            created_at: now,
            updated_at: now,
            created_by,
            visibility: CollectionVisibility::Private,
            share_url: None,
            rule_order: Vec::with_capacity(10), // Matches rules capacity
            subcollections: Vec::with_capacity(3), // Small capacity for nested collections
            version: "1.0.0".to_string(),
            checksum: None,
            contributors: Vec::with_capacity(5), // Typical collaboration team size
        };

        self.library
            .collections
            .insert(collection_id.clone(), collection);
        self.update_metadata(now);
        self.update_search_index(&collection_id, &tags)?;

        Ok(collection_id)
    }

    /// Add rules to a collection.
    /// Tiger Style: Pre-allocate capacity for potential additions.
    pub fn add_rules_to_collection_at(
        &mut self,
        collection_id: &str,
        rules: Vec<crate::advanced::AdvancedValidationRule>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), RuleCollectionError> {
        debug_assert!(!collection_id.is_empty(), "Collection ID cannot be empty");
        debug_assert!(!rules.is_empty(), "Rules collection cannot be empty");

        let collection = self
            .library
            .collections
            .get_mut(collection_id)
            .ok_or_else(|| RuleCollectionError::CollectionNotFound(collection_id.to_string()))?;

        // Tiger Style: Reserve capacity for maximum possible additions to avoid reallocations.
        collection.rules.reserve(rules.len());
        collection.rule_order.reserve(rules.len());

        for rule in rules {
            // Check if rule already exists (by ID)
            if !collection.rules.iter().any(|r| r.id == rule.id) {
                collection.rule_order.push(rule.id.clone());
                collection.rules.push(rule);
            }
        }

        collection.updated_at = now;
        self.update_metadata(now);

        Ok(())
    }

    /// Remove rules from a collection.
    pub fn remove_rules_from_collection_at(
        &mut self,
        collection_id: &str,
        rule_ids: Vec<String>,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), RuleCollectionError> {
        debug_assert!(!collection_id.is_empty(), "Collection ID cannot be empty");
        debug_assert!(!rule_ids.is_empty(), "Rule IDs collection cannot be empty");

        let collection = self
            .library
            .collections
            .get_mut(collection_id)
            .ok_or_else(|| RuleCollectionError::CollectionNotFound(collection_id.to_string()))?;

        for rule_id in &rule_ids {
            collection.rules.retain(|r| r.id != *rule_id);
            collection.rule_order.retain(|id| id != rule_id);
        }

        collection.updated_at = now;
        self.update_metadata(now);

        Ok(())
    }

    /// Get all collections
    pub fn get_collections(&self) -> Vec<&RuleCollection> {
        Self::sort_collections(self.library.collections.values().collect())
    }

    /// Get a specific collection
    pub fn get_collection(
        &self,
        collection_id: &str,
    ) -> Result<&RuleCollection, RuleCollectionError> {
        self.library
            .collections
            .get(collection_id)
            .ok_or_else(|| RuleCollectionError::CollectionNotFound(collection_id.to_string()))
    }

    /// Search collections by name, tags, or rule content
    pub fn search_collections(&self, query: &str) -> Vec<&RuleCollection> {
        debug_assert!(!query.trim().is_empty(), "Search query cannot be empty");
        debug_assert!(query.len() <= 1000, "Search query too long");

        let query_lower = query.to_lowercase();

        let matched = self
            .library
            .collections
            .values()
            .filter(|collection| {
                // Search in name
                collection.name.to_lowercase().contains(&query_lower) ||
                // Search in description
                collection.description.as_ref().is_some_and(|desc| desc.to_lowercase().contains(&query_lower)) ||
                // Search in tags
                collection.tags.iter().any(|tag| tag.to_lowercase().contains(&query_lower)) ||
                // Search in rule names and descriptions
                collection.rules.iter().any(|rule| {
                    rule.name.to_lowercase().contains(&query_lower) ||
                    rule.description.to_lowercase().contains(&query_lower)
                })
            })
            .collect();

        Self::sort_collections(matched)
    }

    /// Filter collections by tags
    pub fn filter_by_tags(&self, tags: Vec<String>) -> Vec<&RuleCollection> {
        debug_assert!(!tags.is_empty(), "Tags collection cannot be empty");
        debug_assert!(
            tags.iter().all(|tag| !tag.trim().is_empty()),
            "All tags must be non-empty"
        );

        let matched = self
            .library
            .collections
            .values()
            .filter(|collection| tags.iter().any(|tag| collection.tags.contains(tag)))
            .collect();

        Self::sort_collections(matched)
    }
}
