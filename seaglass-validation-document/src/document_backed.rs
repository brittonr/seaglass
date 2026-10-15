//! Document-backed rule collection service.
//!
//! Wraps `RuleDocument` from seaglass-document and provides high-level
//! rule management operations backed by Automerge transactions.
//! This crate is the authoritative owner for document-backed validation
//! rule service behavior; facade crates should re-export or delegate here.

use chrono::{DateTime, Utc};
use seaglass_document::rules::document::NewCollection;
use seaglass_document::rules::RuleDocument;
use seaglass_validation_core::advanced::rules::AdvancedValidationRule;
use serde::Serialize;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DocumentStorageError {
    #[error("Document storage error: {0}")]
    Storage(String),

    #[error("Collection not found: {0}")]
    CollectionNotFound(String),

    #[error("Rule not found in collection: {rule_id} in {collection_id}")]
    RuleNotFound {
        rule_id: String,
        collection_id: String,
    },

    #[error("Serialization error: {0}")]
    Serialization(String),
}

/// Parameters for creating a new rule collection.
pub struct CreateCollectionParams<'a> {
    pub collection_id: &'a str,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub tags: &'a [String],
    pub visibility: &'a str,
    pub created_at: DateTime<Utc>,
}

/// Rule collection service backed by an Automerge `RuleDocument`.
///
/// Mutations go through the document's Automerge transactions.
/// The materialized JSON can be deserialized into `RuleLibrary`
/// by the caller when needed.
pub struct DocumentBackedRuleService {
    document: RuleDocument,
}

impl DocumentBackedRuleService {
    pub fn new() -> Self {
        Self {
            document: RuleDocument::new(),
        }
    }

