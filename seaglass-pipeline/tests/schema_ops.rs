#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_pipeline::executor::transformations::schema_ops::{
    admit_materialized_run_request, admit_sink_request, admit_source_request,
    apply_remove_column_transformation, apply_rename_column_transformation,
    apply_reorder_columns_transformation, apply_schema_transform_plan,
    lower_schema_transform_plan_to_backend, rename_column_static_native_metadata,
    schema_transform_plan_for_transformation, HostDataPlanePolicy, TransformPlanBackend,
};
use seaglass_provider_extism::{ExtismPluginHost, ExtismWasmProviderAdapter};
use seaglass_registry_model::{
    AbiLimits, AbiValue, DataPlaneFormat, DataPlanePayload, OperationMetadata, PlanRequest,
    PlanResponse, PluginManifest, ProviderAdapterKind, ProviderCapability, ProviderMetadata,
    RunRequest, SinkRequest, SourceRequest, TableSchema, TransformPlan, TransformPlanOp,
    PLUGIN_ABI_VERSION,
};
use seaglass_transform_registry::{
    InMemoryTransformRegistry, StaticNativeProviderLoader, TransformationMetadataRegistry,
};
use seaglass_types::pipeline::transformation::Transformation;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

const COLUMN_A: &str = "a";
const COLUMN_B: &str = "b";
const COLUMN_C: &str = "c";
const COLUMN_X: &str = "x";
const COLUMN_Y: &str = "y";
const COLUMN_OLD_NAME: &str = "old_name";
const COLUMN_NEW_NAME: &str = "new_name";
const EMPTY_COLUMN: &str = "";
const PARAM_COLUMNS: &str = "columns";
const PARAM_COLUMN_ORDER: &str = "column_order";
const PARAM_NEW_NAME: &str = "new_name";
const PARAM_OTHER: &str = "other";
const VALUE_OTHER: &str = "value";
const TRANSFORMATION_REMOVE_COLUMN: &str = "RemoveColumn";
const TRANSFORMATION_REORDER_COLUMNS: &str = "ReorderColumns";
const TRANSFORMATION_RENAME_COLUMN: &str = "RenameColumn";
const EMPTY_DESCRIPTION: &str = "";
const ROW_COUNT_ONE: usize = 1;
const ROW_COUNT_TWO: usize = 2;
const ROW_WIDTH_TWO: usize = 2;
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const SINGLE_A_VALUES: [i32; ROW_COUNT_ONE] = [1];
const SINGLE_B_VALUES: [i32; ROW_COUNT_ONE] = [2];
const SINGLE_C_VALUES: [i32; ROW_COUNT_ONE] = [3];
const X_VALUES: [i32; ROW_COUNT_ONE] = [1];
const XY_VALUES: [i32; ROW_COUNT_TWO] = [10, 20];
const REMOVE_B_JSON: &str = r#"["b"]"#;
const REMOVE_A_C_JSON: &str = r#"["a", "c"]"#;
const REMOVE_Z_JSON: &str = r#"["z"]"#;
const REORDER_C_B_A_JSON: &str = r#"["c", "b", "a"]"#;
const REORDER_C_ONLY_JSON: &str = r#"["c"]"#;
const REORDER_C_A_Z_JSON: &str = r#"["c", "a", "z"]"#;

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

#[derive(Debug, Clone, Default)]
struct FixtureExtismHost {
    responses: BTreeMap<String, Vec<u8>>,
}

impl FixtureExtismHost {
    fn with_json_response<T: Serialize>(mut self, function: &str, response: &T) -> Self {
        let encoded = match serde_json::to_vec(response) {
            Ok(encoded) => encoded,
            Err(error) => {
                assert!(false, "fixture response should encode as JSON: {error}");
                return self;
            }
        };
        let previous = self.responses.insert(function.to_string(), encoded);
        assert!(previous.is_none());
        self
    }
}

impl ExtismPluginHost for FixtureExtismHost {
    fn call(&mut self, function: &str, _input: &[u8]) -> Result<Vec<u8>, String> {
        self.responses
            .get(function)
            .cloned()
            .ok_or_else(|| format!("missing fixture response for {function}"))
    }
}

fn abi_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 128,
        max_parameters: 8,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: 1024,
        max_rows: 16,
        max_endpoint_bytes: 128,
    }
}

fn empty_schema() -> TableSchema {
    TableSchema { fields: Vec::new() }
}

