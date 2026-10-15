impl RuleCollectionService {
    /// Batch import multiple rule files into collections with an explicit timestamp.
    /// Tiger Style: Control flow in parent, processing logic in helpers.
    pub fn batch_import_at(
        &mut self,
        request: BatchImportRequest<'_>,
    ) -> Result<BatchResult, RuleCollectionError> {
        debug_assert!(
            !request.operation_id.is_empty(),
            "Operation ID cannot be empty"
        );
        debug_assert!(
            !request.file_paths.is_empty(),
            "File paths cannot be empty for batch import"
        );
        debug_assert!(
            request
                .file_paths
                .iter()
                .all(|path| !path.trim().is_empty()),
            "All file paths must be non-empty"
        );
        debug_assert!(
            !request.create_collections
                || request.created_collection_ids.len() == request.file_paths.len(),
            "Create-collection imports require one collection ID per file"
        );

        if request.create_collections
            && request.created_collection_ids.len() != request.file_paths.len()
        {
            return Err(RuleCollectionError::ValidationError(
                "Create-collection imports require one collection ID per file".to_string(),
            ));
        }

        let mut results = Vec::with_capacity(request.file_paths.len());
        let mut errors = Vec::with_capacity(request.file_paths.len() / 4); // Estimate: most imports succeed

        for (index, file_path) in request.file_paths.iter().enumerate() {
            let created_collection_id = request
                .created_collection_ids
                .get(index)
                .map(String::as_str);
            let item_result = self.process_single_import_at(
                file_path,
                created_collection_id,
                request.import_options,
                request.create_collections,
                request.imported_at,
            );
            if let Some(ref err) = item_result.error {
                errors.push(err.clone());
            }
            results.push(item_result);
        }

        Ok(Self::build_batch_result(
            request.operation_id.to_string(),
            results,
            errors,
        ))
    }

    /// Process import for a single file.
    fn process_single_import_at(
        &mut self,
        file_path: &str,
        created_collection_id: Option<&str>,
        import_options: &crate::rule_export::ImportOptions,
        create_collections: bool,
        imported_at: chrono::DateTime<chrono::Utc>,
    ) -> BatchItemResult {
        let collection_name = Self::extract_collection_name(file_path);

        match self.export_service.import_from_file_with_applied_output_at(
            file_path,
            import_options,
            &[],
            imported_at,
        ) {
            Ok((import_result, imported_rules)) => {
                if create_collections {
                    self.handle_import_with_collection_at(ImportWithCollectionRequest {
                        file_path: file_path.to_string(),
                        created_collection_id: created_collection_id.map(ToString::to_string),
                        collection_name,
                        import_result,
                        imported_rules,
                        imported_at,
                    })
                } else {
                    Self::build_import_success(String::new(), collection_name, import_result)
                }
            }
            Err(e) => Self::build_import_error(
                collection_name,
                format!("Import failed for {file_path}: {e}"),
            ),
        }
    }

    /// Extract collection name from file path
    fn extract_collection_name(file_path: &str) -> String {
        std::path::Path::new(file_path)
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Imported Collection")
            .to_string()
    }

    /// Handle import that creates a new collection.
    fn handle_import_with_collection_at(
        &mut self,
        request: ImportWithCollectionRequest,
    ) -> BatchItemResult {
        let ImportWithCollectionRequest {
            file_path,
            created_collection_id,
            collection_name,
            import_result,
            imported_rules,
            imported_at,
        } = request;
        let collection_id = match created_collection_id {
            Some(collection_id) => collection_id,
            None => {
                return Self::build_import_error(
                    collection_name,
                    format!("Missing collection ID for imported file {file_path}"),
                );
            }
        };

        let created_collection = if imported_rules.is_empty() {
            self.create_collection_at(CreateRequest {
                name: collection_name.clone(),
                description: Some(format!("Imported from {file_path}")),
                tags: vec!["imported".to_string()],
                created_by: None,
                collection_id: collection_id.clone(),
                now: imported_at,
            })
            .map_err(|e| format!("Failed to create collection: {e}"))
        } else {
            self.create_collection_with_rules_at(CreateWithRulesRequest {
                collection_id: collection_id.clone(),
                name: collection_name.clone(),
                description: Some(format!("Imported from {file_path}")),
                tags: vec!["imported".to_string()],
                rules: imported_rules,
                now: imported_at,
            })
            .map(|result| result.collection_id)
        };

        match created_collection {
            Ok(collection_id) => {
                Self::build_import_success(collection_id, collection_name, import_result)
            }
            Err(e) => Self::build_import_error(collection_name, e),
        }
    }

    /// Build successful import result
    fn build_import_success(
        collection_id: String,
        collection_name: String,
        import_result: crate::rule_export::ImportResult,
    ) -> BatchItemResult {
        BatchItemResult {
            collection_id,
            collection_name,
            success: true,
            error: None,
            output_path: None,
            import_result: Some(import_result),
        }
    }

    /// Build failed import result
    fn build_import_error(collection_name: String, error: String) -> BatchItemResult {
        BatchItemResult {
            collection_id: String::new(),
            collection_name,
            success: false,
            error: Some(error),
            output_path: None,
            import_result: None,
        }
    }
}
