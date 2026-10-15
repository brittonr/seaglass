// Domain repair for RuleDocument merges.
//
// Independent documents create distinct `collections` map objects under the
// Automerge root. A raw merge keeps both objects as a root-key conflict, while
// normal materialization exposes only one winner. The owner repairs that
// representation by copying missing collections from both pre-merge snapshots
// into the visible map after Automerge preserves shared-history edits.

impl RuleDocument {
    /// Merge another RuleDocument into this one.
    ///
    /// Automerge preserves shared-history edits. Independent documents can
    /// conflict on the root `collections` object, so missing collections from
    /// both pre-merge snapshots are repaired into the visible merged object.
    pub fn merge(
        &mut self,
        other: &mut RuleDocument,
    ) -> Result<(), crate::common::error::DocumentError> {
        let ours = self.materialize_fresh()?;
        let incoming = other.materialize_fresh()?;
        self.inner
            .merge_after_materialization_preflight(&mut other.inner)?;
        self.merge_missing_collections_from(&ours)?;
        self.merge_missing_collections_from(&incoming)
    }

    fn merge_missing_collections_from(
        &mut self,
        snapshot: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        let visible = self.materialize_fresh()?;
        let mut existing_ids = visible
            .get("collections")
            .and_then(serde_json::Value::as_object)
            .map(|collections| collections.keys().cloned().collect::<Vec<String>>())
            .unwrap_or_default();
        let Some(collections) = snapshot
            .get("collections")
            .and_then(serde_json::Value::as_object)
        else {
            return Ok(());
        };
        for (collection_id, collection) in collections {
            if collection_id.is_empty() || existing_ids.iter().any(|id| id == collection_id) {
                continue;
            }
            self.copy_collection_from_snapshot(collection_id, collection)?;
            existing_ids.push(collection_id.clone());
        }
        Ok(())
    }

    fn copy_collection_from_snapshot(
        &mut self,
        collection_id: &str,
        collection: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        debug_assert!(!collection_id.is_empty(), "collection id must not be empty");
        self.mutate_raw_for_storage(|doc| {
            let collections = get_map(doc, &automerge::ROOT, super::schema::COLLECTIONS)?
                .ok_or_else(|| {
                    crate::common::error::DocumentError::NotFound("collections map".to_string())
                })?;
            let collection_object = put_map(doc, &collections, collection_id)?;
            super::writer::hydrate_collection(doc, &collection_object, collection)
        })
    }
}
