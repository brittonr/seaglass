#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::executor::async_data_loading::{
    load_data_from_file_async_with_policy, DataFormat as AsyncDataFormat,
    DataLoadConfig as AsyncDataLoadConfig,
};
use seaglass_pipeline::executor::data_loading::{
    load_data_from_file_with_policy, DataFormat, DataLoadConfig, FileLoadPolicy,
};
use seaglass_pipeline::executor::ExecutorError;
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::pipeline::config::IoConfig;
use std::fs;
use std::future::Future;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const ALLOWED_DIR_NAME: &str = "allowed";
const OUTSIDE_DIR_NAME: &str = "outside";
const INPUT_CSV_FILE_NAME: &str = "input.csv";
const INPUT_JSON_FILE_NAME: &str = "input.json";
const SECRET_CSV_FILE_NAME: &str = "secret.csv";
const SECRET_JSON_FILE_NAME: &str = "secret.json";
const ESCAPE_CSV_FILE_NAME: &str = "escape.csv";
const ESCAPE_JSON_FILE_NAME: &str = "escape.json";
const CSV_ALLOWED_CONTENT: &str = "name,age\nAlice,30\nBob,25\n";
const CSV_OUTSIDE_CONTENT: &str = "name,age\nMallory,41\n";
const JSON_SINGLE_RECORD_CONTENT: &str = r#"[{"name":"Mallory"}]"#;
const JSON_TWO_RECORD_CONTENT: &str = r#"[{"name":"Alice"},{"name":"Bob"}]"#;
const APPROVED_ROOT_LIMIT_BYTES: u64 = 1024;
const SMALL_WHOLE_FILE_LIMIT_BYTES: u64 = 1;
const EXPECTED_ALLOWED_ROW_COUNT: usize = 2;
const EXPECTED_ALLOWED_COLUMN_COUNT: usize = 2;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    ok_or_return(TempDir::new(), context)
}

fn create_dir_or_return(path: &Path, context: &str) -> bool {
    ok_or_return(fs::create_dir_all(path), context).is_some()
}

struct FileWrite<'a> {
    path: &'a Path,
    content: &'a str,
    context: &'a str,
}

fn write_file_or_return(request: FileWrite<'_>) -> bool {
    ok_or_return(fs::write(request.path, request.content), request.context).is_some()
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn policy_for_root(root: &Path, limit_bytes: u64) -> FileLoadPolicy {
    FileLoadPolicy::new(vec![root.to_path_buf()], limit_bytes)
}

fn csv_config() -> DataLoadConfig {
    DataLoadConfig {
        format: DataFormat::Csv,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    }
}

fn json_config() -> DataLoadConfig {
    DataLoadConfig {
        format: DataFormat::Json,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    }
}

fn async_json_config() -> AsyncDataLoadConfig {
    AsyncDataLoadConfig {
        format: AsyncDataFormat::Json,
        has_header: true,
        csv_delimiter: b',',
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    }
}

fn build_root_paths(tmp: &TempDir) -> (PathBuf, PathBuf) {
    (
        tmp.path().join(ALLOWED_DIR_NAME),
        tmp.path().join(OUTSIDE_DIR_NAME),
    )
}

fn run_async_test<F>(future: F) -> Result<(), String>
where
    F: Future<Output = Result<(), String>>,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("async hardening runtime should build: {error}"))?;
    runtime.block_on(future)
}

fn load_sync_dataframe_or_return(
    path: &Path,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
    context: &str,
) -> Option<polars::prelude::DataFrame> {
    ok_or_return(
        load_data_from_file_with_policy(&path_string(path), config, policy),
        context,
    )
}

fn load_sync_error_or_return(
    path: &Path,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
    context: &str,
) -> Option<ExecutorError> {
    let result = load_data_from_file_with_policy(&path_string(path), config, policy);
    assert!(result.is_err(), "{context}");
    result.err()
}

