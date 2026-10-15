// Generates contract-validated Nickel constants and web theme artifacts.

macro_rules! pushln {
    ($output:expr $(,)?) => {{
        $output.push('\n');
    }};
    ($output:expr, $($arg:tt)*) => {{
        $output.push_str(&format!($($arg)*));
        $output.push('\n');
    }};
}

trait CssModuleOutput: crate::codegen::engine::CodegenOutput {
    fn indent_after_marker(&mut self, marker: &str) -> Result<(), String>;
}

impl CssModuleOutput for String {
    #[cfg_attr(
        dylint,
        allow(tigerstyle::missing_const_fn, reason = "runtime CSS mutation")
    )]
    fn indent_after_marker(&mut self, marker: &str) -> Result<(), String> {
        let css_start = match self.rfind(marker) {
            Some(index) => index,
            None => {
                return Err("missing css_vars module marker in generated colors output".to_string());
            }
        };
        let rest = self[css_start..].replace("\npub const ", "\n    pub const ");
        self.truncate(css_start);
        self.push_str(&rest);
        Ok(())
    }
}

const RUST_CONSTANT_OUTPUT_COUNT: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputTargetFamily {
    ContractValidation,
    RustConstants,
    ModuleIndex,
    ThemeNickel,
    CssVariables,
}

impl OutputTargetFamily {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new target family needs a label"
        )
    )]
    const fn label(self) -> &'static str {
        match self {
            Self::ContractValidation => "contract validation",
            Self::RustConstants => "Rust constants",
            Self::ModuleIndex => "module index",
            Self::ThemeNickel => "theme Nickel",
            Self::CssVariables => "CSS variables",
        }
    }
}

const REQUIRED_OUTPUT_TARGET_FAMILIES: &[OutputTargetFamily] = &[
    OutputTargetFamily::ContractValidation,
    OutputTargetFamily::RustConstants,
    OutputTargetFamily::ModuleIndex,
    OutputTargetFamily::ThemeNickel,
    OutputTargetFamily::CssVariables,
];

struct OutputTargetPlanRequest<'a> {
    config_dir: &'a std::path::Path,
    contracts_dir: &'a std::path::Path,
    rust_output_dir: &'a std::path::Path,
    theme_output: &'a std::path::Path,
    css_output: &'a std::path::Path,
}

struct CodegenOutputTarget<'a> {
    family: OutputTargetFamily,
    input_path: &'a std::path::Path,
    output_path: Option<&'a std::path::Path>,
    owner: &'static str,
    compatibility: &'static str,
}

struct CodegenOutputPlan<'a> {
    config_dir: &'a std::path::Path,
    contracts_dir: &'a std::path::Path,
    targets: Vec<CodegenOutputTarget<'a>>,
}

impl<'a> CodegenOutputPlan<'a> {
    #[cfg_attr(
        dylint,
        allow(tigerstyle::missing_const_fn, reason = "runtime target lookup")
    )]
    fn target_for(&self, family: OutputTargetFamily) -> Option<&CodegenOutputTarget<'a>> {
        self.targets.iter().find(|target| target.family == family)
    }

    #[cfg_attr(
        dylint,
        allow(tigerstyle::missing_const_fn, reason = "owned missing-target error")
    )]
    fn output_path_for(&self, family: OutputTargetFamily) -> Result<&'a std::path::Path, String> {
        match self.target_for(family) {
            Some(target) => match target.output_path {
                Some(path) => Ok(path),
                None => Err(format!("{} target has no output path", family.label())),
            },
            None => Err(format!("{} target is missing", family.label())),
        }
    }
}

fn ensure_plan_path(label: &str, path: &std::path::Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err(format!("{label} path is empty"));
    }
    Ok(())
}

fn validate_output_target_plan(plan: &CodegenOutputPlan<'_>) -> Result<(), String> {
    debug_assert!(!REQUIRED_OUTPUT_TARGET_FAMILIES.is_empty());
    debug_assert!(plan.targets.len() >= REQUIRED_OUTPUT_TARGET_FAMILIES.len());
    ensure_plan_path("config directory", plan.config_dir)?;
    ensure_plan_path("contracts directory", plan.contracts_dir)?;

    for required_family in REQUIRED_OUTPUT_TARGET_FAMILIES {
        if plan.target_for(*required_family).is_none() {
            return Err(format!("{} target is missing", required_family.label()));
        }
    }

    for target in &plan.targets {
        ensure_plan_path(
            &format!("{} input", target.family.label()),
            target.input_path,
        )?;
        if let Some(output_path) = target.output_path {
            ensure_plan_path(&format!("{} output", target.family.label()), output_path)?;
        }
        if target.owner.is_empty() {
            return Err(format!("{} target owner is empty", target.family.label()));
        }
        if target.compatibility.is_empty() {
            return Err(format!(
                "{} target compatibility path is empty",
                target.family.label()
            ));
        }
    }

    Ok(())
}

