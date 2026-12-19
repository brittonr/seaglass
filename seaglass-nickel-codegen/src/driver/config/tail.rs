fn emit_network_and_event_loop_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("file_size").is_some());
    debug_assert!(data.get("event_loop").is_some());
    emit_platform_usize_constant(
        out,
        PlatformUsizeConstant {
            label: "MAX_FILE_SIZE_MB",
            section: &data["file_size"]["max_mb"],
            wasm_key: "wasm",
            native_key: "native",
        },
    );
    crate::codegen::engine::emit_int_pairs(
        &[
            ("DEFAULT_REQUEST_TIMEOUT", "request_timeout_secs"),
            ("DEFAULT_DOWNLOAD_TIMEOUT", "download_timeout_secs"),
            ("DEFAULT_UPLOAD_TIMEOUT", "upload_timeout_secs"),
        ],
        data,
        &["network"],
        out,
        "u64",
    );
    pushln!(out);
    pushln!(
        out,
        "pub const EVENT_LOOP_MAX_ITERATIONS: u32 = {};",
        i(&data["event_loop"], "max_iterations")
    );
    pushln!(
        out,
        "pub const EVENT_LOOP_RECV_TIMEOUT_MS: u64 = {};\n",
        i(&data["event_loop"], "recv_timeout_ms")
    );
}

fn emit_storage_env_version_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("storage_keys").is_some());
    debug_assert!(data.get("version").is_some());
    crate::codegen::engine::emit_str_pairs(
        &[
            ("STORAGE_KEY_PREFERENCES", "preferences"),
            ("STORAGE_KEY_RECENT_FILES", "recent_files"),
            ("STORAGE_KEY_THEME", "theme"),
            ("STORAGE_KEY_LAYOUT", "layout"),
            ("STORAGE_KEY_CACHE_METADATA", "cache_metadata"),
        ],
        data,
        &["storage_keys"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("ENV_SAMPLE_DATA", "sample_data"),
            ("ENV_DEBUG_MODE", "debug_mode"),
            ("ENV_CACHE_DIR", "cache_dir"),
            ("ENV_LOG_LEVEL", "log_level"),
        ],
        data,
        &["env_vars"],
        out,
    );
    pushln!(out);
    pushln!(
        out,
        "pub const MIN_SUPPORTED_VERSION: &str = \"{}\";",
        s(&data["version"], "min_supported")
    );
    pushln!(
        out,
        "pub const CURRENT_VERSION: &str = env!(\"CARGO_PKG_VERSION\");"
    );
    pushln!(
        out,
        "pub const VERSION_CHECK_URL: &str = \"{}\";\n",
        s(&data["version"], "check_url")
    );
    crate::codegen::engine::emit_str_pairs(
        &[
            ("DEFAULT_CACHE_DIR", "cache"),
            ("DEFAULT_LOG_DIR", "logs"),
            ("DEFAULT_BACKUP_DIR", "backups"),
        ],
        data,
        &["directories"],
        out,
    );
}

fn generate_config_constants(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("config_defaults.ncl"));
    let mut o = header("config_defaults.ncl");
    emit_platform_memory_constants(&mut o, &d);
    emit_cache_batch_error_pagination_constants(&mut o, &d);
    emit_history_performance_layout_constants(&mut o, &d);
    emit_zoom_animation_validation_constants(&mut o, &d);
    emit_network_and_event_loop_constants(&mut o, &d);
    emit_storage_env_version_constants(&mut o, &d);
    write_file(GeneratedFile {
        dir: out,
        name: "config_constants.rs",
        content: &o,
    });
}
