impl RuleCollectionService {
    /// Create a collection and add rules to it with an explicit timestamp.
    ///
    /// This is the functional core - no signals, no side effects beyond the service state.
    /// Takes plain types, returns plain types.
    pub fn create_collection_with_rules_at(
        &mut self,
        request: CreateWithRulesRequest,
    ) -> Result<CreateCollectionResult, String> {
        debug_assert!(
            !request.name.trim().is_empty(),
            "Collection name cannot be empty"
        );
        debug_assert!(
            !request.rules.is_empty(),
            "Rules collection cannot be empty"
        );

        let CreateWithRulesRequest {
            collection_id,
            name,
            description,
            tags,
            rules,
            now,
        } = request;

        // Create collection
        let collection_id = self
            .create_collection_at(CreateRequest {
                name: name.clone(),
                description,
                tags,
                created_by: Some("user".to_string()),
                collection_id,
                now,
            })
            .map_err(|e| format!("Failed to create collection: {e}"))?;

        // Add rules to the new collection
        self.add_rules_to_collection_at(&collection_id, rules.clone(), now)
            .map_err(|e| format!("Failed to add rules: {e}"))?;

        // Get updated state
        let collections = self.get_collections().into_iter().cloned().collect();
        let stats = self.get_library_stats();
        let message = format!(
            "Collection '{}' created successfully with {} rules",
            name,
            rules.len()
        );

        Ok(CreateCollectionResult {
            collection_id,
            collections,
            stats,
            message,
        })
    }
}
