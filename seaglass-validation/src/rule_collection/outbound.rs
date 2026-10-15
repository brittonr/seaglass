impl RuleCollectionService {
    /// Batch export multiple collections with an explicit timestamp.
    /// Tiger Style: Control flow in parent, processing logic in helpers.
    pub fn batch_export_at(
        &self,
        operation_id: String,
        collection_ids: Vec<String>,
        base_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<BatchResult, RuleCollectionError> {
        debug_assert!(!operation_id.is_empty(), "Operation ID cannot be empty");
        debug_assert!(
            !collection_ids.is_empty(),
            "Collection IDs cannot be empty for batch export"
        );
        debug_assert!(!base_path.trim().is_empty(), "Base path cannot be empty");

        let mut results = Vec::with_capacity(collection_ids.len());
        let mut errors = Vec::with_capacity(collection_ids.len() / 4); // Estimate: most operations succeed

        for collection_id in &collection_ids {
            let item_result =
                self.process_single_export_at(collection_id, base_path, options, exported_at);
            if let Some(ref err) = item_result.error {
                errors.push(err.clone());
            }
            results.push(item_result);
        }

        Ok(Self::build_batch_result(operation_id, results, errors))
    }

    /// Process export for a single collection.
    fn process_single_export_at(
        &self,
        collection_id: &str,
        base_path: &str,
        options: &crate::rule_export::ExportOptions,
        exported_at: chrono::DateTime<chrono::Utc>,
    ) -> BatchItemResult {
        let collection = match self.library.collections.get(collection_id) {
            Some(c) => c,
            None => {
                return BatchItemResult {
                    collection_id: collection_id.to_string(),
                    collection_name: "Unknown".to_string(),
                    success: false,
                    error: Some(format!("Collection not found: {collection_id}")),
                    output_path: None,
                    import_result: None,
                };
            }
        };

        let file_path = format!(
            "{}_{}.{}",
            base_path,
            collection.name.replace(' ', "_").to_lowercase(),
            options.format.to_extension()
        );

        let mut collection_options = options.clone();
        collection_options.description = Some(format!("Collection: {}", collection.name));
        collection_options.tags = collection.tags.clone();

        match self.export_service.export_to_file_at(
            &collection.rules,
            &file_path,
            &collection_options,
            exported_at,
        ) {
            Ok(()) => BatchItemResult {
                collection_id: collection_id.to_string(),
                collection_name: collection.name.clone(),
                success: true,
                error: None,
                output_path: Some(file_path),
                import_result: None,
            },
            Err(e) => BatchItemResult {
                collection_id: collection_id.to_string(),
                collection_name: collection.name.clone(),
                success: false,
                error: Some(format!("Export failed for {}: {}", collection.name, e)),
                output_path: None,
                import_result: None,
            },
        }
    }

    /// Build final batch result from individual results
    fn build_batch_result(
        operation_id: String,
        results: Vec<BatchItemResult>,
        errors: Vec<String>,
    ) -> BatchResult {
        let processed_count = results.iter().filter(|r| r.success).count();
        let failed_count = results.iter().filter(|r| !r.success).count();

        BatchResult {
            operation_id,
            success: failed_count == 0,
            processed_count,
            failed_count,
            errors,
            warnings: Vec::new(), // Tiger Style: currently unused — empty by design
            results,
        }
    }
}
