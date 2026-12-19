use super::support::*;
use super::*;

#[cfg(unix)]
#[test]
fn source_rejects_symlinks_at_all_path_components() {
    let root = TestDirectory::new();
    let outside = TestDirectory::new();
    std::fs::write(outside.0.join("secret.parquet"), b"secret").expect("write outside artifact");
    std::os::unix::fs::symlink(&outside.0, root.0.join("linked")).expect("link outside directory");
    std::os::unix::fs::symlink(
        outside.0.join("secret.parquet"),
        root.0.join("artifact.parquet"),
    )
    .expect("link outside artifact");
    let pinned = policy::secure::open_root(&root.0).expect("pin root");

    let inside_link = policy::secure::read_local_artifact_bytes(
        &pinned,
        std::path::Path::new("linked/secret.parquet"),
        16,
    )
    .expect_err("a symlinked directory is refused");
    assert!(
        inside_link
            .to_string()
            .contains("path component is a symbolic link"),
        "{inside_link}"
    );
    let artifact_link = policy::secure::read_local_artifact_bytes(
        &pinned,
        std::path::Path::new("artifact.parquet"),
        16,
    )
    .expect_err("a symlinked artifact is refused");
    assert!(
        artifact_link
            .to_string()
            .contains("artifact path must not be a symbolic link inside --provider-root"),
        "{artifact_link}"
    );
}

#[cfg(unix)]
#[test]
fn a_missing_source_artifact_names_its_path() {
    let root = TestDirectory::new();
    std::fs::create_dir(root.0.join("sub")).expect("create nested directory");
    assert!(root.0.join("sub").is_dir());
    let pinned = policy::secure::open_root(&root.0).expect("pin root");

    for relative in ["missing.parquet", "sub/missing.parquet"] {
        let error = policy::secure::read_local_artifact_bytes(
            &pinned,
            std::path::Path::new(relative),
            16,
        )
        .expect_err("a missing artifact is refused");
        let message = error.to_string();
        assert!(
            message.contains(&format!(
                "artifact '{relative}' does not exist inside the provider root"
            )),
            "{message}"
        );
    }
}

#[cfg(unix)]
#[test]
fn bounded_source_rejects_oversized_file_and_uses_effective_request_limit() {
    let root = TestDirectory::new();
    std::fs::write(root.0.join("artifact.parquet"), b"12345").expect("write artifact");
    let pinned = policy::secure::open_root(&root.0).expect("pin root");
    assert!(
        policy::secure::read_local_artifact_bytes(
            &pinned,
            std::path::Path::new("artifact.parquet"),
            4,
        )
        .is_err()
    );

    let mut limits = test_limits();
    limits.max_payload_bytes = 4;
    let params = [
        (
            LOCAL_FILE_PATH_PARAM.to_string(),
            AbiValue::String("artifact.parquet".into()),
        ),
        (
            LOCAL_FILE_FORMAT_PARAM.to_string(),
            AbiValue::String("parquet".into()),
        ),
    ]
    .into_iter()
    .collect();
    let request = SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
        params,
        limits,
        allowed_capabilities: local_file_capabilities(),
    };
    assert!(
        LocalFileIoProvider::new(&root.0, test_limits(), local_file_capabilities())
            .source(&request)
            .is_err()
    );
    assert_eq!(
        policy::secure::read_local_artifact_bytes(
            &pinned,
            std::path::Path::new("artifact.parquet"),
            5,
        )
        .expect("exact limit accepted"),
        b"12345",
    );
}

#[cfg(unix)]
#[test]
fn sink_refuses_an_existing_artifact_with_a_policy_message() {
    // The hard link that publishes an artifact cannot replace a target, so an existing file used
    // to surface as a bare `File exists (os error 17)`.
    let root = TestDirectory::new();
    let artifact = root.0.join("existing.parquet");
    std::fs::write(&artifact, "existing").expect("seed existing artifact");
    let provider = LocalFileIoProvider::new(&root.0, test_limits(), local_file_capabilities());

    let error = provider
        .sink(&sink_request("existing.parquet", b"payload"))
        .expect_err("an existing artifact must be refused");
    let message = error.to_string();

    assert!(
        message.contains("refuses an existing artifact; it publishes new files only"),
        "unexpected error: {message}"
    );
    assert_eq!(
        std::fs::read_to_string(&artifact).expect("existing artifact remains"),
        "existing"
    );
}

#[cfg(unix)]
#[test]
fn sink_rejects_symlink_escape_without_writing_outside_root() {
    let root = TestDirectory::new();
    let outside = TestDirectory::new();
    std::fs::write(outside.0.join("artifact.parquet"), b"outside").expect("write outside artifact");
    std::os::unix::fs::symlink(&outside.0, root.0.join("linked")).expect("link outside directory");
    std::os::unix::fs::symlink(
        outside.0.join("artifact.parquet"),
        root.0.join("target.parquet"),
    )
    .expect("link outside artifact");
    let pinned = policy::secure::open_root(&root.0).expect("pin root");

    assert!(
        policy::secure::write_local_artifact_bytes(
            &pinned,
            std::path::Path::new("linked/new.parquet"),
            b"new",
        )
        .is_err()
    );
    assert!(
        policy::secure::write_local_artifact_bytes(
            &pinned,
            std::path::Path::new("target.parquet"),
            b"new",
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read(outside.0.join("artifact.parquet")).unwrap(),
        b"outside"
    );
    assert!(!outside.0.join("new.parquet").exists());
    assert_no_staging_files(&root.0);
}
#[cfg(unix)]
#[test]
fn root_symlink_and_writable_directory_are_not_approved() {
    use std::os::unix::fs::PermissionsExt;
    let base = TestDirectory::new();
    let root = base.0.join("approved");
    std::fs::create_dir(&root).expect("create root");
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))
        .expect("secure approved root");
    let linked = base.0.join("linked");
    std::os::unix::fs::symlink(&root, &linked).expect("link root");
    let request = sink_request("artifact.parquet", b"contents");
    assert!(
        LocalFileIoProvider::new(&linked, test_limits(), local_file_capabilities())
            .sink(&request)
            .is_err()
    );

    let nested = root.join("writable");
    std::fs::create_dir(&nested).expect("create nested directory");
    std::fs::set_permissions(&nested, std::fs::Permissions::from_mode(0o777))
        .expect("make nested directory writable by others");
    let provider = LocalFileIoProvider::new(&root, test_limits(), local_file_capabilities());
    assert!(
        provider
            .sink(&sink_request("writable/artifact.parquet", b"contents"))
            .is_err()
    );
    assert!(!nested.join("artifact.parquet").exists());
}
