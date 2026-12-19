type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type NewTemplateFacts = seaglass_command_model::cli_plan::NewTemplateFacts;
type NewTemplatePlan = seaglass_command_model::cli_plan::NewTemplatePlan;
type TemplateKind = seaglass_config_nickel::templates::TemplateKind;

/// Handle the `new` subcommand: generate a pipeline template.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let plan = plan_from_matches(matches)?;
    execute_plan(&plan, matches.get_flag("json"))
}

/// Functional core adapter: convert parsed CLI facts into a deterministic command plan.
fn plan_from_matches(matches: &clap::ArgMatches) -> Result<NewTemplatePlan> {
    let facts = NewTemplateFacts {
        requested_template: matches.get_one::<String>("template").cloned(),
        requested_output_path: matches
            .get_one::<String>("output")
            .map(std::path::PathBuf::from),
        available_templates: available_template_names(),
    };
    let plan =
        seaglass_command_model::cli_plan::plan_new_template(facts).map_err(plan_error_to_cli)?;
    // `new --output ''` used to trip a debug assertion (exit 101) in `validate_output_format`.
    if plan.output_path.as_os_str().is_empty() {
        return Err(Error::InvalidArguments {
            message: "--output must not be empty".to_string(),
        });
    }
    validate_output_format(&plan.output_path)?;
    Ok(plan)
}

fn validate_output_format(output_path: &std::path::Path) -> Result<()> {
    use seaglass_pipeline_io::pipeline_format::PipelineFormat;

    debug_assert_ne!(output_path.as_os_str(), "");
    // The generated document is Nickel, and the loader dispatches by extension, so any
    // other name (including none) would produce a file `seaglass-cli -p` cannot read.
    match output_path.to_str().and_then(PipelineFormat::from_extension) {
        Some(PipelineFormat::Nickel) => Ok(()),
        Some(format) => Err(Error::InvalidArguments {
            message: format!(
                "'{}' selects {}, but 'new' generates Nickel templates. Choose a .ncl output; use 'convert' for other pipeline formats.",
                output_path.display(),
                format.display_name()
            ),
        }),
        None => Err(Error::InvalidArguments {
            message: format!(
                "'{}' does not name a .ncl file, and 'new' generates Nickel templates; name the file with .ncl or use 'convert' for another format.",
                output_path.display()
            ),
        }),
    }
}

/// Imperative shell: render, write, and present a planned template command.
fn execute_plan(plan: &NewTemplatePlan, json: bool) -> Result<()> {
    debug_assert_ne!(plan.template_name, "");
    debug_assert_ne!(plan.output_path.as_os_str(), "");

    let kind = planned_template_kind(plan)?;
    ensure_output_absent(&plan.output_path)?;
    let content = seaglass_config_nickel::templates::generate_template(kind);
    write_template(&plan.output_path, content)?;
    if json {
        println!("{}", created_json(plan)?);
    } else {
        print_created(&plan.output_path, kind);
    }
    Ok(())
}

fn available_template_names() -> Vec<String> {
    // The help text, the "Created ... (basic template)" confirmation, and the parser all use
    // lowercase names; listing the catalog's display names here made the error suggest
    // `Basic`/`Composed` for a flag the help documents in lowercase.
    seaglass_config_nickel::templates::list_templates()
        .iter()
        .map(|template| template.name.to_ascii_lowercase())
        .collect()
}

fn plan_error_to_cli(error: seaglass_command_model::cli_plan::CommandPlanError) -> Error {
    Error::InvalidArguments {
        message: error.to_string(),
    }
}

fn planned_template_kind(plan: &NewTemplatePlan) -> Result<TemplateKind> {
    seaglass_config_nickel::templates::parse_template_name(&plan.template_name).ok_or_else(|| {
        Error::PipelineConfig {
            reason: format!(
                "Planned template '{}' is no longer registered",
                plan.template_name
            ),
        }
    })
}

fn ensure_output_absent(output_path: &std::path::Path) -> Result<()> {
    debug_assert_ne!(output_path.as_os_str(), "");
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() && parent.exists() && !parent.is_dir() {
            return Err(Error::InvalidArguments {
                message: format!(
                    "Output parent is not a directory: '{}'",
                    output_path.display()
                ),
            });
        }
    }
    if output_path.is_dir() {
        return Err(Error::InvalidArguments {
            message: format!(
                "Output file '{}' must name a file, not a directory",
                output_path.display()
            ),
        });
    }
    if output_path.exists() {
        return Err(Error::OutputExists {
            path: output_path.to_path_buf(),
        });
    }
    debug_assert!(!output_path.exists());
    Ok(())
}

fn write_template(output_path: &std::path::Path, content: &str) -> Result<()> {
    // Stage complete bytes and atomically refuse replacement, including paths
    // created after the advisory existence check above.
    crate::cli::shell::publication::publish(
        output_path,
        content.as_bytes(),
        seaglass_platform::output_publication::OutputPublicationClass::NewUserExport,
    )
    .map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::OutputExists {
                path: output_path.to_path_buf(),
            }
        } else {
            Error::output_write(output_path.to_path_buf(), error)
        }
    })
}

fn created_json(plan: &NewTemplatePlan) -> Result<String> {
    Ok(serde_json::to_string_pretty(&serde_json::json!({
        "template": plan.template_name,
        "output": plan.output_path.display().to_string(),
    }))?)
}

