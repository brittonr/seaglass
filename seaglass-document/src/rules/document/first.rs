/// Maximum collections per library.
const MAX_COLLECTIONS: usize = 500;
/// Maximum rules per collection.
const MAX_RULES_PER_COLLECTION: usize = 200;

/// Caller-owned payload for creating a rule collection with explicit metadata.
pub struct NewCollection<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub tags: &'a [String],
    pub visibility: &'a str,
    pub now_rfc3339: &'a str,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
struct RuleDocumentSpec;

impl AutomergeDocumentSpec for RuleDocumentSpec {
    type Snapshot = serde_json::Value;
    const CACHE_MISSING_ERROR: &'static str = "rule document cache missing";

    fn materialize(doc: &automerge::AutoCommit) -> Result<Self::Snapshot, crate::common::error::DocumentError> {
        super::materialize::materialize(doc)
    }
}

/// Automerge-backed rule library document.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "compatibility API preserves the established domain-qualified public name"))]
pub struct RuleDocument {
    inner: crate::common::cached_document::CachedAutomergeDocument<RuleDocumentSpec>,
}

impl RuleDocument {
    fn from_doc(doc: automerge::AutoCommit) -> Self {
        Self {
            inner: crate::common::cached_document::CachedAutomergeDocument::new(doc),
        }
    }

    /// Create an empty rule library document.
    pub fn new() -> Self {
        let val = serde_json::json!({
            "metadata": { "version": "1.0.0" },
            "global_tags": [],
            "collections": {}
        });
        let doc = match super::hydrate::try_hydrate(&val) {
            Ok(doc) => doc,
            Err(_) => automerge::AutoCommit::new(),
        };
        Self::from_doc(doc)
    }