fn static_rename_operation() -> Option<OperationMetadata> {
    let rename_metadata = rename_column_static_native_metadata();
    let registry = InMemoryTransformRegistry::new();
    ok_or_return(
        registry.register_metadata(rename_metadata),
        "RenameColumn metadata should register for fixture comparison",
    )?;
    let manifest = ok_or_return(
        StaticNativeProviderLoader::builtin().load_manifest(&registry),
        "static-native manifest should expose RenameColumn for fixture comparison",
    )?;
    manifest.operations.into_iter().next()
}

fn extism_rename_manifest(operation: OperationMetadata) -> PluginManifest {
    PluginManifest {
        abi_version: PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: "fixture-extism-rename".to_string(),
            version: "1".to_string(),
            display_name: "Fixture Extism Rename".to_string(),
            description: "Fixture Extism provider for RenameColumn parity".to_string(),
            adapter: ProviderAdapterKind::ExtismWasm,
            capabilities: vec![ProviderCapability::PureTransformPlan],
        },
        operations: vec![operation],
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

fn rename_plan_request() -> PlanRequest {
    let mut params = BTreeMap::new();
    params.insert(
        PARAM_NEW_NAME.to_string(),
        AbiValue::String(COLUMN_Y.to_string()),
    );
    PlanRequest {
        provider: "fixture-extism-rename".to_string(),
        operation: TRANSFORMATION_RENAME_COLUMN.to_string(),
        params,
        input_schema: empty_schema(),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    }
}

fn rename_plan_response(plan: TransformPlan) -> PlanResponse {
    PlanResponse {
        plan: Some(plan),
        diagnostics: Vec::new(),
    }
}

fn inline_payload(format: DataPlaneFormat, bytes: Vec<u8>, rows: Option<u64>) -> DataPlanePayload {
    DataPlanePayload {
        byte_count: bytes.len() as u64,
        bytes: Some(bytes),
        artifact_ref: None,
        row_count: rows,
        format,
        schema_hash: "schema-fixture".to_string(),
        data_hash: "data-fixture".to_string(),
    }
}

fn artifact_payload(format: DataPlaneFormat, artifact_ref: &str) -> DataPlanePayload {
    DataPlanePayload {
        byte_count: 16,
        bytes: None,
        artifact_ref: Some(artifact_ref.to_string()),
        row_count: Some(1),
        format,
        schema_hash: "schema-fixture".to_string(),
        data_hash: "data-fixture".to_string(),
    }
}

struct TransformRequest<'a> {
    type_name: &'a str,
    column: &'a str,
    params: Option<HashMap<String, String>>,
}

struct ParamEntry<'a> {
    key: &'a str,
    value: &'a str,
}

struct ColumnReadRequest<'a> {
    column_name: &'a str,
    context: &'a str,
}

fn transformation(request: TransformRequest<'_>) -> Transformation {
    debug_assert!(!request.type_name.is_empty());

    let mut transformation =
        Transformation::new(request.type_name, request.column, EMPTY_DESCRIPTION);
    transformation.params = request.params;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn shared_dataframe(dataframe: DataFrame) -> SharedDataFrame {
    dataframe.into()
}

fn single_row_abc_dataframe() -> Option<SharedDataFrame> {
    let dataframe = ok_or_return(
        df!(COLUMN_A => SINGLE_A_VALUES, COLUMN_B => SINGLE_B_VALUES, COLUMN_C => SINGLE_C_VALUES),
        "single-row abc dataframe should build",
    )?;
    Some(shared_dataframe(dataframe))
}

fn single_row_ab_dataframe() -> Option<SharedDataFrame> {
    let dataframe = ok_or_return(
        df!(COLUMN_A => SINGLE_A_VALUES, COLUMN_B => SINGLE_B_VALUES),
        "single-row ab dataframe should build",
    )?;
    Some(shared_dataframe(dataframe))
}

fn single_row_x_dataframe() -> Option<SharedDataFrame> {
    let dataframe = ok_or_return(
        df!(COLUMN_X => X_VALUES),
        "single-row x dataframe should build",
    )?;
    Some(shared_dataframe(dataframe))
}

fn renamed_column_dataframe() -> Option<SharedDataFrame> {
    let dataframe = ok_or_return(
        df!(COLUMN_OLD_NAME => [1i32, 2, 3]),
        "rename-source dataframe should build",
    )?;
    Some(shared_dataframe(dataframe))
}

fn two_row_x_dataframe() -> Option<SharedDataFrame> {
    let dataframe = ok_or_return(
        df!(COLUMN_X => XY_VALUES),
        "two-row x dataframe should build",
    )?;
    Some(shared_dataframe(dataframe))
}

fn params_with_entry(entry: ParamEntry<'_>) -> HashMap<String, String> {
    debug_assert!(!entry.key.is_empty());
    debug_assert!(!entry.value.is_empty());

    let mut params = HashMap::with_capacity(1);
    params.insert(entry.key.to_string(), entry.value.to_string());
    params
}

fn column_names(dataframe: &DataFrame) -> Vec<String> {
    dataframe
        .get_column_names()
        .iter()
        .map(|name| name.as_str().to_string())
        .collect()
}

fn int_values(dataframe: &DataFrame, request: ColumnReadRequest<'_>) -> Option<Vec<i32>> {
    debug_assert!(!request.column_name.is_empty());
    debug_assert!(!request.context.is_empty());

    let column = ok_or_return(dataframe.column(request.column_name), request.context)?;
    let int_column = ok_or_return(column.i32(), request.context)?;
    Some(int_column.into_no_null_iter().collect())
}

#[test]
fn remove_single_column() {
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMNS,
            value: REMOVE_B_JSON,
        })),
    });

    let Some(result) = ok_or_return(
        apply_remove_column_transformation(dataframe, &transformation),
        "single-column removal should succeed",
    ) else {
        return;
    };
    assert_eq!(result.width(), ROW_WIDTH_TWO);
    assert_eq!(column_names(&result), vec![COLUMN_A, COLUMN_C]);
    assert!(result.column(COLUMN_B).is_err());
}