async fn load_async_error_or_return(
    path: &Path,
    config: &AsyncDataLoadConfig,
    policy: &FileLoadPolicy,
    context: &str,
) -> Option<ExecutorError> {
    let result = load_data_from_file_async_with_policy(&path_string(path), config, policy).await;
    assert!(result.is_err(), "{context}");
    result.err()
}

#[test]
fn configured_delimiter_reaches_direct_sync_and_async_csv_loaders() {
    let dir = TempDir::new().expect("CSV test directory");
    let input = dir.path().join("semicolon.csv");
    fs::write(&input, "name;age\nAlice;30\nBob;25\n").expect("CSV fixture");
    let io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![path_string(&input)]),
        output: seaglass_kernel::pipeline::OutputEndpoint::None,
        output_format: ParsedFileFormat::Csv,
        input_format: ParsedFileFormat::Csv,
        delimiter: ";".to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    let policy = policy_for_root(dir.path(), APPROVED_ROOT_LIMIT_BYTES);
    let sync_config = DataLoadConfig::from_io_config(&io).expect("sync loader configuration");
    let sync = load_data_from_file_with_policy(&path_string(&input), &sync_config, &policy)
        .expect("sync direct CSV load");
    assert_eq!(sync.get_column_names(), ["name", "age"]);
    assert_eq!(sync.height(), 2);

    let async_config =
        AsyncDataLoadConfig::from_io_config(&io).expect("async loader configuration");
    run_async_test(async {
        let loaded = load_data_from_file_async_with_policy(&path_string(&input), &async_config, &policy)
            .await
            .map_err(|error| error.to_string())?;
        assert_eq!(loaded.get_column_names(), ["name", "age"]);
        assert_eq!(loaded.height(), 2);
        Ok(())
    })
    .expect("async direct CSV load");
}

#[test]
fn unused_csv_delimiter_does_not_reject_json_input() {
    let dir = TempDir::new().expect("JSON test directory");
    let input = dir.path().join("input.json");
    fs::write(&input, JSON_TWO_RECORD_CONTENT).expect("JSON fixture");
    let io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![path_string(&input)]),
        output: seaglass_kernel::pipeline::OutputEndpoint::None,
        output_format: ParsedFileFormat::Json,
        input_format: ParsedFileFormat::Json,
        delimiter: "🚀".to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    let policy = policy_for_root(dir.path(), APPROVED_ROOT_LIMIT_BYTES);
    let sync_config = DataLoadConfig::from_io_config(&io).expect("JSON has no CSV delimiter");
    let sync = load_data_from_file_with_policy(&path_string(&input), &sync_config, &policy)
        .expect("sync JSON load");
    assert_eq!(sync.height(), 2);

    let async_config =
        AsyncDataLoadConfig::from_io_config(&io).expect("JSON has no CSV delimiter");
    run_async_test(async {
        let loaded = load_data_from_file_async_with_policy(&path_string(&input), &async_config, &policy)
            .await
            .map_err(|error| error.to_string())?;
        assert_eq!(loaded.height(), 2);
        Ok(())
    })
    .expect("async JSON load");
}

#[test]
fn empty_input_path_fails_before_current_directory_probe() {
    let policy = FileLoadPolicy::new(vec![PathBuf::from(".")], APPROVED_ROOT_LIMIT_BYTES);
    let error = load_data_from_file_with_policy(" ", &csv_config(), &policy)
        .expect_err("blank input path should fail as configuration");

    assert!(
        matches!(error, ExecutorError::Configuration(message) if message.contains("Input path"))
    );
}

#[test]
fn zero_whole_file_limit_fails_as_invalid_policy() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, _) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));

    let csv_path = allowed_root.join(INPUT_CSV_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &csv_path,
        content: CSV_ALLOWED_CONTENT,
        context: "allowed csv fixture should write",
    }));

    let policy = policy_for_root(&allowed_root, 0);
    let Some(error) = load_sync_error_or_return(
        &csv_path,
        &csv_config(),
        &policy,
        "zero file limit should fail as invalid policy",
    ) else {
        return;
    };

    assert!(
        matches!(error, ExecutorError::Configuration(message) if message.contains("read limit"))
    );
}

