#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"))]
pub fn create_mapping_collection(name: String, created_at: String) -> MappingCollection {
    MappingCollection {
        version: "1.0.0".to_string(),
        metadata: MappingMetadata {
            name,
            description: None,
            author: None,
            created_at: Some(created_at),
            updated_at: None,
            tags: vec![],
        },
        mappings: vec![],
    }
}

/// Functional core: add a mapping rule with an explicit timestamp.
pub fn add_mapping_with_timestamp(
    collection: &mut MappingCollection,
    mapping: MappingRule,
    updated_at: String,
) {
    collection.mappings.push(mapping);
    collection.metadata.updated_at = Some(updated_at);
}

impl MappingCollection {
    /// Functional core: create a new collection with an explicit timestamp.
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility contract and focused negative tests cover invalid role values"))]
    pub fn new_at(name: String, created_at: String) -> Self {
        create_mapping_collection(name, created_at)
    }

    /// Deterministic compatibility constructor.
    pub fn new(name: String) -> Self {
        Self::new_at(name, DEFAULT_MAPPING_TIMESTAMP.to_string())
    }

    /// Functional core: add a mapping rule with an explicit timestamp.
    pub fn add_mapping_at(&mut self, mapping: MappingRule, updated_at: String) {
        add_mapping_with_timestamp(self, mapping, updated_at);
    }

    /// Deterministic compatibility wrapper.
    pub fn add_mapping(&mut self, mapping: MappingRule) {
        self.add_mapping_at(mapping, DEFAULT_MAPPING_TIMESTAMP.to_string());
    }

    /// Functional core: Export to Nickel format
    pub fn to_nickel(&self) -> Result<String, MappingIoError> {
        seaglass_nickel_eval::to_nickel(self).map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: Export to JSON format
    pub fn to_json(&self) -> Result<String, MappingIoError> {
        serde_json::to_string_pretty(self).map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: Export to YAML format
    pub fn to_yaml(&self) -> Result<String, MappingIoError> {
        serde_yaml::to_string(self).map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: Import from Nickel format
    pub fn from_nickel(content: &str) -> Result<Self, MappingIoError> {
        seaglass_config_nickel::evaluate_str::<MappingCollection>(content)
            .map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: Import from JSON format
    pub fn from_json(content: &str) -> Result<Self, MappingIoError> {
        serde_json::from_str(content).map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: Import from YAML format
    pub fn from_yaml(content: &str) -> Result<Self, MappingIoError> {
        serde_yaml::from_str(content).map_err(|e| MappingIoError::Serialization(e.to_string()))
    }

    /// Functional core: serialize collection to string in the given format.
    pub fn serialize_to_format(&self, format: &MappingFormat) -> Result<String, MappingIoError> {
        match format {
            MappingFormat::Nickel => self.to_nickel(),
            MappingFormat::Json => self.to_json(),
            MappingFormat::Yaml => self.to_yaml(),
        }
    }

    /// Functional core: parse collection from content string in the given format.
    pub fn parse_from_content(
        content: &str,
        format: &MappingFormat,
    ) -> Result<Self, MappingIoError> {
        match format {
            MappingFormat::Nickel => Self::from_nickel(content),
            MappingFormat::Json => Self::from_json(content),
            MappingFormat::Yaml => Self::from_yaml(content),
        }
    }

    /// Imperative shell: save to file (auto-detect format from extension)
    pub fn save_to_file<P: AsRef<std::path::Path>>(&self, path: P) -> Result<(), MappingIoError> {
        let path = path.as_ref();
        let format =
            detect_format_from_path(path).ok_or_else(|| MappingIoError::InvalidFormat {
                expected: "ncl, json, yaml, or yml".to_string(),
                actual: path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("no extension")
                    .to_string(),
            })?;
        let content = self.serialize_to_format(&format)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Imperative shell: load from file (auto-detect format from extension, fall back to content)
    pub fn load_from_file<P: AsRef<std::path::Path>>(path: P) -> Result<Self, MappingIoError> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)?;
        let format =
            detect_format_from_path(path).unwrap_or_else(|| detect_format_from_content(&content));
        Self::parse_from_content(&content, &format)
    }
}

// Functional core: Convert a ValueMap transformation to a MappingRule
