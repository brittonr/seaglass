use seaglass_mapping_core::{
    MappingCoreParser, MappingDocumentEvaluator, MappingParseError, NickelMappingDocumentEvaluator,
};
use seaglass_transformations::registry::GlobalTransformationRegistryProvider;
use seaglass_transformations::registry::TransformationRegistryProvider;
use seaglass_types::mapping_schema::MappingDocument;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

pub struct MappingParser;

impl MappingParser {
    /// Imperative shell: read a mapping file from disk and parse it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn parse_file<P: AsRef<Path>>(path: P) -> Result<MappingDocument, MappingParseError> {
        let path = path.as_ref();
        let content = fs::read_to_string(path)?;
        Self::parse(&content)
    }

    /// Parse Nickel mapping content into a validated MappingDocument.
    /// Works on all targets (native + WASM).
    pub fn parse(content: &str) -> Result<MappingDocument, MappingParseError> {
        let evaluator = NickelMappingDocumentEvaluator;
        let doc = MappingCoreParser::parse_unvalidated_with_evaluator(content, &evaluator)?;
        Self::validate_document(&doc)?;
        Ok(doc)
    }

    /// Parse Nickel mapping content using an explicit transformation catalog.
    pub fn parse_with_catalog<C: TransformationRegistryProvider + ?Sized>(
        content: &str,
        catalog: &C,
    ) -> Result<MappingDocument, MappingParseError> {
        let evaluator = NickelMappingDocumentEvaluator;
        Self::parse_with_evaluator_and_catalog(content, &evaluator, catalog)
    }

    /// Parse mapping content using explicit evaluator and transformation catalog adapters.
    pub fn parse_with_evaluator_and_catalog<
        E: MappingDocumentEvaluator + ?Sized,
        C: TransformationRegistryProvider + ?Sized,
    >(
        content: &str,
        evaluator: &E,
        catalog: &C,
    ) -> Result<MappingDocument, MappingParseError> {
        let doc = MappingCoreParser::parse_unvalidated_with_evaluator(content, evaluator)?;
        Self::validate_document_with_catalog(&doc, catalog)?;
        Ok(doc)
    }

    /// Deserialize JSON mapping content. Used internally for programmatic/inline
    /// mapping parameters (e.g., MappingTransformation's `mapping_content` param).
    /// Not a user-facing API — users author mappings in Nickel.
    pub(crate) fn parse_json_inline(content: &str) -> Result<MappingDocument, MappingParseError> {
        let doc: MappingDocument = serde_json::from_str(content)?;
        Self::validate_document(&doc)?;
        Ok(doc)
    }

    /// Imperative shell: initializes the global transformation registry, then
    /// delegates to the pipeline-free mapping core validator through the catalog port.
    fn validate_document(doc: &MappingDocument) -> Result<(), MappingParseError> {
        seaglass_transformations::init::try_init_builtin_transformations()
            .map_err(|error| MappingParseError::SchemaValidation(error.to_string()))?;
        let catalog = GlobalTransformationRegistryProvider;
        Self::validate_document_with_catalog(doc, &catalog)
    }

    /// Functional core: validate a parsed mapping document with an explicit catalog.
    pub fn validate_document_with_catalog<C: TransformationRegistryProvider + ?Sized>(
        doc: &MappingDocument,
        catalog: &C,
    ) -> Result<(), MappingParseError> {
        let all_transformations = catalog
            .list_transformations()
            .map_err(|error| MappingParseError::SchemaValidation(error.to_string()))?;

        MappingCoreParser::validate_document_with_metadata(doc, &all_transformations)
    }

    /// Functional core: generate a Nickel mapping template from source and target fields.
    pub fn generate_template(source_fields: Vec<String>, target_fields: Vec<String>) -> String {
        MappingCoreParser::generate_template(source_fields, target_fields)
    }
}

/// Imperative shell: extract field names from a schema file on disk.
#[cfg(not(target_arch = "wasm32"))]
pub fn extract_fields_from_schema(schema_path: &Path) -> Result<Vec<String>, MappingParseError> {
    let content = fs::read_to_string(schema_path)?;
    seaglass_mapping_core::extract_fields_from_schema_content(&content)
}

#[cfg(test)]
mod tests {
    use super::MappingParser;
    use seaglass_mapping_core::{MappingDocumentEvaluator, MappingParseError};
    use seaglass_transformations::registry::{
        ArcTransformation, RegistryError, RegistryOutputMode, TransformationCategory,
        TransformationMetadata, TransformationRegistryProvider,
    };
    use seaglass_types::mapping_schema::{
        DataEndpoint, DataFormat, FieldMapping, FieldReference, MappingDocument, MappingMetadata,
    };

    const KNOWN_TRANSFORM: &str = "UpperCase";
    const UNKNOWN_TRANSFORM: &str = "MissingTransform";
    const SOURCE_FIELD: &str = "name";
    const TARGET_FIELD: &str = "name_upper";

    #[derive(Debug, Clone, Copy)]
    enum CatalogMode {
        Static,
        Failing,
    }