#[test]
fn remove_multiple_columns() {
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMNS,
            value: REMOVE_A_C_JSON,
        })),
    });

    let Some(result) = ok_or_return(
        apply_remove_column_transformation(dataframe, &transformation),
        "multi-column removal should succeed",
    ) else {
        return;
    };
    assert_eq!(result.width(), ROW_COUNT_ONE);
    assert!(result.column(COLUMN_B).is_ok());
}

#[test]
fn remove_nonexistent_column_fails() {
    // A misspelled name used to be skipped with a warning, leaving the intended column in
    // the output.
    debug_assert!(REMOVE_Z_JSON.contains("z"));

    let Some(dataframe) = single_row_ab_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMNS,
            value: REMOVE_Z_JSON,
        })),
    });

    let error = apply_remove_column_transformation(dataframe, &transformation)
        .expect_err("removing a missing column must fail");
    assert_eq!(
        error.to_string(),
        "Transformation failed: RemoveColumn: column 'z' does not exist; columns: a, b"
    );
}

#[test]
fn remove_lists_each_column_once() {
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMNS,
            value: "a, a",
        })),
    });

    let result = apply_remove_column_transformation(dataframe, &transformation)
        .expect("a repeated name removes its column once");
    assert_eq!(column_names(&result), vec![COLUMN_B, COLUMN_C]);
}

#[test]
fn remove_no_params_errors() {
    let Some(dataframe) = single_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: None,
    });
    assert!(apply_remove_column_transformation(dataframe, &transformation).is_err());
}

#[test]
fn remove_missing_columns_key_errors() {
    let Some(dataframe) = single_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_OTHER,
            value: VALUE_OTHER,
        })),
    });
    assert!(apply_remove_column_transformation(dataframe, &transformation).is_err());
}

#[test]
fn reorder_columns_reverses_order() {
    debug_assert!(REORDER_C_B_A_JSON.contains(COLUMN_C));

    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMN_ORDER,
            value: REORDER_C_B_A_JSON,
        })),
    });

    let Some(result) = ok_or_return(
        apply_reorder_columns_transformation(dataframe, &transformation),
        "column reorder should succeed",
    ) else {
        return;
    };
    assert_eq!(
        column_names(&result),
        vec![
            COLUMN_C.to_string(),
            COLUMN_B.to_string(),
            COLUMN_A.to_string(),
        ]
    );
}

#[test]
fn remove_and_reorder_accept_comma_separated_lists() {
    // Both parameters only parsed JSON arrays, so `columns = "a, c"` failed with serde's
    // `expected value at line 1 column 1` while Sort and Deduplicate accept the same text.
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let remove = transformation(TransformRequest {
        type_name: TRANSFORMATION_REMOVE_COLUMN,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMNS,
            value: "a, c",
        })),
    });
    let reorder = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMN_ORDER,
            value: "c,b",
        })),
    });

    let removed = apply_remove_column_transformation(dataframe.clone(), &remove)
        .expect("a comma-separated removal list should parse");
    let reordered = apply_reorder_columns_transformation(dataframe, &reorder)
        .expect("a comma-separated column order should parse");

    assert_eq!(column_names(&removed), vec![COLUMN_B.to_string()]);
    assert_eq!(
        column_names(&reordered),
        vec![
            COLUMN_C.to_string(),
            COLUMN_B.to_string(),
            COLUMN_A.to_string(),
        ]
    );
}

