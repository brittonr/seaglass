#[cfg(test)]
mod tests {
    use super::{
        InputSource, PipelineSpec, DEFAULT_BATCH_SIZE_ROWS, DEFAULT_DELIMITER,
        DEFAULT_INPUT_FORMAT, DEFAULT_LOG_LEVEL, DEFAULT_MAX_ERRORS_COUNT,
        DEFAULT_MAX_WARNINGS_COUNT, DEFAULT_MEMORY_LIMIT_MB, DEFAULT_TIMEOUT_SECS,
    };

    #[test]
    fn pipeline_spec_new_uses_serialization_defaults() {
        let pipeline = PipelineSpec::new(alloc::string::String::new());

        assert_eq!(pipeline.io.input_format, DEFAULT_INPUT_FORMAT);
        assert_eq!(pipeline.io.output_format, DEFAULT_INPUT_FORMAT);
        assert_eq!(pipeline.io.delimiter, DEFAULT_DELIMITER);
        assert!(pipeline.io.has_header);
        assert_eq!(pipeline.execution.batch_size_rows, DEFAULT_BATCH_SIZE_ROWS);
        assert_eq!(pipeline.execution.log_level, DEFAULT_LOG_LEVEL);
        assert_eq!(pipeline.execution.memory_limit_mb, DEFAULT_MEMORY_LIMIT_MB);
        assert_eq!(pipeline.execution.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert!(pipeline.execution.validate_input);
        assert!(pipeline.execution.validate_output);
        assert!(pipeline.validation.enabled);
        assert_eq!(
            pipeline.validation.max_errors_count,
            DEFAULT_MAX_ERRORS_COUNT
        );
        assert_eq!(
            pipeline.validation.max_warnings_count,
            DEFAULT_MAX_WARNINGS_COUNT
        );
        assert!(pipeline.validation.validate_types);
        assert!(pipeline.validation.validate_ranges);
        assert!(pipeline.validation.validate_formats);
        assert!(pipeline.validation.validate_business_rules);
        assert!(pipeline.validation.validate_references);
    }

    #[test]
    fn deserialize_legacy_original_string() {
        let parsed: InputSource =
            serde_json::from_str("\"original\"").expect("deserialize original input source");
        assert_eq!(parsed, InputSource::Original);
    }

    #[test]
    fn deserialize_display_original_string() {
        let parsed: InputSource = serde_json::from_str("\"Original\"")
            .expect("deserialize display original input source");
        assert_eq!(parsed, InputSource::Original);
    }

    #[test]
    fn deserialize_legacy_node_string() {
        let parsed: InputSource =
            serde_json::from_str("\"process\"").expect("deserialize node input source");
        assert_eq!(
            parsed,
            InputSource::Node(alloc::string::String::from("process"))
        );
    }

    #[test]
    fn deserialize_legacy_unmatched_node_string() {
        let parsed: InputSource = serde_json::from_str("\"node_3:unmatched\"")
            .expect("deserialize unmatched node input source");
        assert_eq!(
            parsed,
            InputSource::NodeUnmatched(alloc::string::String::from("node_3"))
        );
    }

    #[test]
    fn deserialize_tagged_roundtrip_payload() {
        let input =
            serde_json::to_string(&InputSource::Node(alloc::string::String::from("node_9")))
                .expect("serialize tagged node input source");
        let parsed: InputSource =
            serde_json::from_str(&input).expect("deserialize tagged node input source");
        assert_eq!(
            parsed,
            InputSource::Node(alloc::string::String::from("node_9"))
        );
    }

    #[test]
    fn reject_invalid_input_source_json_type() {
        let parsed = serde_json::from_str::<InputSource>("17");
        assert!(parsed.is_err(), "numeric input source JSON should fail");
    }
}
