//! Configuration structures for pipelines
//!
//! All numeric configuration values use explicit types (u32/u64)
//! and include units in their names for clarity.



pub use seaglass_kernel::pipeline::config::{
    InputEndpoint, IoConfig, OutputEndpoint, ParquetCompression, ParquetOptions, ProviderEndpointSpec,
    ProviderEndpointRequest, ProviderParameter, ProviderParameterRef,
};

/// Pipeline metadata.
///
/// Defined by `seaglass-kernel` so every load path (JSON, `.sg`, Nickel, the runtime model)
/// applies the same defaults for a missing `description` or `author`.
pub use seaglass_kernel::pipeline::Metadata;



// The durable and runtime IO configuration share one validated representation.

/// Execution configuration.
///
/// Defined by `seaglass-kernel` so the durable spec and the runtime model share one
/// definition and one wire name for every field; re-exported here for the model's API.
pub use seaglass_kernel::pipeline::ExecutionConfig;



/// What the executor does with rows that fail enabled validation rules.
///
/// Defined by `seaglass-kernel` because the durable pipeline spec and the runtime
/// pipeline model must agree on the wire value; re-exported here for the model's API.
pub use seaglass_kernel::pipeline::ValidationFailureMode;

/// Validation configuration.
///
/// Defined by `seaglass-kernel` so the durable pipeline spec and the runtime model share
/// one wire shape; re-exported here for the model's API.
pub use seaglass_kernel::pipeline::ValidationConfig;

// Default value functions

#[cfg(test)]
mod tests {
    use super::{
        ExecutionConfig, IoConfig, ParquetCompression, ValidationConfig, ValidationFailureMode,
    };

    #[test]
    fn parquet_options_default_codec_and_reject_unsupported_fields_and_values() {
        let absent: IoConfig = serde_json::from_str("{}").unwrap();
        assert!(absent.parquet_options.is_none());

        let empty: IoConfig = serde_json::from_str(r#"{"parquet_options":{}}"#).unwrap();
        assert_eq!(empty.parquet_options.unwrap().compression, ParquetCompression::Snappy);

        let explicit: IoConfig = serde_json::from_str(
            r#"{"parquet_options":{"compression":"uncompressed"}}"#,
        ).unwrap();
        assert_eq!(explicit.parquet_options.unwrap().compression, ParquetCompression::Uncompressed);

        assert!(serde_json::from_str::<IoConfig>(
            r#"{"parquet_options":{"compression":"brotli"}}"#,
        ).is_err());
        assert!(serde_json::from_str::<IoConfig>(
            r#"{"parquet_options":{"compression":"snappy","level":4}}"#,
        ).is_err());
    }

    #[test]
    fn the_execution_cache_toggle_accepts_its_former_json_name() {
        let canonical: ExecutionConfig =
            serde_json::from_str(r#"{"cache_enabled":true}"#).expect("canonical name loads");
        assert!(canonical.cache_enabled);

        let legacy: ExecutionConfig = serde_json::from_str(
            r#"{"materialized_results_enabled":true}"#,
        )
        .expect("former JSON name remains an alias");
        assert!(legacy.cache_enabled);
        assert_eq!(legacy, canonical);

        let serialized = serde_json::to_value(&canonical).expect("execution config serializes");
        assert_eq!(serialized["cache_enabled"], true);
        assert!(serialized.get("materialized_results_enabled").is_none());
    }

    #[test]
    fn rejected_rows_settings_use_the_shared_snake_case_wire_values() {
        let config: ValidationConfig =
            serde_json::from_str(r#"{"rejected_output":"rejects.csv","on_failure":"split"}"#)
                .expect("rejected-rows settings load");
        assert_eq!(config.rejected_output.as_deref(), Some("rejects.csv"));
        assert_eq!(config.on_failure, ValidationFailureMode::Split);

        let absent: ValidationConfig = serde_json::from_str("{}").expect("empty config loads");
        assert!(absent.rejected_output.is_none());
        assert_eq!(absent.on_failure, ValidationFailureMode::Keep);

        let serialized = serde_json::to_value(&config).expect("config serializes");
        assert_eq!(serialized["on_failure"], "split");
        assert_eq!(serialized["rejected_output"], "rejects.csv");

        assert!(serde_json::from_str::<ValidationConfig>(r#"{"on_failure":"Split"}"#).is_err());
    }
}