    pub fn from_document(document: RuleDocument) -> Self {
        Self { document }
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DocumentStorageError> {
        let doc = RuleDocument::from_bytes(bytes)
            .map_err(|e| DocumentStorageError::Storage(format!("Failed to load .sgr: {e}")))?;
        Ok(Self { document: doc })
    }

    pub fn from_json(value: &serde_json::Value) -> Result<Self, DocumentStorageError> {
        let document = RuleDocument::from_value(value)
            .map_err(|e| DocumentStorageError::Storage(format!("Failed to import rules: {e}")))?;
        Ok(Self { document })
    }

    pub fn save(&mut self) -> Vec<u8> {
        self.document.save()
    }

    pub fn materialize(&mut self) -> Result<&serde_json::Value, DocumentStorageError> {
        self.document
            .materialize()
            .map_err(|e| DocumentStorageError::Storage(format!("Materialize rules: {e}")))
    }

    pub fn document(&self) -> &RuleDocument {
        &self.document
    }

    pub fn document_mut(&mut self) -> &mut RuleDocument {
        &mut self.document
    }

    pub fn merge(&mut self, other: &mut RuleDocument) -> Result<(), DocumentStorageError> {
        self.document
            .merge(other)
            .map_err(|e| DocumentStorageError::Storage(format!("Merge failed: {e}")))
    }

    // -----------------------------------------------------------------------
    // Collection operations
    // -----------------------------------------------------------------------

    pub fn create_collection_at(
        &mut self,
        params: &CreateCollectionParams<'_>,
    ) -> Result<String, DocumentStorageError> {
        validate_create_collection_params(params)?;

        reject_duplicate_collection_name(&self.document, params.name)?;

        let created_at_rfc3339 = params.created_at.to_rfc3339();
        self.document
            .create_collection_at(&NewCollection {
                id: params.collection_id,
                name: params.name,
                description: params.description,
                tags: params.tags,
                visibility: params.visibility,
                now_rfc3339: &created_at_rfc3339,
            })
            .map_err(|e| DocumentStorageError::Storage(format!("{e}")))?;

        Ok(params.collection_id.to_string())
    }

    pub fn delete_collection(&mut self, collection_id: &str) -> Result<(), DocumentStorageError> {
        ensure_collection_exists(&self.document, collection_id)?;
        self.document
            .delete_collection(collection_id)
            .map_err(|e| DocumentStorageError::CollectionNotFound(format!("{e}")))
    }

    pub fn add_rule(
        &mut self,
        collection_id: &str,
        rule_json: &serde_json::Value,
    ) -> Result<(), DocumentStorageError> {
        ensure_collection_exists(&self.document, collection_id)?;
        self.document
            .add_rule(collection_id, rule_json)
            .map_err(|e| DocumentStorageError::Storage(format!("{e}")))
    }

    pub fn add_typed_rule(
        &mut self,
        collection_id: &str,
        rule: &AdvancedValidationRule,
    ) -> Result<(), DocumentStorageError> {
        let rule_json = serialize_rule(rule)?;
        self.add_rule(collection_id, &rule_json)
    }

    pub fn remove_rule(
        &mut self,
        collection_id: &str,
        rule_id: &str,
    ) -> Result<(), DocumentStorageError> {
        ensure_collection_exists(&self.document, collection_id)?;
        self.document
            .remove_rule(collection_id, rule_id)
            .map_err(|_| DocumentStorageError::RuleNotFound {
                rule_id: rule_id.to_string(),
                collection_id: collection_id.to_string(),
            })
    }

    pub fn collection_count(&mut self) -> Result<u32, DocumentStorageError> {
        let val = self.materialize()?;
        let item_count = val["collections"].as_object().map_or(0, |m| m.len());
        match u32::try_from(item_count) {
            Ok(count) => Ok(count),
            Err(_) => Err(DocumentStorageError::Storage(format!(
                "Collection count exceeds u32 range: {item_count}"
            ))),
        }
    }

    pub fn collection_ids(&mut self) -> Result<Vec<String>, DocumentStorageError> {
        let val = self.materialize()?;
        let mut ids: Vec<_> = val["collections"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        ids.sort();
        Ok(ids)
    }
}

fn ensure_collection_exists(
    document: &RuleDocument,
    collection_id: &str,
) -> Result<(), DocumentStorageError> {
    let materialized = document
        .materialize_fresh()
        .map_err(|error| DocumentStorageError::Storage(format!("Materialize rules: {error}")))?;
    if collection_exists_in_materialized(&materialized, collection_id)? {
        Ok(())
    } else {
        Err(DocumentStorageError::CollectionNotFound(
            collection_id.to_string(),
        ))
    }
}

fn collection_exists_in_materialized(
    materialized: &serde_json::Value,
    collection_id: &str,
) -> Result<bool, DocumentStorageError> {
    let collections = materialized
        .get("collections")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| {
            DocumentStorageError::Storage("rule document collections must be an object".to_string())
        })?;
    Ok(collections.contains_key(collection_id))
}

fn serialize_rule(
    rule: &AdvancedValidationRule,
) -> Result<serde_json::Value, DocumentStorageError> {
    serialize_rule_value(rule)
}

fn serialize_rule_value<T>(rule: &T) -> Result<serde_json::Value, DocumentStorageError>
where
    T: Serialize + ?Sized,
{
    serde_json::to_value(rule)
        .map_err(|error| DocumentStorageError::Serialization(format!("Serialize rule: {error}")))
}

fn reject_duplicate_collection_name(
    document: &RuleDocument,
    name: &str,
) -> Result<(), DocumentStorageError> {
    let materialized = document
        .materialize_fresh()
        .map_err(|error| DocumentStorageError::Storage(format!("Materialize rules: {error}")))?;
    let Some(collections) = materialized
        .get("collections")
        .and_then(|value| value.as_object())
    else {
        return Ok(());
    };
    for collection in collections.values() {
        if collection.get("name").and_then(serde_json::Value::as_str) == Some(name) {
            return Err(DocumentStorageError::Storage(format!(
                "rule collection name '{name}' already exists"
            )));
        }
    }
    Ok(())
}

fn validate_create_collection_params(
    params: &CreateCollectionParams<'_>,
) -> Result<(), DocumentStorageError> {
    if params.collection_id.is_empty() {
        return Err(DocumentStorageError::Storage(
            "rule collection id must not be empty".to_string(),
        ));
    }
    if params.name.is_empty() {
        return Err(DocumentStorageError::Storage(
            "rule collection name must not be empty".to_string(),
        ));
    }
    if params.visibility.is_empty() {
        return Err(DocumentStorageError::Storage(
            "rule collection visibility must not be empty".to_string(),
        ));
    }
    for (index, tag) in params.tags.iter().enumerate() {
        if tag.is_empty() {
            return Err(DocumentStorageError::Storage(format!(
                "rule collection tag {index} must not be empty"
            )));
        }
    }
    Ok(())
}

impl Default for DocumentBackedRuleService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{serialize_rule_value, DocumentStorageError};
    use serde::ser::{Error as SerializeError, Serializer};
    use serde::Serialize;

    const SERIALIZATION_FAILURE_MESSAGE: &str = "synthetic serialization failure";

    struct FailingRule;

    impl Serialize for FailingRule {
        fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            Err(SerializeError::custom(SERIALIZATION_FAILURE_MESSAGE))
        }
    }

    #[test]
    fn serialize_rule_value_maps_serialization_errors() {
        let error = serialize_rule_value(&FailingRule)
            .expect_err("synthetic serialization failure must be mapped");

        assert!(matches!(error, DocumentStorageError::Serialization(_)));
        assert!(error.to_string().contains(SERIALIZATION_FAILURE_MESSAGE));
    }
}
