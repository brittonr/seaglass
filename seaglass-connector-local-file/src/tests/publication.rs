use super::support::*;
use super::*;

#[cfg(unix)]
#[test]
fn staged_sink_preserves_existing_target_and_leaves_no_orphan() {
    use std::os::unix::fs::PermissionsExt;
    let root = TestDirectory::new();
    let directory = root.0.join("nested");
    std::fs::create_dir(&directory).expect("create artifact directory");
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))
        .expect("secure artifact directory");
    let target = directory.join("artifact.parquet");
    std::fs::write(&target, b"original").expect("write original");
    let relative = std::path::Path::new("nested/artifact.parquet");
    let pinned = policy::secure::open_root(&root.0).expect("pin root");

    assert!(policy::secure::write_local_artifact_bytes(&pinned, relative, b"replacement").is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"original");
    assert_no_staging_files(&directory);

    std::fs::remove_file(&target).expect("remove original");
    policy::secure::write_local_artifact_bytes(&pinned, relative, b"complete")
        .expect("publish new artifact");
    assert_eq!(std::fs::read(&target).unwrap(), b"complete");
    assert_no_staging_files(&directory);
}

#[cfg(unix)]
#[test]
fn staged_sink_publishes_through_new_directories() {
    let root = TestDirectory::new();
    let pinned = policy::secure::open_root(&root.0).expect("pin root");
    let relative = std::path::Path::new("nested/child/artifact.parquet");
    policy::secure::write_local_artifact_bytes(&pinned, relative, b"complete")
        .expect("publish inside newly created directories");
    assert_eq!(
        std::fs::read(root.0.join(relative)).expect("read published artifact"),
        b"complete"
    );
    assert_no_staging_files(&root.0.join("nested/child"));
}

#[cfg(target_os = "linux")]
fn unsyncable_root(path: &std::path::Path) -> std::fs::File {
    use std::os::fd::FromRawFd;
    use std::os::unix::ffi::OsStrExt;

    let path =
        std::ffi::CString::new(path.as_os_str().as_bytes()).expect("isolated root path has no NUL");
    // O_PATH permits descriptor-relative publication but not fsync.
    // SAFETY: path is NUL-terminated; the successful descriptor is owned below.
    let descriptor = unsafe {
        libc::open(
            path.as_ptr(),
            libc::O_PATH | libc::O_DIRECTORY | libc::O_CLOEXEC,
        )
    };
    assert!(
        descriptor >= 0,
        "open root: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: open returned a uniquely owned descriptor.
    unsafe { std::fs::File::from_raw_fd(descriptor) }
}

#[cfg(target_os = "linux")]
#[test]
fn staged_sink_requires_directory_sync_before_success() {
    let root = TestDirectory::new();
    let pinned = unsyncable_root(&root.0);
    let target = root.0.join("artifact.parquet");

    let error = policy::secure::write_local_artifact_bytes(
        &pinned,
        std::path::Path::new("artifact.parquet"),
        b"complete",
    )
    .expect_err("publication without directory persistence must not succeed");
    assert!(
        matches!(
            &error,
            TransformRegistryError::LocalEndpointFailed { function, .. } if function == "sink"
        ),
        "{error:?}"
    );
    assert_eq!(
        std::fs::read(&target).expect("linked file is visible"),
        b"complete"
    );
    assert_no_staging_files(&root.0);
}

#[cfg(target_os = "linux")]
#[test]
fn staged_sink_rejects_unsyncable_created_parent_before_writing() {
    let root = TestDirectory::new();
    let pinned = unsyncable_root(&root.0);

    let error = policy::secure::write_local_artifact_bytes(
        &pinned,
        std::path::Path::new("nested/child/artifact.parquet"),
        b"complete",
    )
    .expect_err("new parent directories must persist before publication");
    assert!(
        matches!(
            &error,
            TransformRegistryError::LocalEndpointFailed { function, .. } if function == "sink"
        ),
        "{error:?}"
    );
    assert!(root.0.join("nested").is_dir());
    assert!(!root.0.join("nested/child").exists());
}
