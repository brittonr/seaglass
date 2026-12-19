// ── contract validation ──────────────────────────────────────────────────────

const MAX_PROJECT_ROOT_SEARCH_STEPS: u32 = 32;
const CSS_VARS_MODULE_MARKER: &str = "pub mod css_vars";

const CONFIG_CONTRACT_MAP: &[(&str, &str, &str)] = &[
    ("colors.ncl", "colors_config.ncl", "ColorsConfig"),
    ("spacing.ncl", "spacing_config.ncl", "SpacingConfig"),
    (
        "dimensions.ncl",
        "dimensions_config.ncl",
        "DimensionsConfig",
    ),
    (
        "config_defaults.ncl",
        "config_defaults_config.ncl",
        "ConfigDefaultsConfig",
    ),
    (
        "regex_patterns.ncl",
        "regex_patterns_config.ncl",
        "RegexPatternsConfig",
    ),
    (
        "error_messages.ncl",
        "error_messages_config.ncl",
        "ErrorMessagesConfig",
    ),
    (
        "ui_constants.ncl",
        "ui_constants_config.ncl",
        "UiConstantsConfig",
    ),
    (
        "data_constants.ncl",
        "data_constants_config.ncl",
        "DataConstantsConfig",
    ),
    ("keybindings.ncl", "keybindings.ncl", "KeyBindings"),
    ("theme.ncl", "theme.ncl", "ThemeConfig"),
    ("palette.ncl", "palette_config.ncl", "PaletteConfig"),
    (
        "sample_validations.ncl",
        "sample_validations_config.ncl",
        "SampleValidationsConfig",
    ),
];

fn validate_all_configs(cfg_dir: &std::path::Path, contracts_dir: &std::path::Path) {
    debug_assert!(cfg_dir.is_dir());
    debug_assert!(contracts_dir.is_dir());
    debug_assert!(!CONFIG_CONTRACT_MAP.is_empty());
    println!("Validating configs against contracts...");
    let mut failures = Vec::with_capacity(CONFIG_CONTRACT_MAP.len());
    for (config_file, contract_file, type_name) in CONFIG_CONTRACT_MAP {
        let config_path = cfg_dir.join(config_file);
        let contract_path = contracts_dir.join(contract_file);
        if !config_path.exists() {
            failures.push(format!("  {config_file}: config file not found"));
            continue;
        }
        if !contract_path.exists() {
            failures.push(format!(
                "  {config_file}: contract {contract_file} not found"
            ));
            continue;
        }
        match eval_with_contract(&config_path, &contract_path, type_name) {
            Ok(_) => println!("  ✓ {config_file}"),
            Err(msg) => {
                eprintln!("  ✗ {config_file}");
                failures.push(format!(
                    "  {config_file} violates {contract_file}:\n    {msg}"
                ));
            }
        }
    }
    if !failures.is_empty() {
        eprintln!("\nContract validation failed:");
        for f in &failures {
            eprintln!("{f}");
        }
        std::process::exit(1);
    }
    println!(
        "All {} configs pass contract validation.\n",
        CONFIG_CONTRACT_MAP.len()
    );
}

fn contract_import_paths(
    config_path: &std::path::Path,
    contract_path: &std::path::Path,
) -> Vec<std::ffi::OsString> {
    const MAX_CONTRACT_IMPORT_PATHS: usize = 2;
    let mut import_paths = Vec::with_capacity(MAX_CONTRACT_IMPORT_PATHS);
    for path in [config_path, contract_path] {
        if let Some(parent) = path.parent() {
            let parent = parent.as_os_str().to_owned();
            if !import_paths.contains(&parent) {
                import_paths.push(parent);
            }
        }
    }
    import_paths
}

fn eval_with_contract(
    config_path: &std::path::Path,
    contract_path: &std::path::Path,
    type_name: &str,
) -> Result<serde_json::Value, String> {
    debug_assert!(config_path.is_file());
    debug_assert!(contract_path.is_file());
    debug_assert!(!type_name.is_empty());
    let source = std::fs::read_to_string(config_path)
        .map_err(|e| format!("read {}: {e}", config_path.display()))?;
    let contract = std::fs::read_to_string(contract_path)
        .map_err(|e| format!("read {}: {e}", contract_path.display()))?;
    let wrapped = format!("let __sg_c__ = {contract} in\n({source}) | __sg_c__.{type_name}");
    let import_paths = contract_import_paths(config_path, contract_path);
    let mut ctx = nickel_lang::Context::new().with_added_import_paths(import_paths);
    let expr = ctx.eval_deep_for_export(&wrapped).map_err(|error| {
        let mut buf = Vec::new();
        match error.format(&mut buf, nickel_lang::ErrorFormat::Text) {
            Ok(()) => String::from_utf8_lossy(&buf).to_string(),
            Err(format_error) => format!("render Nickel error: {format_error}"),
        }
    })?;
    expr.to_serde::<serde_json::Value>()
        .map_err(|e| format!("serialization: {e}"))
}