    #[derive(Debug, Clone, Copy)]
    enum EvaluatorMode {
        Document(&'static str),
        Failing(&'static str),
    }

    #[derive(Debug, Clone, Copy)]
    struct StaticEvaluator {
        mode: EvaluatorMode,
    }

    impl StaticEvaluator {
        fn with_document(transform: &'static str) -> Self {
            Self {
                mode: EvaluatorMode::Document(transform),
            }
        }

        fn failing(message: &'static str) -> Self {
            Self {
                mode: EvaluatorMode::Failing(message),
            }
        }
    }

    impl MappingDocumentEvaluator for StaticEvaluator {
        fn evaluate_mapping_source(
            &self,
            _content: &str,
        ) -> Result<MappingDocument, MappingParseError> {
            match self.mode {
                EvaluatorMode::Document(transform) => Ok(document(transform)),
                EvaluatorMode::Failing(message) => {
                    Err(MappingParseError::NickelError(message.to_string()))
                }
            }
        }
    }

    #[derive(Debug, Clone, Copy)]
    struct StaticCatalog {
        mode: CatalogMode,
    }

    impl StaticCatalog {
        fn with_known_transform() -> Self {
            Self {
                mode: CatalogMode::Static,
            }
        }

        fn failing() -> Self {
            Self {
                mode: CatalogMode::Failing,
            }
        }
    }

    impl TransformationRegistryProvider for StaticCatalog {
        fn get_transformation(
            &self,
            _name: &str,
        ) -> Result<Option<ArcTransformation>, RegistryError> {
            Ok(None)
        }

        fn list_transformations(&self) -> Result<Vec<TransformationMetadata>, RegistryError> {
            match self.mode {
                CatalogMode::Static => Ok(vec![known_transform_metadata()]),
                CatalogMode::Failing => Err(RegistryError::LockPoisoned),
            }
        }

        fn list_transformations_by_category(
            &self,
            category: &TransformationCategory,
        ) -> Result<Vec<TransformationMetadata>, RegistryError> {
            let metadata = self.list_transformations()?;
            Ok(metadata
                .into_iter()
                .filter(|metadata| metadata.category == *category)
                .collect())
        }
    }

    fn known_transform_metadata() -> TransformationMetadata {
        TransformationMetadata {
            name: KNOWN_TRANSFORM.to_string(),
            category: TransformationCategory::String,
            description: "test transform".to_string(),
            parameters: Vec::new(),
            output_modes: vec![RegistryOutputMode::Replace],
            examples: Vec::new(),
            validation_rules: Vec::new(),
            performance_hints: Default::default(),
            memory_hints: Default::default(),
        }
    }

    fn document(transform: &str) -> MappingDocument {
        MappingDocument {
            metadata: MappingMetadata {
                name: "test".to_string(),
                version: "1".to_string(),
                description: None,
                author: None,
                created_at: None,
            },
            source: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: None,
            },
            target: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: None,
            },
            mappings: vec![FieldMapping {
                source_field: FieldReference::Single(SOURCE_FIELD.to_string()),
                target_field: TARGET_FIELD.to_string(),
                transformation_type: transform.to_string(),
                params: None,
                where_clause: None,
                output_mode: None,
            }],
            validation: None,
        }
    }

    #[test]
    fn parse_with_evaluator_and_catalog_accepts_known_transform_without_global_bootstrap() {
        let evaluator = StaticEvaluator::with_document(KNOWN_TRANSFORM);
        let catalog = StaticCatalog::with_known_transform();

        let result =
            MappingParser::parse_with_evaluator_and_catalog("ignored", &evaluator, &catalog);

        assert!(result.is_ok());
    }

    #[test]
    fn parse_with_evaluator_and_catalog_propagates_evaluator_failure() {
        let evaluator = StaticEvaluator::failing("nickel denied");
        let catalog = StaticCatalog::with_known_transform();

        let result =
            MappingParser::parse_with_evaluator_and_catalog("ignored", &evaluator, &catalog);

        assert!(matches!(result, Err(MappingParseError::NickelError(_))));
    }

    #[test]
    fn catalog_validation_accepts_known_transform() {
        let catalog = StaticCatalog::with_known_transform();
        let doc = document(KNOWN_TRANSFORM);

        let result = MappingParser::validate_document_with_catalog(&doc, &catalog);

        assert!(result.is_ok());
    }

    #[test]
    fn catalog_validation_rejects_unknown_transform() {
        let catalog = StaticCatalog::with_known_transform();
        let doc = document(UNKNOWN_TRANSFORM);

        let result = MappingParser::validate_document_with_catalog(&doc, &catalog);

        assert!(matches!(
            result,
            Err(MappingParseError::InvalidTransform(_))
        ));
    }

    #[test]
    fn catalog_validation_propagates_listing_failure() {
        let catalog = StaticCatalog::failing();
        let doc = document(KNOWN_TRANSFORM);

        let result = MappingParser::validate_document_with_catalog(&doc, &catalog);

        assert!(matches!(
            result,
            Err(MappingParseError::SchemaValidation(_))
        ));
    }
}