fn build_output_target_plan(
    request: OutputTargetPlanRequest<'_>,
) -> Result<CodegenOutputPlan<'_>, String> {
    let plan = CodegenOutputPlan {
        config_dir: request.config_dir,
        contracts_dir: request.contracts_dir,
        targets: vec![
            CodegenOutputTarget {
                family: OutputTargetFamily::ContractValidation,
                input_path: request.config_dir,
                output_path: None,
                owner: "seaglass-config-nickel contract validation",
                compatibility: "default command validates every configured contract before outputs",
            },
            CodegenOutputTarget {
                family: OutputTargetFamily::RustConstants,
                input_path: request.config_dir,
                output_path: Some(request.rust_output_dir),
                owner: "seaglass-constants generated Rust constants",
                compatibility: "default command writes all generated Rust constant modules together",
            },
            CodegenOutputTarget {
                family: OutputTargetFamily::ModuleIndex,
                input_path: request.config_dir,
                output_path: Some(request.rust_output_dir),
                owner: "seaglass-constants generated module index",
                compatibility: "default command writes mod.rs with generated Rust constants",
            },
            CodegenOutputTarget {
                family: OutputTargetFamily::ThemeNickel,
                input_path: request.config_dir,
                output_path: Some(request.theme_output),
                owner: "seaglass-web generated theme Nickel",
                compatibility: "default command still writes web theme output after Rust constants",
            },
            CodegenOutputTarget {
                family: OutputTargetFamily::CssVariables,
                input_path: request.config_dir,
                output_path: Some(request.css_output),
                owner: "seaglass-web generated CSS variables",
                compatibility: "default command still writes CSS variables after theme Nickel",
            },
        ],
    };
    debug_assert_eq!(plan.targets.len(), REQUIRED_OUTPUT_TARGET_FAMILIES.len());
    debug_assert!(
        plan.target_for(OutputTargetFamily::ContractValidation)
            .is_some()
    );
    validate_output_target_plan(&plan)?;
    Ok(plan)
}

#[cfg_attr(
    dylint,
    allow(tigerstyle::missing_const_fn, reason = "runtime codegen exit")
)]
fn target_output_path_or_exit<'a>(
    plan: &CodegenOutputPlan<'a>,
    family: OutputTargetFamily,
) -> &'a std::path::Path {
    match plan.output_path_for(family) {
        Ok(path) => path,
        Err(error) => exit_with_error(error),
    }
}

pub fn run_from_env() {
    let current_directory = match super::shell::current_directory() {
        Ok(path) => path,
        Err(error) => exit_with_error(format!("read cwd: {error}")),
    };
    let root = find_project_root(current_directory);
    debug_assert!(root.is_dir());
    debug_assert!(root.join("seaglass-config-nickel").is_dir());
    let cfg = super::shell::environment_path_or(
        "SEAGLASS_CODEGEN_CONFIG_DIR",
        &root.join("seaglass-config-nickel/src/configs"),
    );
    let contracts = super::shell::environment_path_or(
        "SEAGLASS_CODEGEN_CONTRACTS_DIR",
        &root.join("seaglass-config-nickel/src/contracts"),
    );
    let out = super::shell::environment_path_or(
        "SEAGLASS_CODEGEN_OUTPUT_DIR",
        &root.join("seaglass-constants/src/generated"),
    );
    let theme_out = super::shell::environment_path_or(
        "SEAGLASS_CODEGEN_THEME_OUT",
        &root.join("seaglass-web/src/theme.ncl"),
    );
    let css_out = super::shell::environment_path_or(
        "SEAGLASS_CODEGEN_CSS_OUT",
        &root.join("seaglass-web/src/generated_vars.css"),
    );
    let plan = match build_output_target_plan(OutputTargetPlanRequest {
        config_dir: &cfg,
        contracts_dir: &contracts,
        rust_output_dir: &out,
        theme_output: &theme_out,
        css_output: &css_out,
    }) {
        Ok(plan) => plan,
        Err(error) => exit_with_error(error),
    };

    let rust_output_dir = target_output_path_or_exit(&plan, OutputTargetFamily::RustConstants);
    create_dir_all_or_exit(rust_output_dir, "create output dir");
    debug_assert!(plan.config_dir.is_dir());
    debug_assert!(plan.contracts_dir.is_dir());

    validate_all_configs(plan.config_dir, plan.contracts_dir);

    generate_colors(plan.config_dir, rust_output_dir);
    generate_spacing(plan.config_dir, rust_output_dir);
    generate_dimensions(plan.config_dir, rust_output_dir);
    generate_config_constants(plan.config_dir, rust_output_dir);
    generate_keybindings(plan.config_dir, rust_output_dir);
    generate_regex_patterns(plan.config_dir, rust_output_dir);
    generate_error_messages(plan.config_dir, rust_output_dir);
    generate_ui_constants(plan.config_dir, rust_output_dir);
    generate_data_constants(plan.config_dir, rust_output_dir);

    let module_index_dir = target_output_path_or_exit(&plan, OutputTargetFamily::ModuleIndex);
    generate_mod_rs(module_index_dir);

    let theme_output = target_output_path_or_exit(&plan, OutputTargetFamily::ThemeNickel);
    generate_theme(plan.config_dir, theme_output);

    let css_output = target_output_path_or_exit(&plan, OutputTargetFamily::CssVariables);
    generate_css_vars(plan.config_dir, css_output);

    println!(
        "Generated {RUST_CONSTANT_OUTPUT_COUNT} Rust files + mod.rs + theme.ncl + generated_vars.css"
    );
}
