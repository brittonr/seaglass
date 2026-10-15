//! Service for managing rule collections
//!
//! Imperative shell: stateful collection management with service coordination.

#[derive(thiserror::Error, Debug)]
pub enum CollectionError {
    #[error("Collection not found: {0}")]
    NotFound(String),
    #[error("Collection operation failed: {0}")]
    OperationFailed(String),
}

#[derive(Debug, Clone)]
pub struct CreateManagerRequest {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub rules: Vec<crate::advanced::AdvancedValidationRule>,
    pub collection_id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone)]
pub struct CollectionManager {
    service: std::sync::Arc<std::sync::Mutex<crate::rule_collection::RuleCollectionService>>,
}

impl CollectionManager {
    pub fn new_at(now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            service: std::sync::Arc::new(std::sync::Mutex::new(
                crate::rule_collection::RuleCollectionService::new_at(now),
            )),
        }
    }

    pub fn create_collection_at(
        &mut self,
        request: CreateManagerRequest,
    ) -> Result<String, CollectionError> {
        debug_assert!(!request.name.trim().is_empty());
        debug_assert!(request.rules.len() <= request.rules.capacity());
        let description = if request.description.is_empty() {
            None
        } else {
            Some(request.description)
        };
        let mut service = self
            .service
            .lock()
            .map_err(|e| CollectionError::OperationFailed(format!("Lock poisoned: {e}")))?;
        let id = service
            .create_collection_at(crate::rule_collection::CreateRequest {
                name: request.name,
                description,
                tags: request.tags,
                created_by: None,
                collection_id: request.collection_id,
                now: request.created_at,
            })
            .map_err(|e| CollectionError::OperationFailed(e.to_string()))?;
        Ok(id)
    }

    pub fn get_collections(
        &self,
    ) -> Result<Vec<crate::rule_collection::RuleCollection>, CollectionError> {
        let service = self
            .service
            .lock()
            .map_err(|e| CollectionError::OperationFailed(format!("Lock poisoned: {e}")))?;
        Ok(service.get_collections().into_iter().cloned().collect())
    }

    pub fn get_collection(
        &self,
        collection_id: &str,
    ) -> Result<crate::rule_collection::RuleCollection, CollectionError> {
        let service = self
            .service
            .lock()
            .map_err(|e| CollectionError::OperationFailed(format!("Lock poisoned: {e}")))?;
        service
            .get_collection(collection_id)
            .cloned()
            .map_err(|e| CollectionError::OperationFailed(e.to_string()))
    }

    pub fn delete_collection_at(
        &mut self,
        collection_id: &str,
        deleted_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), CollectionError> {
        let mut service = self
            .service
            .lock()
            .map_err(|e| CollectionError::OperationFailed(format!("Lock poisoned: {e}")))?;
        service
            .delete_collection_at(collection_id, deleted_at)
            .map_err(|e| CollectionError::OperationFailed(e.to_string()))
    }

    pub fn update_visibility_at(
        &mut self,
        collection_id: &str,
        visibility: crate::rule_collection::CollectionVisibility,
        updated_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<(), CollectionError> {
        let mut service = self
            .service
            .lock()
            .map_err(|e| CollectionError::OperationFailed(format!("Lock poisoned: {e}")))?;
        service
            .share_collection_at(collection_id, visibility, updated_at)
            .map(|_| ())
            .map_err(|e| CollectionError::OperationFailed(e.to_string()))
    }
}