#[test]
fn reorder_partial_list_keeps_remaining() {
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMN_ORDER,
            value: REORDER_C_ONLY_JSON,
        })),
    });

    let Some(result) = ok_or_return(
        apply_reorder_columns_transformation(dataframe, &transformation),
        "partial reorder should succeed",
    ) else {
        return;
    };
    assert_eq!(column_names(&result), vec![COLUMN_C, COLUMN_A, COLUMN_B]);
}

#[test]
fn reorder_unknown_column_fails() {
    // An unknown name used to be skipped with a warning, so a typo left the order unchanged.
    let Some(dataframe) = single_row_abc_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMN_ORDER,
            value: REORDER_C_A_Z_JSON,
        })),
    });

    let error = apply_reorder_columns_transformation(dataframe, &transformation)
        .expect_err("reordering an unknown column must fail");
    assert_eq!(
        error.to_string(),
        "Transformation failed: ReorderColumns: column 'z' does not exist; columns: a, b, c"
    );
}

#[test]
fn reorder_no_params_errors() {
    let Some(dataframe) = single_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: None,
    });
    assert!(apply_reorder_columns_transformation(dataframe, &transformation).is_err());
}

#[test]
fn empty_column_order_fails_without_panicking() {
    let dataframe = single_row_abc_dataframe().unwrap();
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_REORDER_COLUMNS,
        column: EMPTY_COLUMN,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_COLUMN_ORDER,
            value: "[]",
        })),
    });
    let error = apply_reorder_columns_transformation(dataframe, &transformation)
        .expect_err("empty column order must be rejected");
    assert!(error.to_string().contains("at least one column"));
}

#[test]
fn empty_rename_target_fails_without_panicking() {
    let dataframe = single_row_x_dataframe().unwrap();
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(HashMap::from([(
            PARAM_NEW_NAME.to_string(),
            EMPTY_COLUMN.to_string(),
        )])),
    });
    let error = apply_rename_column_transformation(dataframe, &transformation)
        .expect_err("empty rename target must be rejected");
    assert!(error.to_string().contains("non-empty"));
}

#[test]
fn rename_column_changes_name() {
    let Some(dataframe) = renamed_column_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_OLD_NAME,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_NEW_NAME,
            value: COLUMN_NEW_NAME,
        })),
    });

    let Some(result) = ok_or_return(
        apply_rename_column_transformation(dataframe, &transformation),
        "column rename should succeed",
    ) else {
        return;
    };
    assert!(result.column(COLUMN_NEW_NAME).is_ok());
    assert!(result.column(COLUMN_OLD_NAME).is_err());
}

#[test]
fn rename_preserves_data() {
    debug_assert!(COLUMN_X != COLUMN_Y);

    let Some(dataframe) = two_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_NEW_NAME,
            value: COLUMN_Y,
        })),
    });

    let Some(result) = ok_or_return(
        apply_rename_column_transformation(dataframe, &transformation),
        "renaming x to y should preserve the values",
    ) else {
        return;
    };
    let Some(values) = int_values(
        &result,
        ColumnReadRequest {
            column_name: COLUMN_Y,
            context: "renamed y column should contain integers",
        },
    ) else {
        return;
    };
    assert_eq!(values, XY_VALUES);
}

