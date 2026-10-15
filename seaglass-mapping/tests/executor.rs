#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_mapping::executor::{MappingExecutor, MappingExecutorError};
use seaglass_types::mapping_schema::{
    DataEndpoint, DataFormat, FieldMapping, FieldReference, MappingDocument, MappingMetadata,
};

fn minimal_document(mappings: Vec<FieldMapping>) -> MappingDocument {
    MappingDocument {
        metadata: MappingMetadata {
            name: "test".to_string(),
            version: "1.0".to_string(),
            description: Some("test mapping".to_string()),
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
        mappings,
        validation: None,
    }
}

struct MappingDef<'a> {
    source: &'a str,
    target: &'a str,
}

fn rename_mapping(def: MappingDef<'_>) -> FieldMapping {
    FieldMapping {
        source_field: FieldReference::Single(def.source.to_string()),
        target_field: def.target.to_string(),
        transformation_type: "RenameColumn".to_string(),
        params: None,
        where_clause: None,
        output_mode: None,
    }
}

// --- MappingSummary ---

#[test]
fn summary_reflects_document() {
    let doc = minimal_document(vec![rename_mapping(MappingDef {
        source: "old_name",
        target: "new_name",
    })]);
    let executor = MappingExecutor::new(doc);
    let summary = executor.summary();

    assert_eq!(summary.name, "test");
    assert_eq!(summary.num_mappings, 1);
    assert_eq!(summary.target_fields, vec!["new_name"]);
}

#[test]
fn summary_multiple_mappings() {
    let doc = minimal_document(vec![
        rename_mapping(MappingDef {
            source: "a",
            target: "x",
        }),
        rename_mapping(MappingDef {
            source: "b",
            target: "y",
        }),
    ]);
    let executor = MappingExecutor::new(doc);
    let summary = executor.summary();

    assert_eq!(summary.num_mappings, 2);
    assert_eq!(summary.target_fields, vec!["x", "y"]);
}

#[test]
fn summary_display_includes_name() {
    let doc = minimal_document(vec![rename_mapping(MappingDef {
        source: "a",
        target: "b",
    })]);
    let executor = MappingExecutor::new(doc);
    let display = format!("{}", executor.summary());
    assert!(
        display.contains("test"),
        "display should include mapping name"
    );
}

// --- MappingExecutorError ---

#[test]
fn executor_error_display() {
    let err = MappingExecutorError::MissingSourceField("col".to_string());
    assert!(err.to_string().contains("col"));

    let err = MappingExecutorError::TypeMismatch {
        expected: "String".to_string(),
        actual: "Int64".to_string(),
    };
    assert!(err.to_string().contains("String"));
    assert!(err.to_string().contains("Int64"));
}
