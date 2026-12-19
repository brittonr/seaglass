/// Batch convert multiple DataFrames with the same schema.
pub struct BatchConverter {
    separator_ascii: u8,
}

impl Default for BatchConverter {
    fn default() -> Self {
        Self::new()
    }
}

impl BatchConverter {
    pub const fn new() -> Self {
        Self {
            separator_ascii: DEFAULT_CSV_DELIMITER,
        }
    }

    pub const fn with_delimiter(mut self, separator_ascii: u8) -> Self {
        self.separator_ascii = separator_ascii;
        self
    }

    /// Convert multiple DataFrames to CSV exports with formula-policy metadata.
    pub fn to_csv_exports(
        &self,
        dataframes: &[DataFrame],
    ) -> DataFrameConversionResult<Vec<Exported<String>>> {
        dataframes
            .iter()
            .map(|dataframe| dataframe.to_csv_export(self.separator_ascii))
            .collect()
    }

    /// Validate that all DataFrames have the same schema.
    pub fn validate_schemas(dataframes: &[DataFrame]) -> DataFrameConversionResult<()> {
        let Some((reference_dataframe, remaining_dataframes)) = dataframes.split_first() else {
            return Ok(());
        };
        let reference_schema = reference_dataframe.schema();

        for (remaining_index, dataframe) in remaining_dataframes.iter().enumerate() {
            let dataframe_index = remaining_index.saturating_add(1);
            if dataframe.schema() != reference_schema {
                return Err(DataFrameConversionError::SchemaMismatch(format!(
                    "DataFrame at index {dataframe_index} has different schema"
                )));
            }
        }

        Ok(())
    }
}