#[test]
fn static_native_rename_plan_matches_legacy_behavior() {
    debug_assert!(COLUMN_X != COLUMN_Y);

    let Some(dataframe) = two_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_NEW_NAME,
            value: COLUMN_Y,
        })),
    });

    let Some(plan) = ok_or_return(
        schema_transform_plan_for_transformation(&transformation),
        "rename transformation should lower to an ABI plan",
    ) else {
        return;
    };
    assert_eq!(
        plan.required_capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
    assert!(matches!(
        plan.steps.first().map(|step| &step.op),
        Some(TransformPlanOp::RenameColumn { from, to }) if from == COLUMN_X && to == COLUMN_Y
    ));

    let Some(plan_result) = ok_or_return(
        apply_schema_transform_plan(dataframe.clone(), &plan),
        "static-native plan should apply through host lowering",
    ) else {
        return;
    };
    let Some(legacy_result) = ok_or_return(
        apply_rename_column_transformation(dataframe, &transformation),
        "legacy rename should still apply",
    ) else {
        return;
    };

    assert_eq!(column_names(&plan_result), column_names(&legacy_result));
    assert_eq!(
        int_values(
            &plan_result,
            ColumnReadRequest {
                column_name: COLUMN_Y,
                context: "plan-lowered y column should contain integers",
            },
        ),
        int_values(
            &legacy_result,
            ColumnReadRequest {
                column_name: COLUMN_Y,
                context: "legacy y column should contain integers",
            },
        )
    );
}

fn assert_extism_plan_applies(extism_plan: &TransformPlan) {
    let Some(dataframe) = two_row_x_dataframe() else {
        return;
    };
    let Some(result) = ok_or_return(
        apply_schema_transform_plan(dataframe, extism_plan),
        "Extism fixture plan should apply through host lowering",
    ) else {
        return;
    };
    assert_eq!(column_names(&result), vec![COLUMN_Y.to_string()]);
}

#[test]
fn extism_fixture_rename_matches_static_native_metadata_and_plan() {
    debug_assert!(COLUMN_X != COLUMN_Y);

    let Some(static_operation) = static_rename_operation() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_NEW_NAME,
            value: COLUMN_Y,
        })),
    });
    let Some(static_plan) = ok_or_return(
        schema_transform_plan_for_transformation(&transformation),
        "static RenameColumn fixture should lower to an ABI plan",
    ) else {
        return;
    };
    let host = FixtureExtismHost::default()
        .with_json_response(
            "metadata",
            &extism_rename_manifest(static_operation.clone()),
        )
        .with_json_response("plan", &rename_plan_response(static_plan.clone()));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::PureTransformPlan],
    );

    let Some(extism_manifest) = ok_or_return(
        adapter.load_manifest(),
        "Extism fixture should expose RenameColumn metadata",
    ) else {
        return;
    };
    let Some(extism_plan_response) = ok_or_return(
        adapter.plan(&rename_plan_request()),
        "Extism fixture should expose RenameColumn plan",
    ) else {
        return;
    };
    let Some(extism_plan) = extism_plan_response.plan else {
        assert!(false, "Extism fixture should return a declarative plan");
        return;
    };
    let Some(extism_operation) = extism_manifest.operations.first() else {
        assert!(false, "Extism fixture manifest should include RenameColumn");
        return;
    };

    assert_eq!(
        extism_manifest.provider.adapter,
        ProviderAdapterKind::ExtismWasm
    );
    assert_eq!(extism_operation.name, static_operation.name);
    assert_eq!(
        extism_operation.parameter_schema,
        static_operation.parameter_schema
    );
    assert_eq!(extism_plan, static_plan);
    assert_extism_plan_applies(&extism_plan);
}

#[test]
fn host_owned_lowering_validates_plan_capabilities_and_backend_seams() {
    debug_assert!(COLUMN_X != COLUMN_Y);

    let Some(dataframe) = two_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_NEW_NAME,
            value: COLUMN_Y,
        })),
    });
    let Some(plan) = ok_or_return(
        schema_transform_plan_for_transformation(&transformation),
        "rename transformation should produce a host-owned TransformPlan",
    ) else {
        return;
    };

    let Some(native_result) = ok_or_return(
        lower_schema_transform_plan_to_backend(
            dataframe.clone(),
            &plan,
            TransformPlanBackend::NativePolars,
            abi_limits(),
        ),
        "native Polars backend should lower the host-owned plan",
    ) else {
        return;
    };
    assert_eq!(column_names(&native_result), vec![COLUMN_Y.to_string()]);

    let future_backend = lower_schema_transform_plan_to_backend(
        dataframe.clone(),
        &plan,
        TransformPlanBackend::DataFusion,
        abi_limits(),
    );
    assert!(future_backend.is_err());

    let mut denied_plan = plan;
    denied_plan
        .required_capabilities
        .push(ProviderCapability::MaterializedRun);
    let denied = lower_schema_transform_plan_to_backend(
        dataframe,
        &denied_plan,
        TransformPlanBackend::NativePolars,
        abi_limits(),
    );
    assert!(denied.is_err());
}

