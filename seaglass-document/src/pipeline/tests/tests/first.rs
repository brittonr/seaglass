
    use automerge::transaction::Transactable;


    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn make_empty_pipeline() -> seaglass_types::pipeline::pipeline::Pipeline {
        seaglass_types::pipeline::pipeline::Pipeline::create_pipeline("2026-01-01T00:00:00Z".to_string())
    }

    struct NodeFixture<'a> {
        id: &'a str,
        name: &'a str,
    }

    fn make_node(fixture: NodeFixture<'_>) -> seaglass_types::pipeline::node::Node {
        let mut n = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from(fixture.id).expect("valid fixture ID"), fixture.name);
        n.input_source = seaglass_types::pipeline::input_source::InputSource::Original;
        n.position = Some(seaglass_types::pipeline::position::Position::new(100.0, 200.0));
        n
    }

    fn make_transformation(column: &str, type_name: seaglass_types::parsed::TransformationType) -> seaglass_types::pipeline::transformation::Transformation {
        seaglass_types::pipeline::transformation::Transformation {
            type_name,
            column: column.to_string(),
            description: "test transform".to_string(),
            enabled: true,
            index: 0,
            params: Some(std::collections::HashMap::from([
                ("pattern".to_string(), r"\d+".to_string()),
                ("replacement".to_string(), "NUM".to_string()),
            ])),
            where_clause: Some("age > 18".to_string()),
            validate: Some(seaglass_types::validation::TransformationValidation {
                pattern: Some(r"^\d+$".to_string()),
                message: Some("must be numeric".to_string()),
                custom: None,
            }),
            output_mode: seaglass_types::pipeline::transformation::OutputMode::NewColumn,
        }
    }

    fn make_validation_item() -> seaglass_types::pipeline::validation_item::Validation {
        seaglass_types::pipeline::validation_item::Validation {
            name: "check_positive".to_string(),
            description: Some("Values must be positive".to_string()),
            expression: Some("value > 0".to_string()),
            column: Some("amount".to_string()),
            severity: Some("error".to_string()),
            active: true,
            where_clause: Some("status = 'active'".to_string()),
            enabled: true,
            error_message: "Value must be positive".to_string(),
            mode: seaglass_types::validation::ValidationMode::Strict,
            index: 0,
            color: Some("#FF0000".to_string()),
            tags: vec!["finance".to_string(), "required".to_string()],
        }
    }

    fn empty_expression_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.expression = Some(String::new());
        validation
    }

    fn empty_column_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.column = Some(String::new());
        validation
    }

    fn empty_severity_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.severity = Some(String::new());
        validation
    }

    fn empty_where_clause_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.where_clause = Some(String::new());
        validation
    }

    fn empty_error_message_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.error_message.clear();
        validation
    }

    fn empty_color_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.color = Some(String::new());
        validation
    }

    fn empty_tag_validation() -> seaglass_types::pipeline::validation_item::Validation {
        let mut validation = make_validation_item();
        validation.tags = vec![String::new()];
        validation
    }

    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::path_segment_repetition, reason = "test oracle keeps the document domain visible in its searchable name"))]
    fn make_full_pipeline() -> seaglass_types::pipeline::pipeline::Pipeline {
        let mut p = make_empty_pipeline();
        p.version = seaglass_types::parsed::SemVer::with_patch(1, 2, 3);
        p.metadata = full_metadata();
        p.io = full_io_config();
        p.execution = full_execution_config();
        p.validation = full_validation_config();
        p.pipeline = vec![full_first_node(), full_second_node()];
        p.force_rebuild_index();
        p
    }

    fn full_metadata() -> seaglass_types::pipeline::config::Metadata {
        seaglass_types::pipeline::config::Metadata {
            name: String::new(),
            version: String::new(),
            created_at: "2026-03-27T12:00:00Z".to_string(),
            description: "Test pipeline".to_string(),
            author: "Test Author".to_string(),
            tags: vec!["etl".to_string(), "test".to_string()],
        }
    }

    fn full_io_config() -> seaglass_types::pipeline::config::IoConfig {
        seaglass_types::pipeline::config::IoConfig {
            input: seaglass_types::pipeline::config::InputEndpoint::Files(vec!["input.csv".to_string(), "extra.csv".to_string()]),
            output: seaglass_types::pipeline::config::OutputEndpoint::File("output.parquet".to_string()),
            source_endpoints: std::collections::BTreeMap::new(),
            sink_endpoints: std::collections::BTreeMap::new(),
            input_format: seaglass_types::parsed::ParsedFileFormat::Csv,
            output_format: seaglass_types::parsed::ParsedFileFormat::Parquet,
            delimiter: ";".to_string(),
            excel_sheet_name: Some("Sheet1".to_string()),
            has_header: false,
            parquet_options: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        }
    }

    fn full_execution_config() -> seaglass_types::pipeline::config::ExecutionConfig {
        seaglass_types::pipeline::config::ExecutionConfig {
            parallel: true,
            batch_size_rows: 500,
            log_level: "debug".to_string(),
            cache_enabled: true,
            memory_limit_mb: 1024,
            timeout_secs: 60,
            validate_input: false,
            validate_output: false,
            enable_type_inference: true,
        }
    }

    fn full_validation_config() -> seaglass_types::pipeline::config::ValidationConfig {
        seaglass_types::pipeline::config::ValidationConfig {
            enabled: false,
            stop_on_error: true,
            max_errors_count: 50,
            max_warnings_count: 200,
            validate_types: false,
            validate_ranges: false,
            validate_formats: false,
            validate_business_rules: false,
            validate_references: false,
            rejected_output: Some("rejects.csv".to_string()),
            on_failure: seaglass_types::pipeline::config::ValidationFailureMode::Split,
        }
    }

    fn full_first_node() -> seaglass_types::pipeline::node::Node {
        let mut node = make_node(NodeFixture {
            id: "node_1",
            name: "Import Data",
        });
        node.transformations = vec![make_transformation("email", seaglass_types::parsed::TransformationType::Trim), {
            let mut transform = make_transformation("name", seaglass_types::parsed::TransformationType::UpperCase);
            transform.index = 1;
            transform.output_mode = seaglass_types::pipeline::transformation::OutputMode::CustomColumn("name_upper".to_string());
            transform.where_clause = None;
            transform.validate = None;
            transform.params = None;
            transform
        }];
        node.validations = vec![make_validation_item()];
        node
    }

    fn full_second_node() -> seaglass_types::pipeline::node::Node {
        let mut node = make_node(NodeFixture {
            id: "node_2",
            name: "Clean Data",
        });
        node.input_source = seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from("node_1").expect("valid fixture ID"));
        node.position = Some(seaglass_types::pipeline::position::Position::new(300.0, 200.0));
        node
    }
