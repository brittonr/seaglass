mod backups;

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T>
where
    E: std::fmt::Debug,
{
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn temp_dir_or_return(context: &str) -> Option<tempfile::TempDir> {
    ok_or_return(tempfile::TempDir::new(), context)
}

// --- seaglass_data_io::file_io::read_text_file / seaglass_data_io::file_io::write_text_file round-trip ---

#[test]
fn text_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for text_file_round_trip") else {
        return;
    };
    let path = dir.path().join("test.txt");
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&path, "hello world"),
        "write text round trip",
    ) else {
        return;
    };
    let Some(content) = ok_or_return(
        seaglass_data_io::file_io::read_text_file(&path),
        "read text round trip",
    ) else {
        return;
    };
    assert_eq!(content, "hello world");
}

#[test]
fn read_nonexistent_file_fails() {
    assert!(seaglass_data_io::file_io::read_text_file("/nonexistent/path.txt").is_err());
}

// --- seaglass_data_io::file_io::read_json_file / seaglass_data_io::file_io::write_json_file ---

#[test]
fn json_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for json_file_round_trip") else {
        return;
    };
    let path = dir.path().join("data.json");

    let data = serde_json::json!({"name": "Alice", "age": 30});
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_json_file(&path, &data),
        "write json round trip",
    ) else {
        return;
    };
    let Some(loaded) = ok_or_return::<serde_json::Value, _>(
        seaglass_data_io::file_io::read_json_file(&path),
        "read json round trip",
    ) else {
        return;
    };
    assert_eq!(loaded["name"], "Alice");
    assert_eq!(loaded["age"], 30);
}

// --- seaglass_data_io::file_io::read_binary_file / seaglass_data_io::file_io::write_binary_file ---

#[test]
fn binary_file_round_trip() {
    let Some(dir) = temp_dir_or_return("create temp dir for binary_file_round_trip") else {
        return;
    };
    let path = dir.path().join("data.bin");
    let data = vec![0u8, 1, 2, 255, 128];
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_binary_file(&path, &data),
        "write binary round trip",
    ) else {
        return;
    };
    assert!(path.exists(), "binary round-trip file should exist");
    let Some(loaded) = ok_or_return(
        seaglass_data_io::file_io::read_binary_file(&path),
        "read binary round trip",
    ) else {
        return;
    };
    assert_eq!(loaded, data);
}

// --- seaglass_data_io::file_io::file_exists ---

#[test]
fn file_exists_true_after_write() {
    let Some(dir) = temp_dir_or_return("create temp dir for file_exists_true_after_write") else {
        return;
    };
    let path = dir.path().join("exists.txt");
    assert!(!seaglass_data_io::file_io::file_exists(&path));
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&path, "x"),
        "write file existence probe",
    ) else {
        return;
    };
    assert!(seaglass_data_io::file_io::file_exists(&path));
}

// --- seaglass_data_io::file_io::get_file_extension ---

#[test]
fn get_extension_csv() {
    let Some(extension) = ok_or_return(
        seaglass_data_io::file_io::get_file_extension("data.csv"),
        "get csv extension",
    ) else {
        return;
    };
    assert_eq!(extension, "csv");
}

#[test]
fn get_extension_missing_fails() {
    assert!(seaglass_data_io::file_io::get_file_extension("noext").is_err());
}

// --- seaglass_data_io::file_io::copy_file ---

#[test]
fn copy_file_preserves_content() {
    let Some(dir) = temp_dir_or_return("create temp dir for copy_file_preserves_content") else {
        return;
    };
    let src = dir.path().join("src.txt");
    let dst = dir.path().join("dst.txt");
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&src, "copy me"),
        "write copy source",
    ) else {
        return;
    };
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::copy_file(&src, &dst),
        "copy file contents",
    ) else {
        return;
    };
    assert!(dst.exists(), "copy destination should exist");
    let Some(content) = ok_or_return(
        seaglass_data_io::file_io::read_text_file(&dst),
        "read copied destination",
    ) else {
        return;
    };
    assert_eq!(content, "copy me");
}

// --- seaglass_data_io::file_io::create_backup_at ---

#[test]
fn create_backup_creates_file() {
    let Some(dir) = temp_dir_or_return("create temp dir for create_backup_creates_file") else {
        return;
    };
    let path = dir.path().join("original.txt");
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&path, "backup me"),
        "write backup source",
    ) else {
        return;
    };
    let Some(backup_path) = ok_or_return(
        seaglass_data_io::file_io::create_backup_at(&path, "20260327_120000"),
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

// --- seaglass_data_io::file_io::remove_file ---

#[test]
fn remove_file_deletes() {
    let Some(dir) = temp_dir_or_return("create temp dir for remove_file_deletes") else {
        return;
    };
    let path = dir.path().join("delete_me.txt");
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&path, "gone"),
        "write delete target",
    ) else {
        return;
    };
    assert!(seaglass_data_io::file_io::file_exists(&path));
    let Some(()) = ok_or_return(seaglass_data_io::file_io::remove_file(&path), "remove file")
    else {
        return;
    };
    assert!(!seaglass_data_io::file_io::file_exists(&path));
}

// --- seaglass_data_io::file_io::create_directories ---

#[test]
fn create_nested_dirs() {
    let Some(dir) = temp_dir_or_return("create temp dir for create_nested_dirs") else {
        return;
    };
    let nested = dir.path().join("a/b/c");
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::create_directories(&nested),
        "create nested directories",
    ) else {
        return;
    };
    assert!(nested.exists());
}

// --- seaglass_data_io::file_io::SafeFileWriter ---

#[test]
fn safe_writer_writes_text() {
    let Some(dir) = temp_dir_or_return("create temp dir for safe_writer_writes_text") else {
        return;
    };
    let path = dir.path().join("safe.txt");
    let writer = seaglass_data_io::file_io::SafeFileWriter::new(&path);
    let Some(()) = ok_or_return(writer.write_text("safe content"), "write safe file") else {
        return;
    };
    let Some(content) = ok_or_return(
        seaglass_data_io::file_io::read_text_file(&path),
        "read safe file",
    ) else {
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
    let Some(()) = ok_or_return(
        seaglass_data_io::file_io::write_text_file(&path, "original"),
        "write original file",
    ) else {
        return;
    };

    let Some(writer) = ok_or_return(
        seaglass_data_io::file_io::SafeFileWriter::new(&path).with_backup_at("20260327_120000"),
        "enable safe writer backup",
    ) else {
        return;
    };
    assert!(writer.backup_path().is_some());
    let Some(()) = ok_or_return(writer.write_text("updated"), "write updated file") else {
        return;
    };
    let Some(content) = ok_or_return(
        seaglass_data_io::file_io::read_text_file(&path),
        "read updated file",
    ) else {
        return;
    };
    assert_eq!(content, "updated");
}

// --- backup_path_at ---

#[test]
fn backup_path_at_includes_timestamp() {
    let result = seaglass_data_io::file_io::backup_path_at("data.csv", "20260327");
    assert!(result.contains("20260327"));
    assert!(result.contains("data"));
}