#[test]
fn data_plane_admission_requires_bounded_host_owned_payloads_and_explicit_io_authority() {
    let abi_bounds = abi_limits();
    let materialized_policy = HostDataPlanePolicy::materialized_inline(abi_bounds);
    let inline = inline_payload(DataPlaneFormat::ArrowIpc, vec![1, 2, 3, 4], Some(1));
    let run_request = RunRequest {
        provider: "fixture-extism-run".to_string(),
        operation: TRANSFORMATION_RENAME_COLUMN.to_string(),
        params: BTreeMap::new(),
        input: inline,
        limits: abi_bounds,
        allowed_capabilities: vec![ProviderCapability::MaterializedRun],
    };
    let Some(admission) = ok_or_return(
        admit_materialized_run_request(&run_request, &materialized_policy),
        "bounded inline materialized run should be admitted by host policy",
    ) else {
        return;
    };
    assert_eq!(admission.format, DataPlaneFormat::ArrowIpc);
    assert!(admission.materialized_inline);
    assert_eq!(admission.byte_count, 4);

    let artifact_run = RunRequest {
        input: artifact_payload(DataPlaneFormat::Parquet, "outside-host-artifact"),
        ..run_request.clone()
    };
    assert!(admit_materialized_run_request(&artifact_run, &materialized_policy).is_err());

    let source_request = SourceRequest {
        provider: "fixture-source".to_string(),
        endpoint: "read".to_string(),
        params: BTreeMap::new(),
        limits: abi_bounds,
        allowed_capabilities: vec![ProviderCapability::SourceRead],
    };
    assert!(
        admit_source_request(&source_request, &HostDataPlanePolicy::pure_plan(abi_bounds)).is_err()
    );
    let source_policy = HostDataPlanePolicy {
        limits: abi_bounds,
        allowed_formats: Vec::new(),
        allowed_capabilities: vec![ProviderCapability::SourceRead],
        allow_inline_bytes: false,
        allow_artifact_refs: false,
    };
    assert!(admit_source_request(&source_request, &source_policy).is_ok());

    let sink_policy = HostDataPlanePolicy {
        limits: abi_bounds,
        allowed_formats: vec![DataPlaneFormat::Parquet],
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
        allow_inline_bytes: true,
        allow_artifact_refs: false,
    };
    let sink_request = SinkRequest {
        provider: "fixture-sink".to_string(),
        endpoint: "write".to_string(),
        params: BTreeMap::new(),
        input: inline_payload(DataPlaneFormat::Parquet, vec![9, 8, 7], Some(1)),
        limits: abi_bounds,
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    };
    assert!(admit_sink_request(&sink_request, &sink_policy).is_ok());
}

#[test]
fn static_native_rename_manifest_preserves_builtin_metadata() {
    let rename_metadata = rename_column_static_native_metadata();
    let registry = InMemoryTransformRegistry::new();
    let Some(_) = ok_or_return(
        registry.register_metadata(rename_metadata.clone()),
        "RenameColumn metadata should register in ABI registry",
    ) else {
        return;
    };

    let Some(manifest) = ok_or_return(
        StaticNativeProviderLoader::builtin().load_manifest(&registry),
        "static-native manifest should load from ABI registry",
    ) else {
        return;
    };
    let Some(operation) = manifest.operations.first() else {
        assert!(
            false,
            "static-native manifest should expose RenameColumn operation"
        );
        return;
    };

    assert_eq!(manifest.provider.name, "seaglass-builtins");
    assert_eq!(operation.name, TRANSFORMATION_RENAME_COLUMN);
    assert_eq!(operation.description, rename_metadata.description);
    assert_eq!(
        operation.parameter_schema.fields.len(),
        rename_metadata.parameters.len()
    );
    assert_eq!(
        operation.capabilities,
        vec![ProviderCapability::PureTransformPlan]
    );
}

#[test]
fn rename_no_params_errors() {
    let Some(dataframe) = single_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: None,
    });
    assert!(apply_rename_column_transformation(dataframe, &transformation).is_err());
}

#[test]
fn rename_missing_new_name_errors() {
    let Some(dataframe) = single_row_x_dataframe() else {
        return;
    };
    let transformation = transformation(TransformRequest {
        type_name: TRANSFORMATION_RENAME_COLUMN,
        column: COLUMN_X,
        params: Some(params_with_entry(ParamEntry {
            key: PARAM_OTHER,
            value: VALUE_OTHER,
        })),
    });
    assert!(apply_rename_column_transformation(dataframe, &transformation).is_err());
}
