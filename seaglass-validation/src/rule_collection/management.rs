impl RuleCollectionService {
    /// Share a collection (generate shareable URL) with an explicit timestamp.
    pub fn share_collection_at(
        &mut self,
        collection_id: &str,
        visibility: CollectionVisibility,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<String, RuleCollectionError> {
        debug_assert!(!collection_id.is_empty(), "Collection ID cannot be empty");
        debug_assert!(
            self.library.collections.contains_key(collection_id),
            "Collection must exist"
        );

        let collection = self
            .library
            .collections
            .get_mut(collection_id)
            .ok_or_else(|| RuleCollectionError::CollectionNotFound(collection_id.to_string()))?;

        collection.visibility = visibility;

        // Generate a shareable URL (in real implementation, this would be a proper URL)
        let share_url = format!("seaglass://collections/{collection_id}");
        collection.share_url = Some(share_url.clone());
        collection.updated_at = now;

        Ok(share_url)
    }

    /// Update collection metadata with an explicit timestamp.
    pub fn update_collection_at(
        &mut self,
        request: UpdateRequest<'_>,
    ) -> Result<(), RuleCollectionError> {
        debug_assert!(
            !request.collection_id.is_empty(),
            "Collection ID cannot be empty"
        );
        debug_assert!(
            request.name.is_some()
                || request.description.is_some()
                || request.tags.is_some()
                || request.visibility.is_some(),
            "At least one update parameter must be provided"
        );

        let UpdateRequest {
            collection_id,
            name,
            description,
            tags,
            visibility,
            now,
        } = request;

        // Check for name conflicts first
        if let Some(ref new_name) = name {
            if self
                .library
                .collections
                .values()
                .any(|c| c.id != collection_id && c.name == *new_name)
            {
                return Err(RuleCollectionError::CollectionAlreadyExists(
                    new_name.clone(),
                ));
            }
        }

        // Update search index for tags if needed
        if let Some(ref new_tags) = tags {
            self.update_search_index(collection_id, new_tags)?;
        }

        // Now get mutable reference and update
        let collection = self
            .library
            .collections
            .get_mut(collection_id)
            .ok_or_else(|| RuleCollectionError::CollectionNotFound(collection_id.to_string()))?;

        if let Some(new_name) = name {
            collection.name = new_name;
        }

        if let Some(new_description) = description {
            collection.description = Some(new_description);
        }

        if let Some(new_tags) = tags {
            collection.tags = new_tags;
        }

        if let Some(new_visibility) = visibility {
            collection.visibility = new_visibility;
        }

        collection.updated_at = now;
        self.update_metadata(now);

        Ok(())
    }

    /// Delete a collection with an explicit timestamp.
    pub fn delete_collection_at(
        &mut self,
        collection_id: &str,
        now: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), RuleCollectionError> {
        debug_assert!(!collection_id.is_empty(), "Collection ID cannot be empty");
        debug_assert!(
            self.library.collections.contains_key(collection_id),
            "Collection must exist before deletion"
        );

        if !self.library.collections.contains_key(collection_id) {
            return Err(RuleCollectionError::CollectionNotFound(
                collection_id.to_string(),
            ));
        }

        self.library.collections.remove(collection_id);
        self.library
            .recent_collections
            .retain(|id| id != collection_id);
        self.update_metadata(now);

        // Clean up search index
        self.library
            .search_index
            .values_mut()
            .for_each(|collection_ids| {
                collection_ids.retain(|id| id != collection_id);
            });

        Ok(())
    }

    /// Get library statistics
    pub fn get_library_stats(&self) -> LibraryStats {
        let total_rules = self
            .library
            .collections
            .values()
            .map(|c| c.rules.len())
            .sum();

        let tag_usage = self
            .library
            .collections
            .values()
            .flat_map(|collection| &collection.tags)
            .fold(std::collections::HashMap::new(), |mut acc, tag| {
                *acc.entry(tag.clone()).or_insert(0) += 1;
                acc
            });

        LibraryStats {
            total_collections: self.library.collections.len(),
            total_rules,
            total_tags: self.library.global_tags.len(),
            tag_usage,
            recent_collections: self.library.recent_collections.clone(),
        }
    }

    // Private helper methods

    fn update_metadata(&mut self, now: chrono::DateTime<chrono::Utc>) {
        self.library.metadata.updated_at = now;
        self.library.metadata.total_collections = self.library.collections.len();
        self.library.metadata.total_rules = self
            .library
            .collections
            .values()
            .map(|c| c.rules.len())
            .sum();
    }

    fn update_search_index(
        &mut self,
        collection_id: &str,
        tags: &[String],
    ) -> Result<(), RuleCollectionError> {
        // Update global tags and search index
        for tag in tags {
            if !self.library.global_tags.contains(tag) {
                self.library.global_tags.push(tag.clone());
            }

            self.library
                .search_index
                .entry(tag.clone())
                .or_default()
                .push(collection_id.to_string());
        }

        Ok(())
    }
}