#[test]
fn approved_root_allows_loading_child_path() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, _) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));

    let csv_path = allowed_root.join(INPUT_CSV_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &csv_path,
        content: CSV_ALLOWED_CONTENT,
        context: "allowed csv fixture should write",
    }));

    let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
    let Some(result) = load_sync_dataframe_or_return(
        &csv_path,
        &csv_config(),
        &policy,
        "approved child path should load",
    ) else {
        return;
    };

    assert_eq!(result.height(), EXPECTED_ALLOWED_ROW_COUNT);
    assert_eq!(result.width(), EXPECTED_ALLOWED_COLUMN_COUNT);
}

#[test]
fn approved_root_rejects_absolute_path_outside_root() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, outside_root) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));
    assert!(create_dir_or_return(
        &outside_root,
        "outside root directory should build"
    ));

    let csv_path = outside_root.join(INPUT_CSV_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &csv_path,
        content: CSV_OUTSIDE_CONTENT,
        context: "outside csv fixture should write",
    }));

    let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
    let Some(error) = load_sync_error_or_return(
        &csv_path,
        &csv_config(),
        &policy,
        "outside absolute path should be rejected",
    ) else {
        return;
    };

    assert!(matches!(error, ExecutorError::PathNotApproved { .. }));
}

#[test]
fn approved_root_rejects_dotdot_traversal_outside_root() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, outside_root) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));
    assert!(create_dir_or_return(
        &outside_root,
        "outside root directory should build"
    ));

    let csv_path = outside_root.join(INPUT_CSV_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &csv_path,
        content: CSV_OUTSIDE_CONTENT,
        context: "outside csv fixture should write",
    }));

    let traversal_path = allowed_root
        .join("..")
        .join(OUTSIDE_DIR_NAME)
        .join(INPUT_CSV_FILE_NAME);
    let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
    let Some(error) = load_sync_error_or_return(
        &traversal_path,
        &csv_config(),
        &policy,
        "dotdot traversal should be rejected",
    ) else {
        return;
    };

    assert!(matches!(error, ExecutorError::PathNotApproved { .. }));
}

#[cfg(unix)]
#[test]
fn approved_root_rejects_symlink_escape() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, outside_root) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));
    assert!(create_dir_or_return(
        &outside_root,
        "outside root directory should build"
    ));

    let csv_path = outside_root.join(SECRET_CSV_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &csv_path,
        content: CSV_OUTSIDE_CONTENT,
        context: "outside secret csv fixture should write",
    }));

    let symlink_path = allowed_root.join(ESCAPE_CSV_FILE_NAME);
    assert!(ok_or_return(symlink(&csv_path, &symlink_path), "symlink should build").is_some());

    let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
    let Some(error) = load_sync_error_or_return(
        &symlink_path,
        &csv_config(),
        &policy,
        "symlink escape should be rejected",
    ) else {
        return;
    };

    assert!(matches!(error, ExecutorError::PathNotApproved { .. }));
}

#[test]
fn async_approved_root_rejects_absolute_path_outside_root() -> Result<(), String> {
    run_async_test(async {
        let Some(tmp) = temp_dir_or_return("temp dir should build") else {
            return Ok(());
        };
        let (allowed_root, outside_root) = build_root_paths(&tmp);
        assert!(create_dir_or_return(
            &allowed_root,
            "allowed root directory should build"
        ));
        assert!(create_dir_or_return(
            &outside_root,
            "outside root directory should build"
        ));

        let json_path = outside_root.join(INPUT_JSON_FILE_NAME);
        assert!(write_file_or_return(FileWrite {
            path: &json_path,
            content: JSON_SINGLE_RECORD_CONTENT,
            context: "outside json fixture should write",
        }));

        let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
        let Some(error) = load_async_error_or_return(
            &json_path,
            &async_json_config(),
            &policy,
            "outside async absolute path should be rejected",
        )
        .await
        else {
            return Ok(());
        };

        let is_path_not_approved = matches!(error, ExecutorError::PathNotApproved { .. });
        if !is_path_not_approved {
            return Err(format!("expected PathNotApproved error, got {error:?}"));
        }
        Ok(())
    })
}

