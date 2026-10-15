/// In-memory metadata registry backed by an `RwLock`.
#[derive(Debug, Clone)]
pub struct InMemoryTransformRegistry {
    storage: MetadataStorage,
    limits: RegistryLimits,
}

impl InMemoryTransformRegistry {
    /// Create an empty registry with default limits.
    pub fn new() -> Self {
        Self::with_limits(RegistryLimits::DEFAULT)
    }

    /// Create an empty registry with explicit limits.
    pub fn with_limits(limits: RegistryLimits) -> Self {
        Self {
            storage: std::sync::Arc::new(std::sync::RwLock::new(
                std::collections::HashMap::with_capacity(limit_as_usize(limits.max_entries)),
            )),
            limits,
        }
    }

    /// Register metadata produced by a provider.
    pub fn register_provider(
        &self,
        provider: &impl TransformationMetadataProvider,
    ) -> RegistryResult<()> {
        self.register_metadata(provider.metadata())
    }

    /// Return current limits.
    pub const fn limits(&self) -> RegistryLimits {
        self.limits
    }
}

impl Default for InMemoryTransformRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TransformationMetadataRegistry for InMemoryTransformRegistry {
    fn register_metadata(&self, metadata: TransformationMetadata) -> RegistryResult<()> {
        let mut index = self.storage.write().map_err(lock_poisoned)?;
        register_metadata_in_index(&mut index, metadata, self.limits)
    }

    fn get_metadata(&self, name: &str) -> RegistryResult<Option<TransformationMetadata>> {
        let index = self.storage.read().map_err(lock_poisoned)?;
        Ok(index.get(name).cloned())
    }

    fn require_metadata(&self, name: &str) -> RegistryResult<TransformationMetadata> {
        let metadata = self.get_metadata(name)?;
        metadata.ok_or_else(|| TransformRegistryError::TransformationNotFound {
            name: name.to_string(),
        })
    }

    fn list_metadata(&self) -> RegistryResult<Vec<TransformationMetadata>> {
        let index = self.storage.read().map_err(lock_poisoned)?;
        Ok(sorted_metadata(&index))
    }

    fn list_metadata_by_category(
        &self,
        category: &TransformationCategory,
    ) -> RegistryResult<Vec<TransformationMetadata>> {
        let index = self.storage.read().map_err(lock_poisoned)?;
        Ok(sorted_metadata_by_category(&index, category))
    }
}

fn lock_poisoned<T>(_: std::sync::PoisonError<T>) -> TransformRegistryError {
    TransformRegistryError::LockPoisoned
}

/// Register metadata into a plain index. Pure except caller-owned mutation.
pub fn register_metadata_in_index(
    index: &mut MetadataIndex,
    metadata: TransformationMetadata,
    limits: RegistryLimits,
) -> RegistryResult<()> {
    validate_metadata_for_registration(&metadata, limits)?;

    let name = metadata.name.clone();
    if index.contains_key(&name) {
        return Err(TransformRegistryError::DuplicateTransformationName { name });
    }
    let max_entries = limit_as_usize(limits.max_entries);
    if index.len() >= max_entries {
        return Err(TransformRegistryError::RegistryCapacityReached { name, max_entries });
    }

    let previous = index.insert(metadata.name.clone(), metadata);
    assert!(previous.is_none());
    assert!(index.len() <= max_entries);
    Ok(())
}

/// Validate metadata shape before registration.
pub fn validate_metadata_for_registration(
    metadata: &TransformationMetadata,
    limits: RegistryLimits,
) -> RegistryResult<()> {
    let name = metadata.name.trim();
    if name.is_empty() {
        return Err(TransformRegistryError::EmptyTransformationName);
    }
    let max_name_bytes = limit_as_usize(limits.max_name_bytes);
    if name.len() > max_name_bytes {
        return Err(TransformRegistryError::TransformationNameTooLong {
            name: metadata.name.clone(),
            max_bytes: max_name_bytes,
            actual_bytes: name.len(),
        });
    }
    validate_parameter_schema(&metadata.name, &metadata.parameters)?;
    Ok(())
}

/// Validate parameter definitions for one transformation.
pub fn validate_parameter_schema(
    transformation: &str,
    parameters: &[ParameterDef],
) -> RegistryResult<()> {
    let mut names = std::collections::HashSet::new();

    for definition in parameters {
        seaglass_registry_model::validate_parameter_def(definition)
            .map_err(|error| parameter_schema_error(transformation, error))?;

        let name = definition.name.trim().to_string();
        if !names.insert(name.clone()) {
            return Err(TransformRegistryError::InvalidParameterSchema {
                transformation: transformation.to_string(),
                reason: format!("duplicate parameter name: {name}"),
            });
        }
    }

    Ok(())
}

fn parameter_schema_error(
    transformation: &str,
    error: seaglass_registry_model::RegistryModelError,
) -> TransformRegistryError {
    TransformRegistryError::InvalidParameterSchema {
        transformation: transformation.to_string(),
        reason: error.to_string(),
    }
}

/// Validate required parameter presence against metadata.
pub fn validate_required_parameters(
    metadata: &TransformationMetadata,
    values: &ParameterValues,
) -> RegistryResult<()> {
    for definition in &metadata.parameters {
        if definition.required && !values.contains_key(&definition.name) {
            return Err(TransformRegistryError::MissingRequiredParameter {
                transformation: metadata.name.clone(),
                parameter: definition.name.clone(),
            });
        }
    }

    Ok(())
}

/// Return metadata in deterministic name order.
pub fn sorted_metadata(index: &MetadataIndex) -> Vec<TransformationMetadata> {
    let metadata: Vec<TransformationMetadata> = index.values().cloned().collect();
    sorted_transformation_metadata(&metadata)
}

/// Return metadata matching a category in deterministic name order.
pub fn sorted_metadata_by_category(
    index: &MetadataIndex,
    category: &TransformationCategory,
) -> Vec<TransformationMetadata> {
    let metadata: Vec<TransformationMetadata> = index.values().cloned().collect();
    sorted_transformation_metadata_by_category(&metadata, category)
}

#[cfg(test)]
mod registry_lock_tests {
    use super::*;

    #[test]
    fn lock_poisoning_reports_lock_error() {
        let registry = InMemoryTransformRegistry::new();
        let poisoned = registry.clone();
        let handle = std::thread::spawn(move || {
            let guard = poisoned.storage.write();
            assert!(guard.is_ok());
            panic!("poison registry lock for test");
        });

        let join_result = handle.join();
        let list_result = registry.list_metadata();

        assert!(join_result.is_err());
        assert!(matches!(
            list_result,
            Err(TransformRegistryError::LockPoisoned)
        ));
    }
}
