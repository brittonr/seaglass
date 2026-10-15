type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;
type NewTemplateFacts = seaglass_command_model::cli_plan::NewTemplateFacts;
type NewTemplatePlan = seaglass_command_model::cli_plan::NewTemplatePlan;
type TemplateKind = seaglass_config_nickel::templates::TemplateKind;

/// Handle the `new` subcommand: generate a pipeline template.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let plan = plan_from_matches(matches)?;
    execute_plan(&plan)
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
    seaglass_command_model::cli_plan::plan_new_template(facts).map_err(plan_error_to_cli)
}

/// Imperative shell: render, write, and present a planned template command.
fn execute_plan(plan: &NewTemplatePlan) -> Result<()> {
    debug_assert!(!plan.template_name.is_empty());
    debug_assert!(!plan.output_path.as_os_str().is_empty());

    let kind = planned_template_kind(plan)?;
    ensure_output_absent(&plan.output_path)?;
    let content = seaglass_config_nickel::templates::generate_template(kind);
    write_template(&plan.output_path, content)?;
    print_created(&plan.output_path, kind);
    Ok(())
}

fn available_template_names() -> Vec<String> {
    seaglass_config_nickel::templates::list_templates()
        .iter()
        .map(|template| template.name.to_string())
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
    if output_path.exists() {
        return Err(Error::PipelineConfig {
            reason: format!(
                "File '{}' already exists. Choose a different output path.",
                output_path.display()
            ),
        });
    }
    Ok(())
}

fn write_template(output_path: &std::path::Path, content: &str) -> Result<()> {
    std::fs::write(output_path, content).map_err(|error| Error::PipelineConfig {
        reason: format!(
            "Failed to write template to '{}': {error}",
            output_path.display()
        ),
    })
}

fn print_created(output_path: &std::path::Path, kind: TemplateKind) {
    let label = template_label(kind);
    println!("Created {} ({label} template)", output_path.display());
}

fn template_label(kind: TemplateKind) -> &'static str {
    match kind {
        TemplateKind::Basic => "basic",
        TemplateKind::Composed => "composed",
        TemplateKind::Parameterized => "parameterized",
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
            Error::PipelineConfig { reason } => {
                assert!(reason.contains("already exists"));
                assert!(reason.contains(EXISTING_OUTPUT_PATH));
            }
            other => panic!("expected pipeline config error, got {other:?}"),
        }
    }

    #[test]
    fn template_label_names_each_supported_kind() {
        assert_eq!(template_label(TemplateKind::Basic), "basic");
        assert_eq!(template_label(TemplateKind::Composed), "composed");
        assert_eq!(template_label(TemplateKind::Parameterized), "parameterized");
    }
}