#[cfg(unix)]
#[test]
fn async_approved_root_rejects_symlink_escape() -> Result<(), String> {
    run_async_test(async {
        let Some(tmp) = temp_dir_or_return("temp dir should build") else {
            return Ok(());
        };
        let (allowed_root, outside_root) = build_root_paths(&tmp);
        assert!(create_dir_or_return(
            &allowed_root,
            "allowed root directory should build"
        ));
        assert!(create_dir_or_return(
            &outside_root,
            "outside root directory should build"
        ));

        let json_path = outside_root.join(SECRET_JSON_FILE_NAME);
        assert!(write_file_or_return(FileWrite {
            path: &json_path,
            content: JSON_SINGLE_RECORD_CONTENT,
            context: "outside secret json fixture should write",
        }));

        let symlink_path = allowed_root.join(ESCAPE_JSON_FILE_NAME);
        assert!(ok_or_return(symlink(&json_path, &symlink_path), "symlink should build").is_some());

        let policy = policy_for_root(&allowed_root, APPROVED_ROOT_LIMIT_BYTES);
        let Some(error) = load_async_error_or_return(
            &symlink_path,
            &async_json_config(),
            &policy,
            "async symlink escape should be rejected",
        )
        .await
        else {
            return Ok(());
        };

        let is_path_not_approved = matches!(error, ExecutorError::PathNotApproved { .. });
        if !is_path_not_approved {
            return Err(format!("expected PathNotApproved error, got {error:?}"));
        }
        Ok(())
    })
}

#[test]
fn json_whole_file_limit_is_enforced() {
    let Some(tmp) = temp_dir_or_return("temp dir should build") else {
        return;
    };
    let (allowed_root, _) = build_root_paths(&tmp);
    assert!(create_dir_or_return(
        &allowed_root,
        "allowed root directory should build"
    ));

    let json_path = allowed_root.join(INPUT_JSON_FILE_NAME);
    assert!(write_file_or_return(FileWrite {
        path: &json_path,
        content: JSON_TWO_RECORD_CONTENT,
        context: "allowed json fixture should write",
    }));

    let policy = policy_for_root(&allowed_root, SMALL_WHOLE_FILE_LIMIT_BYTES);
    let Some(error) = load_sync_error_or_return(
        &json_path,
        &json_config(),
        &policy,
        "whole-file limit should be enforced for sync json",
    ) else {
        return;
    };

    let is_expected_error = matches!(error, ExecutorError::WholeFileReadLimitExceeded { .. });
    assert_eq!(
        is_expected_error, true,
        "expected WholeFileReadLimitExceeded error, got {error:?}"
    );
}

#[test]
fn async_json_whole_file_limit_is_enforced() -> Result<(), String> {
    run_async_test(async {
        let Some(tmp) = temp_dir_or_return("temp dir should build") else {
            return Ok(());
        };
        let (allowed_root, _) = build_root_paths(&tmp);
        assert!(create_dir_or_return(
            &allowed_root,
            "allowed root directory should build"
        ));

        let json_path = allowed_root.join(INPUT_JSON_FILE_NAME);
        assert!(write_file_or_return(FileWrite {
            path: &json_path,
            content: JSON_TWO_RECORD_CONTENT,
            context: "allowed json fixture should write",
        }));

        let policy = policy_for_root(&allowed_root, SMALL_WHOLE_FILE_LIMIT_BYTES);
        let Some(error) = load_async_error_or_return(
            &json_path,
            &async_json_config(),
            &policy,
            "whole-file limit should be enforced for async json",
        )
        .await
        else {
            return Ok(());
        };

        let is_expected_error = matches!(error, ExecutorError::WholeFileReadLimitExceeded { .. });
        if !is_expected_error {
            return Err(format!(
                "expected WholeFileReadLimitExceeded error, got {error:?}"
            ));
        }
        Ok(())
    })
}
