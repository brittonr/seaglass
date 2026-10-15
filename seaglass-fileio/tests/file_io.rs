#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use std::fmt::Debug;

use seaglass_fileio::file_io::*;
use tempfile::TempDir;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    ok_or_return(TempDir::new(), context)
}

// --- read_text_file / write_text_file round-trip ---

#[test]
fn text_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for text_file_round_trip") else {
        return;
    };
    let path = dir.path().join("test.txt");
    let Some(()) = ok_or_return(
        write_text_file(&path, "hello world"),
        "write text round trip",
    ) else {
        return;
    };
    let Some(content) = ok_or_return(read_text_file(&path), "read text round trip") else {
        return;
    };
    assert_eq!(content, "hello world");
}

#[test]
fn read_nonexistent_file_fails() {
    assert!(read_text_file("/nonexistent/path.txt").is_err());
}

// --- read_json_file / write_json_file ---

#[test]
fn json_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for json_file_round_trip") else {
        return;
    };
    let path = dir.path().join("data.json");

    let data = serde_json::json!({"name": "Alice", "age": 30});
    let Some(()) = ok_or_return(write_json_file(&path, &data), "write json round trip") else {
        return;
    };
    let Some(loaded) =
        ok_or_return::<serde_json::Value, _>(read_json_file(&path), "read json round trip")
    else {
        return;
    };
    assert_eq!(loaded["name"], "Alice");
    assert_eq!(loaded["age"], 30);
}

// --- read_binary_file / write_binary_file ---

#[test]
fn binary_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for binary_file_round_trip") else {
        return;
    };
    let path = dir.path().join("data.bin");
    let data = vec![0u8, 1, 2, 255, 128];
    let Some(()) = ok_or_return(write_binary_file(&path, &data), "write binary round trip") else {
        return;
    };
    let Some(loaded) = ok_or_return(read_binary_file(&path), "read binary round trip") else {
        return;
    };
    assert_eq!(loaded, data);
}

// --- file_exists ---

#[test]
fn file_exists_true_after_write() {
    let Some(dir) = temp_dir_or_return("create temp dir for file_exists_true_after_write") else {
        return;
    };
    let path = dir.path().join("exists.txt");
    assert!(!file_exists(&path));
    let Some(()) = ok_or_return(write_text_file(&path, "x"), "write file existence probe") else {
        return;
    };
    assert!(file_exists(&path));
}

// --- get_file_extension ---

#[test]
fn get_extension_csv() {
    let Some(extension) = ok_or_return(get_file_extension("data.csv"), "get csv extension") else {
        return;
    };
    assert_eq!(extension, "csv");
}

#[test]
fn get_extension_missing_fails() {
    assert!(get_file_extension("noext").is_err());
}

// --- copy_file ---

#[test]
fn copy_file_preserves_content() {
    let Some(dir) = temp_dir_or_return("create temp dir for copy_file_preserves_content") else {
        return;
    };
    let src = dir.path().join("src.txt");
    let dst = dir.path().join("dst.txt");
    let Some(()) = ok_or_return(write_text_file(&src, "copy me"), "write copy source") else {
        return;
    };
    let Some(()) = ok_or_return(copy_file(&src, &dst), "copy file contents") else {
        return;
    };
    let Some(content) = ok_or_return(read_text_file(&dst), "read copied destination") else {
        return;
    };
    assert_eq!(content, "copy me");
}

// --- create_backup_at ---

#[test]
fn create_backup_creates_file() {
    let Some(dir) = temp_dir_or_return("create temp dir for create_backup_creates_file") else {
        return;
    };
    let path = dir.path().join("original.txt");
    let Some(()) = ok_or_return(write_text_file(&path, "backup me"), "write backup source") else {
        return;
    };
    let Some(backup_path) = ok_or_return(
        create_backup_at(&path, "20260327_120000"),
        "create timestamped backup",
    ) else {
        return;
    };
    assert!(std::path::Path::new(&backup_path).exists());
    let Some(content) = ok_or_return(
        std::fs::read_to_string(&backup_path),
        "read backup contents",
    ) else {
        return;
    };
    assert_eq!(content, "backup me");
    assert!(backup_path.contains("20260327_120000"));
}

// --- remove_file ---

#[test]
fn remove_file_deletes() {
    let Some(dir) = temp_dir_or_return("create temp dir for remove_file_deletes") else {
        return;
    };
    let path = dir.path().join("delete_me.txt");
    let Some(()) = ok_or_return(write_text_file(&path, "gone"), "write delete target") else {
        return;
    };
    assert!(file_exists(&path));
    let Some(()) = ok_or_return(remove_file(&path), "remove file") else {
        return;
    };
    assert!(!file_exists(&path));
}

// --- create_directories ---

#[test]
fn create_nested_dirs() {
    let Some(dir) = temp_dir_or_return("create temp dir for create_nested_dirs") else {
        return;
    };
    let nested = dir.path().join("a/b/c");
    let Some(()) = ok_or_return(create_directories(&nested), "create nested directories") else {
        return;
    };
    assert!(nested.exists());
}

// --- SafeFileWriter ---

#[test]
fn safe_writer_writes_text() {
    let Some(dir) = temp_dir_or_return("create temp dir for safe_writer_writes_text") else {
        return;
    };
    let path = dir.path().join("safe.txt");
    let writer = SafeFileWriter::new(&path);
    let Some(()) = ok_or_return(writer.write_text("safe content"), "write safe file") else {
        return;
    };
    let Some(content) = ok_or_return(read_text_file(&path), "read safe file") else {
        return;
    };
    assert_eq!(content, "safe content");
}

#[test]
fn safe_writer_with_backup() {
    let Some(dir) = temp_dir_or_return("create temp dir for safe_writer_with_backup") else {
        return;
    };
    let path = dir.path().join("overwrite.txt");
    let Some(()) = ok_or_return(write_text_file(&path, "original"), "write original file") else {
        return;
    };

    let Some(writer) = ok_or_return(
        SafeFileWriter::new(&path).with_backup_at("20260327_120000"),
        "enable safe writer backup",
    ) else {
        return;
    };
    assert!(writer.backup_path().is_some());
    let Some(()) = ok_or_return(writer.write_text("updated"), "write updated file") else {
        return;
    };
    let Some(content) = ok_or_return(read_text_file(&path), "read updated file") else {
        return;
    };
    assert_eq!(content, "updated");
}

// --- backup_path_at ---

#[test]
fn backup_path_at_includes_timestamp() {
    let result = backup_path_at("data.csv", "20260327");
    assert!(result.contains("20260327"));
    assert!(result.contains("data"));
}
