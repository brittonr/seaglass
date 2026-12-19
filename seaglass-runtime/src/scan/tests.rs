fn write_json_descriptor(
    dir: &std::path::Path,
    filename: &str,
    executable: &std::path::Path,
    blake3_pin: Option<&str>,
) -> std::path::PathBuf {
    assert!(dir.is_dir());
    let path = dir.join(filename);
    let mut body = serde_json::json!({
        "schema_version": seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        "executable": executable.to_string_lossy(),
        "args": [],
        "timeout_ms": 5000,
        "max_response_bytes": 1048576,
        "max_rows": 1000,
        "max_payload_bytes": 1048576,
        "allowed_capabilities": ["source_read", "process_spawn"]
    });
    if let Some(pin) = blake3_pin {
        body["executable_blake3"] = serde_json::json!(pin);
    }
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&body).expect("serialize descriptor"),
    )
    .expect("write json descriptor");
    assert!(path.is_file());
    path
}

fn write_nickel_descriptor(
    dir: &std::path::Path,
    filename: &str,
    executable: &std::path::Path,
    blake3_pin: Option<&str>,
) -> std::path::PathBuf {
    assert!(dir.is_dir());
    let path = dir.join(filename);
    let pin_line = match blake3_pin {
        Some(pin) => format!("  executable_blake3 = \"{pin}\",\n"),
        None => String::new(),
    };
    let exe_str = executable.to_string_lossy().replace('\\', "\\\\");
    let content = format!(
        "{{\n  schema_version = \"{}\",\n  executable = \"{exe_str}\",\n  args = [],\n  timeout_ms = 5000,\n  max_response_bytes = 1048576,\n  max_rows = 1000,\n  max_payload_bytes = 1048576,\n  allowed_capabilities = [\"source_read\", \"process_spawn\"],\n{pin_line}}}\n",
        seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
    );
    std::fs::write(&path, content).expect("write ncl descriptor");
    assert!(path.is_file());
    path
}

#[test]
fn discovers_json_and_nickel_descriptors_and_classifies_attestation_states() {
    let root = tempfile::tempdir().expect("root tempdir");
    let bin_dir = root.path().join("bin");
    std::fs::create_dir_all(&bin_dir).expect("create bin dir");

    let good_bin = bin_dir.join("good-port");
    std::fs::write(&good_bin, b"good-provider-binary-v1").expect("write good bin");
    let good_hash = seaglass_registry_model::process_port_blake3_hex(b"good-provider-binary-v1");

    let drifted_bin = bin_dir.join("drifted-port");
    std::fs::write(&drifted_bin, b"drifted-provider-binary-v2").expect("write drifted bin");
    let stale_pin = "0".repeat(64);

    let unpinned_bin = bin_dir.join("unpinned-port");
    std::fs::write(&unpinned_bin, b"unpinned-provider-binary").expect("write unpinned bin");

    write_json_descriptor(
        root.path(),
        "alpha.process-port.json",
        &good_bin,
        Some(&good_hash),
    );
    let sub1 = root.path().join("level1");
    let sub2 = sub1.join("level2");
    std::fs::create_dir_all(&sub2).expect("create nested dirs");
    write_nickel_descriptor(
        &sub1,
        "beta.process-port.ncl",
        &drifted_bin,
        Some(&stale_pin),
    );
    write_json_descriptor(&sub2, "gamma.process-port.json", &unpinned_bin, None);
    write_json_descriptor(
        root.path(),
        "delta.process-port.json",
        &bin_dir.join("missing-port"),
        Some(&good_hash),
    );

    let entries = super::discover_authorized_process_ports(&[root.path().to_path_buf()])
        .expect("discover ports");
    assert_eq!(entries.len(), 4);
    let by_name: std::collections::BTreeMap<String, _> = entries
        .into_iter()
        .map(|entry| (entry.provider_names[0].clone(), entry))
        .collect();
    assert_eq!(
        by_name["alpha"].attestation_status,
        super::ProcessPortAttestationStatus::PinnedMatch
    );
    assert_eq!(
        by_name["beta"].attestation_status,
        super::ProcessPortAttestationStatus::PinnedDrift
    );
    assert_eq!(
        by_name["gamma"].attestation_status,
        super::ProcessPortAttestationStatus::Unpinned
    );
    assert_eq!(
        by_name["delta"].attestation_status,
        super::ProcessPortAttestationStatus::MissingBinary
    );
}

#[test]
fn discovery_enforces_depth_bound_and_ignores_non_descriptors() {
    let root = tempfile::tempdir().expect("root tempdir");
    let good_bin = root.path().join("good-port");
    std::fs::write(&good_bin, b"bin").expect("write bin");
    let hash = seaglass_registry_model::process_port_blake3_hex(b"bin");

    let sub3 = root.path().join("l1").join("l2").join("l3");
    std::fs::create_dir_all(&sub3).expect("create depth 3");
    write_json_descriptor(&sub3, "too-deep.process-port.json", &good_bin, Some(&hash));
    std::fs::write(root.path().join("ignored.json"), b"{}").expect("write ignored");

    let entries = super::discover_authorized_process_ports(&[root.path().to_path_buf()])
        .expect("discover bounded");
    assert_eq!(entries.len(), 0);
    assert_eq!(
        super::ProcessPortAttestationStatus::PinnedMatch.as_str(),
        "pinned_match"
    );
}

#[cfg(unix)]
#[test]
fn discovery_skips_symlinks_escaping_authorized_root() {
    let authorized = tempfile::tempdir().expect("authorized tempdir");
    let outside = tempfile::tempdir().expect("outside tempdir");
    let bin = outside.path().join("bin");
    std::fs::write(&bin, b"outside-bin").expect("write outside bin");
    let outside_desc =
        write_json_descriptor(outside.path(), "escape.process-port.json", &bin, None);

    let file_link = authorized.path().join("linked.process-port.json");
    let dir_link = authorized.path().join("escaped-dir");
    std::os::unix::fs::symlink(&outside_desc, &file_link).expect("create escaping file symlink");
    std::os::unix::fs::symlink(outside.path(), &dir_link).expect("create escaping dir symlink");
    assert!(file_link.exists());

    let entries = super::discover_authorized_process_ports(&[authorized.path().to_path_buf()])
        .expect("discover safely");
    assert_eq!(
        entries.len(),
        0,
        "escaping symlinks must never be discovered: {entries:?}"
    );
}

#[test]
fn inspect_single_file_and_empty_roots_succeed() {
    let empty = super::discover_authorized_process_ports(&[]).expect("empty roots");
    assert_eq!(empty.len(), 0);

    let dir = tempfile::tempdir().expect("dir");
    let bin = dir.path().join("tool");
    std::fs::write(&bin, b"abc").expect("write tool");
    let digest = seaglass_registry_model::process_port_blake3_hex(b"abc");
    let cfg = write_json_descriptor(dir.path(), "single.process-port.json", &bin, Some(&digest));
    let entry = super::inspect_process_port_config_file(&cfg).expect("inspect single");
    assert_eq!(
        entry.attestation_status,
        super::ProcessPortAttestationStatus::PinnedMatch
    );
    assert_eq!(entry.provider_names, vec!["single".to_string()]);
}
