// ── config_constants.rs ──────────────────────────────────────────────────────

struct PlatformUsizeConstant<'a> {
    label: &'a str,
    section: &'a serde_json::Value,
    wasm_key: &'a str,
    native_key: &'a str,
}

fn emit_platform_usize_constant(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    constant: PlatformUsizeConstant<'_>,
) {
    let wasm_literal =
        crate::codegen::engine::integer_literal(i(constant.section, constant.wasm_key));
    let native_literal =
        crate::codegen::engine::integer_literal(i(constant.section, constant.native_key));
    let label = constant.label;

    pushln!(out, "#[cfg(target_arch = \"wasm32\")]");
    pushln!(out, "pub const {label}: usize = {wasm_literal};");
    pushln!(out, "#[cfg(not(target_arch = \"wasm32\"))]");
    pushln!(out, "pub const {label}: usize = {native_literal};\n");
}

fn emit_platform_memory_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    for (label, section_name, wasm_key, native_key) in [
        ("MEMORY_BUDGET_MB", "budget_mb", "wasm", "native"),
        ("MEMORY_LIMIT_BYTES", "limit_bytes", "wasm", "native"),
    ] {
        emit_platform_usize_constant(
            out,
            PlatformUsizeConstant {
                label,
                section: &data["memory"][section_name],
                wasm_key,
                native_key,
            },
        );
    }
}

fn emit_cache_batch_error_pagination_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("cache").is_some());
    debug_assert!(data.get("batch").is_some());
    crate::codegen::engine::emit_int_pairs(
        &[
            ("MAX_CACHE_SIZE_BYTES", "max_size_bytes"),
            ("DEFAULT_CACHE_SIZE_MB", "default_size_mb"),
            ("CACHE_COMPRESSION_THRESHOLD", "compression_threshold"),
            ("CACHE_LRU_SIZE", "lru_size"),
        ],
        data,
        &["cache"],
        out,
        "usize",
    );
    pushln!(out);
    crate::codegen::engine::emit_int_pairs(
        &[
            ("DEFAULT_BATCH_SIZE", "default_size"),
            ("MAX_BATCH_SIZE", "max_size"),
            ("MIN_BATCH_SIZE", "min_size"),
        ],
        data,
        &["batch"],
        out,
        "usize",
    );
    pushln!(out);
    crate::codegen::engine::emit_int_pairs(
        &[
            ("DEFAULT_MAX_ERRORS", "default_max_errors"),
            ("DEFAULT_MAX_WARNINGS", "default_max_warnings"),
            ("ERROR_CONTEXT_LINES", "context_lines"),
        ],
        data,
        &["errors"],
        out,
        "usize",
    );
    pushln!(out);
    crate::codegen::engine::emit_int_pairs(
        &[
            ("DEFAULT_PAGE_SIZE", "default_page_size"),
            ("MAX_PAGE_SIZE", "max_page_size"),
            ("MIN_PAGE_SIZE", "min_page_size"),
        ],
        data,
        &["pagination"],
        out,
        "usize",
    );
    pushln!(out);
}

fn emit_history_performance_layout_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("history").is_some());
    debug_assert!(data.get("layout").is_some());
    crate::codegen::engine::emit_int_pairs(
        &[
            ("MAX_HISTORY_SIZE", "max_size"),
            ("MAX_UNDO_STACK_SIZE", "max_undo_stack"),
        ],
        data,
        &["history"],
        out,
        "usize",
    );
    pushln!(
        out,
        "pub const COMMAND_HISTORY_RETENTION_DAYS: u64 = {};\n",
        i(&data["history"], "retention_days")
    );
    pushln!(
        out,
        "pub const LARGE_DATASET_THRESHOLD: usize = {};",
        i(&data["performance"], "large_dataset_threshold")
    );
    pushln!(
        out,
        "pub const OPTIMIZATION_SUGGESTION_THRESHOLD: f64 = {};",
        crate::codegen::engine::ff(f(&data["performance"], "optimization_suggestion_threshold"))
    );
    pushln!(
        out,
        "pub const SLOW_OPERATION_THRESHOLD_MS: u64 = {};\n",
        i(&data["performance"], "slow_operation_threshold_ms")
    );
    for (const_name, key) in [
        ("DEFAULT_NODE_X", "default_node_x"),
        ("DEFAULT_NODE_Y", "default_node_y"),
        ("NODE_SPACING_X", "node_spacing_x"),
        ("NODE_SPACING_Y", "node_spacing_y"),
        ("NODE_WIDTH", "node_width"),
        ("NODE_HEIGHT", "node_height"),
        ("CONNECTION_STROKE_WIDTH", "connection_stroke_width"),
    ] {
        pushln!(
            out,
            "pub const {const_name}: f32 = {};",
            crate::codegen::engine::ff(f(&data["layout"], key))
        );
    }
    pushln!(out);
}

fn emit_zoom_animation_validation_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("zoom").is_some());
    debug_assert!(data.get("animation").is_some());
    let zoom = &data["zoom"];
    pushln!(
        out,
        "pub const MIN_ZOOM: f32 = {};",
        crate::codegen::engine::ff(f(zoom, "min"))
    );
    pushln!(
        out,
        "pub const MAX_ZOOM: f32 = {};",
        crate::codegen::engine::ff(f(zoom, "max"))
    );
    pushln!(
        out,
        "pub const DEFAULT_ZOOM: f32 = {};",
        crate::codegen::engine::ff(f(zoom, "default_zoom"))
    );
    pushln!(
        out,
        "pub const ZOOM_STEP: f32 = {};\n",
        crate::codegen::engine::ff(f(zoom, "step"))
    );
    crate::codegen::engine::emit_int_pairs(
        &[
            ("ANIMATION_DURATION_FAST", "fast_ms"),
            ("ANIMATION_DURATION_NORMAL", "normal_ms"),
            ("ANIMATION_DURATION_SLOW", "slow_ms"),
        ],
        data,
        &["animation"],
        out,
        "u32",
    );
    pushln!(out);
    crate::codegen::engine::emit_int_pairs(
        &[
            ("STATUS_SUCCESS_CLEAR_MS", "success_ms"),
            ("STATUS_ERROR_CLEAR_MS", "error_ms"),
            ("STATUS_WARNING_CLEAR_MS", "warning_ms"),
        ],
        data,
        &["status_timeout"],
        out,
        "u32",
    );
    pushln!(out);
    crate::codegen::engine::emit_int_pairs(
        &[
            ("MAX_VALIDATION_RULES_PER_NODE", "max_rules_per_node"),
            ("MAX_CONDITION_LENGTH", "max_condition_length"),
            ("MAX_REGEX_LENGTH", "max_regex_length"),
        ],
        data,
        &["validation_limits"],
        out,
        "usize",
    );
    pushln!(out);
}