fn print_created(output_path: &std::path::Path, kind: TemplateKind) {
    let label = template_label(kind);
    let shown = output_path.display().to_string();
    let path = crate::cli::results::console::escape_control_chars(&shown);
    println!("Created {path} ({label} template)");
    // The template names an input it does not create; say what it expects and how to run it.
    println!("\nNext steps:");
    println!(
        "  1. Put your data in {TEMPLATE_INPUT_FILE} (relative paths resolve from the directory you run in): \
         a CSV file with a header row and the columns {}",
        template_columns(kind).join(", ")
    );
    println!("  2. seaglass-cli validate -p {path}");
    println!("  3. seaglass-cli -p {path}   (writes {TEMPLATE_OUTPUT_FILE})");
}

/// The input and output files every template's `io` names.
const TEMPLATE_INPUT_FILE: &str = "input.csv";
const TEMPLATE_OUTPUT_FILE: &str = "output.csv";

/// The input columns a template's steps read.
fn template_columns(kind: TemplateKind) -> &'static [&'static str] {
    match kind {
        TemplateKind::Basic => &["name"],
        TemplateKind::Composed => &["name", "address"],
        TemplateKind::Parameterized => &["name", "email", "address"],
    }
}

fn template_label(kind: TemplateKind) -> &'static str {
    match kind {
        TemplateKind::Basic => "basic",
        TemplateKind::Composed => "composed",
        TemplateKind::Parameterized => "parameterized",
    }
}

#[cfg(test)]
mod next_steps_tests {
    use super::*;

    #[test]
    fn next_steps_name_what_each_template_reads_and_writes() {
        for kind in [
            TemplateKind::Basic,
            TemplateKind::Composed,
            TemplateKind::Parameterized,
        ] {
            let content = seaglass_config_nickel::templates::generate_template(kind);
            assert!(
                content.contains(TEMPLATE_INPUT_FILE) && content.contains(TEMPLATE_OUTPUT_FILE),
                "{content}"
            );
            for column in template_columns(kind) {
                assert!(
                    content.contains(&format!("\"{column}\"")),
                    "{column} missing from {content}"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUSTOM_OUTPUT_PATH: &str = "custom.ncl";
    const COMPOSED_TEMPLATE_NAME: &str = "composed";
    const UNKNOWN_TEMPLATE_NAME: &str = "unknown";
    const EXISTING_OUTPUT_PATH: &str = "existing.ncl";

    fn new_subcommand_matches(args: &[&str]) -> clap::ArgMatches {
        let matches = crate::cli::app::create_cli_app()
            .try_get_matches_from(args)
            .expect("test CLI args should parse");
        matches
            .subcommand_matches("new")
            .expect("new subcommand should be present")
            .clone()
    }

    #[test]
    fn plan_from_matches_uses_default_template_and_output() {
        let matches = new_subcommand_matches(&["seaglass-cli", "new"]);

        let plan = plan_from_matches(&matches).expect("default new command plan is valid");

        assert_eq!(
            plan.template_name,
            seaglass_command_model::cli_plan::DEFAULT_NEW_TEMPLATE_NAME
        );
        assert_eq!(
            plan.output_path,
            std::path::PathBuf::from(
                seaglass_command_model::cli_plan::DEFAULT_NEW_TEMPLATE_OUTPUT_PATH,
            )
        );
    }

    #[test]
    fn plan_from_matches_uses_requested_template_and_output() {
        let matches = new_subcommand_matches(&[
            "seaglass-cli",
            "new",
            "--template",
            COMPOSED_TEMPLATE_NAME,
            "--output",
            CUSTOM_OUTPUT_PATH,
        ]);

        let plan = plan_from_matches(&matches).expect("requested new command plan is valid");

        assert_eq!(plan.template_name, COMPOSED_TEMPLATE_NAME);
        assert_eq!(
            plan.output_path,
            std::path::PathBuf::from(CUSTOM_OUTPUT_PATH)
        );
    }

    #[test]
    fn plan_from_matches_rejects_unknown_template() {
        let matches =
            new_subcommand_matches(&["seaglass-cli", "new", "--template", UNKNOWN_TEMPLATE_NAME]);

        let error = plan_from_matches(&matches).expect_err("unknown template is invalid");

        match error {
            Error::InvalidArguments { message } => {
                assert!(message.contains(UNKNOWN_TEMPLATE_NAME));
                assert!(message.contains("Available templates"));
            }
            other => panic!("expected invalid arguments, got {other:?}"),
        }
    }

    #[test]
    fn ensure_output_absent_rejects_existing_path() {
        let temp_dir = tempfile::tempdir().expect("create temporary directory");
        let existing_path = temp_dir.path().join(EXISTING_OUTPUT_PATH);
        std::fs::write(&existing_path, "already here").expect("seed existing template path");

        let error = ensure_output_absent(&existing_path).expect_err("existing files are rejected");

        match error {
            Error::OutputExists { path } => {
                assert_eq!(path, existing_path);
                let message = format!("Output file '{}' already exists", path.display());
                assert!(message.contains("already exists"));
                assert!(message.contains(EXISTING_OUTPUT_PATH));
            }
            other => panic!("expected output-exists error, got {other:?}"),
        }
    }

    #[test]
    fn template_label_names_each_supported_kind() {
        assert_eq!(template_label(TemplateKind::Basic), "basic");
        assert_eq!(template_label(TemplateKind::Composed), "composed");
        assert_eq!(template_label(TemplateKind::Parameterized), "parameterized");
    }

    #[test]
    fn json_summary_names_template_and_output() {
        let plan = super::NewTemplatePlan {
            template_name: "basic".to_string(),
            output_path: std::path::PathBuf::from("pipeline.ncl"),
        };
        let value = super::created_json(&plan).expect("serialize new summary");
        let parsed: serde_json::Value = serde_json::from_str(&value).expect("valid JSON");
        assert_eq!(parsed["template"], "basic");
        assert_eq!(parsed["output"], "pipeline.ncl");
    }
}