    /// Load from Automerge binary bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, crate::common::error::DocumentError> {
        crate::common::cached_document::CachedAutomergeDocument::load(bytes).map(|inner| Self { inner })
    }

    /// Import from a serde_json::Value (caller serializes RuleLibrary first).
    pub fn from_value(value: &serde_json::Value) -> Result<Self, crate::common::error::DocumentError> {
        Self::try_from_value(value)
    }

    /// Fallibly import from a serde_json::Value.
    pub fn try_from_value(value: &serde_json::Value) -> Result<Self, crate::common::error::DocumentError> {
        super::hydrate::try_hydrate(value).map(Self::from_doc)
    }

    /// Materialize the library as JSON (cached).
    pub fn materialize(&mut self) -> Result<&serde_json::Value, crate::common::error::DocumentError> {
        self.inner.materialize()
    }

    /// Materialize fresh, bypassing cache.
    pub fn materialize_fresh(&self) -> Result<serde_json::Value, crate::common::error::DocumentError> {
        self.inner.materialize_fresh()
    }

    /// Save to bytes.
    pub fn save(&mut self) -> Vec<u8> {
        self.inner.save()
    }

    /// Save incremental.
    pub fn save_incremental(&mut self) -> Vec<u8> {
        self.inner.save_incremental()
    }

    /// Get heads for undo.
    pub fn get_heads(&mut self) -> Vec<automerge::ChangeHash> {
        self.inner.get_heads()
    }

    /// Fork at heads for undo/redo.
    pub fn fork_at(&mut self, heads: &[automerge::ChangeHash]) -> Result<Self, crate::common::error::DocumentError> {
        self.inner.fork_at(heads).map(|inner| Self { inner })
    }

    // -----------------------------------------------------------------------
    // Collection mutations
    // -----------------------------------------------------------------------

    /// Create a new collection. Returns the generated ID.
    pub fn create_collection_at(
        &mut self,
        collection: &NewCollection<'_>,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_new_collection(collection)?;

        // Capacity check
        let val = self.materialize_fresh()?;
        let coll_count = val["collections"].as_object().map_or(0, |m| m.len());
        if coll_count >= MAX_COLLECTIONS {
            return Err(crate::common::error::DocumentError::CapacityExceeded(
                "maximum collections reached".into(),
            ));
        }
        if val["collections"].get(collection.id).is_some() {
            return Err(crate::common::error::DocumentError::ValidationError(format!(
                "rule collection '{}' already exists",
                collection.id
            )));
        }

        self.mutate_raw_for_storage(|doc| {
            let colls_obj = match get_map(doc, &automerge::ROOT, super::schema::COLLECTIONS)? {
                Some(obj) => obj,
                None => put_map(doc, &automerge::ROOT, super::schema::COLLECTIONS)?,
            };

            let coll_obj = put_map(doc, &colls_obj, collection.id)?;
            put_string(doc, &coll_obj, super::schema::ID, Some(collection.id))?;
            put_string(doc, &coll_obj, super::schema::NAME, Some(collection.name))?;
            put_string(doc, &coll_obj, super::schema::DESCRIPTION, collection.description)?;
            put_string(doc, &coll_obj, super::schema::VISIBILITY, Some(collection.visibility))?;
            put_string(doc, &coll_obj, super::schema::VERSION, Some("1.0.0"))?;

            put_string(doc, &coll_obj, super::schema::CREATED_AT, Some(collection.now_rfc3339))?;
            put_string(doc, &coll_obj, super::schema::UPDATED_AT, Some(collection.now_rfc3339))?;

            // Tags
            let tags_list = put_list(doc, &coll_obj, super::schema::TAGS)?;
            for (i, tag) in collection.tags.iter().enumerate() {
                insert_string_in_list(doc, &tags_list, i, tag.as_str())?;
            }

            // Empty lists
            put_list(doc, &coll_obj, super::schema::RULES)?;
            put_list(doc, &coll_obj, super::schema::RULE_ORDER)?;
            put_list(doc, &coll_obj, super::schema::SUBCOLLECTIONS)?;
            put_list(doc, &coll_obj, super::schema::CONTRIBUTORS)?;

            Ok(())
        })
    }

    /// Delete a collection by ID.
    pub fn delete_collection(&mut self, collection_id: &str) -> Result<(), crate::common::error::DocumentError> {
        validate_collection_id(collection_id)?;
        self.materialize_fresh()?;

        self.mutate_raw_for_storage(|doc| {
            let colls_obj = get_map(doc, &automerge::ROOT, super::schema::COLLECTIONS)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("collections map".into()))?;
            doc.delete(&colls_obj, collection_id)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete collection: {e}")))?;
            Ok(())
        })
    }

    /// Add a rule (as JSON) to a collection.
    pub fn add_rule(
        &mut self,
        collection_id: &str,
        rule: &serde_json::Value,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_collection_id(collection_id)?;
        validate_rule_json(rule)?;
        let val = self.materialize_fresh()?;
        validate_rule_can_be_added(&val, collection_id, rule)?;

        self.mutate_raw_for_storage(|doc| {
            let colls_obj = get_map(doc, &automerge::ROOT, super::schema::COLLECTIONS)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("collections map".into()))?;
            let coll_obj = get_map(doc, &colls_obj, collection_id)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("collection '{collection_id}'")))?;

            let rules_list = match get_list(doc, &coll_obj, super::schema::RULES)? {
                Some(list) => list,
                None => put_list(doc, &coll_obj, super::schema::RULES)?,
            };

            // Capacity check
            let rule_count = doc.length(&rules_list);
            if rule_count >= MAX_RULES_PER_COLLECTION {
                return Err(crate::common::error::DocumentError::CapacityExceeded(
                    "maximum rules per collection reached".into(),
                ));
            }

            let rule_obj = doc
                .insert_object(&rules_list, rule_count, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert rule: {e}")))?;

            let rule_id = rule.get("id").and_then(|v| v.as_str()).ok_or_else(|| {
                crate::common::error::DocumentError::ValidationError("rule id must be a string".to_string())
            })?;
            put_string(doc, &rule_obj, super::schema::ID, Some(rule_id))?;

            let json_str = serde_json::to_string(rule)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("serialize rule JSON: {e}")))?;
            put_string(doc, &rule_obj, super::schema::RULE_JSON, Some(&json_str))?;

            Ok(())
        })
    }

    /// Remove a rule from a collection by rule ID.
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "compatibility method preserves the established collection id and rule id argument order"))]
    pub fn remove_rule(&mut self, collection_id: &str, rule_id: &str) -> Result<(), crate::common::error::DocumentError> {
        validate_collection_id(collection_id)?;
        validate_rule_id(rule_id)?;
        self.materialize_fresh()?;

        let colls_obj = get_map(self.doc(), &automerge::ROOT, super::schema::COLLECTIONS)?
            .ok_or_else(|| crate::common::error::DocumentError::NotFound("collections map".into()))?;
        let coll_obj = get_map(self.doc(), &colls_obj, collection_id)?
            .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("collection '{collection_id}'")))?;
        let rules_list = get_list(self.doc(), &coll_obj, super::schema::RULES)?
            .ok_or_else(|| crate::common::error::DocumentError::NotFound("rules list".into()))?;

        let len = self.doc().length(&rules_list);
        let mut target_index = None;
        for i in 0..len {
            let rule_obj = get_list_map(self.doc(), &rules_list, i)?.ok_or_else(|| {
                crate::common::error::DocumentError::MaterializeError(format!("rule at index {i} must be a map"))
            })?;
            let id = get_string(self.doc(), &rule_obj, super::schema::ID)?.ok_or_else(|| {
                crate::common::error::DocumentError::MaterializeError(format!(
                    "rule at index {i} stored id must be a string"
                ))
            })?;
            if id.is_empty() {
                return Err(crate::common::error::DocumentError::MaterializeError(format!(
                    "rule at index {i} stored id must not be empty"
                )));
            }
            if id == rule_id {
                target_index = Some(i);
            }
        }

        let Some(index) = target_index else {
            return Err(crate::common::error::DocumentError::NotFound(format!(
                "rule '{rule_id}' in collection '{collection_id}'"
            )));
        };

        self.mutate_raw_for_storage(|doc| {
            doc.delete(&rules_list, index)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete rule: {e}")))?;
            Ok(())
        })
    }

    /// Access raw doc immutably for storage inspection.
    pub fn doc(&self) -> &automerge::AutoCommit {
        self.inner.doc()
    }

    pub(crate) fn mutate_raw_for_storage<F, T>(&mut self, operation: F) -> Result<T, crate::common::error::DocumentError>
    where
        F: FnOnce(&mut automerge::AutoCommit) -> Result<T, crate::common::error::DocumentError>,
    {
        self.inner.mutate_raw_for_storage(operation)
    }

    /// Access raw storage for explicit corruption fixtures only.
    ///
    /// This is not an approved production mutation path; use typed mutation
    /// methods for normal document changes.
    #[doc(hidden)]
    pub fn raw_doc_for_corruption_fixture(&mut self) -> &mut automerge::AutoCommit {
        self.inner.raw_doc_for_corruption_fixture()
    }
}
