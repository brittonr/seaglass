type Result<T> = crate::cli::errors::Result<T>;

/// Functional core: build the shared runtime request from CLI arguments.
#[allow(dead_code)]
pub fn build_file_runtime_request(
    matches: &clap::ArgMatches,
    _options: seaglass_runtime::ExecutionOptions,
) -> Result<seaglass_runtime::FileRuntimeRequest> {
    Ok(
        crate::cli::shell::runtime::ExecutionRequest::from_matches(matches)?
            .into_file_runtime_request(),
    )
}

/// Functional core: applies CLI overrides to pipeline configuration.
#[cfg(test)]
fn apply_overrides(pipeline: &mut seaglass_types::pipeline::Pipeline, matches: &clap::ArgMatches) {
    apply_input_override(pipeline, matches);
    apply_output_override(pipeline, matches);
}

/// Functional core: apply input path override to pipeline.
#[cfg(test)]
fn apply_input_override(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    matches: &clap::ArgMatches,
) {
    if let Some(input_path) = matches.get_one::<String>("input") {
        if !pipeline.io.input_files.is_empty() {
            pipeline.io.input_files[0] = input_path.clone();
        } else {
            pipeline.io.input_files.push(input_path.clone());
        }
    }
}

/// Functional core: apply output path override to pipeline.
#[cfg(test)]
fn apply_output_override(
    pipeline: &mut seaglass_types::pipeline::Pipeline,
    matches: &clap::ArgMatches,
) {
    if let Some(output_path) = matches.get_one::<String>("output") {
        pipeline.io.output_file = Some(output_path.clone());
    }
}

/// Functional core: validates that required I/O configuration is present.
#[cfg(test)]
pub(crate) fn validate_io_configuration(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<()> {
    if pipeline.io.input_files.is_empty() {
        return Err(crate::cli::errors::Error::PipelineConfig {
            reason: "No input file specified in pipeline or arguments".to_string(),
        });
    }
    if pipeline.io.output_file.is_none() {
        return Err(crate::cli::errors::Error::PipelineConfig {
            reason: "No output file specified in pipeline or arguments".to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    const OLD_INPUT: &str = "old.csv";
    const NEW_INPUT: &str = "new.csv";
    const OLD_OUTPUT: &str = "old.csv";
    const NEW_OUTPUT: &str = "new_out.csv";
    const DEFAULT_OUTPUT: &str = "out.csv";
    const DEFAULT_PIPE: &str = "pipe.ncl";

    fn make_model(
        input_files: Vec<String>,
        output: Option<String>,
    ) -> seaglass_types::pipeline::Pipeline {
        let mut pipeline = seaglass_types::pipeline::Pipeline::default();
        pipeline.io.input_files = input_files;
        pipeline.io.output_file = output;
        pipeline
    }

    #[test]
    fn validate_io_no_input_files() {
        let pipeline = make_model(vec![], Some(DEFAULT_OUTPUT.into()));
        let err = super::validate_io_configuration(&pipeline).unwrap_err();
        assert!(matches!(
            err,
            crate::cli::errors::Error::PipelineConfig { .. }
        ));
        assert!(format!("{err}").contains("input"));
    }

    #[test]
    fn validate_io_no_output_file() {
        let pipeline = make_model(vec!["in.csv".into()], None);
        let err = super::validate_io_configuration(&pipeline).unwrap_err();
        assert!(matches!(
            err,
            crate::cli::errors::Error::PipelineConfig { .. }
        ));
        assert!(format!("{err}").contains("output"));
    }

    #[test]
    fn validate_io_valid() {
        let pipeline = make_model(vec!["in.csv".into()], Some(DEFAULT_OUTPUT.into()));
        assert!(super::validate_io_configuration(&pipeline).is_ok());
    }

    #[test]
    fn input_override_replaces_first() {
        let mut pipeline = make_model(vec![OLD_INPUT.into()], Some(DEFAULT_OUTPUT.into()));
        let app = crate::cli::app::create_cli_app();
        let matches = app.get_matches_from(vec![
            "cli",
            "-p",
            DEFAULT_PIPE,
            "-i",
            NEW_INPUT,
            "-o",
            DEFAULT_OUTPUT,
        ]);
        super::apply_overrides(&mut pipeline, &matches);
        assert_eq!(pipeline.io.input_files[0], NEW_INPUT);
    }

    #[test]
    fn input_override_pushes_when_empty() {
        let mut pipeline = make_model(vec![], Some(DEFAULT_OUTPUT.into()));
        let app = crate::cli::app::create_cli_app();
        let matches = app.get_matches_from(vec![
            "cli",
            "-p",
            DEFAULT_PIPE,
            "-i",
            NEW_INPUT,
            "-o",
            DEFAULT_OUTPUT,
        ]);
        super::apply_overrides(&mut pipeline, &matches);
        assert_eq!(pipeline.io.input_files, vec![NEW_INPUT.to_string()]);
    }

    #[test]
    fn output_override_replaces_value() {
        let mut pipeline = make_model(vec!["in.csv".into()], Some(OLD_OUTPUT.into()));
        let app = crate::cli::app::create_cli_app();
        let matches = app.get_matches_from(vec![
            "cli",
            "-p",
            DEFAULT_PIPE,
            "-i",
            "in.csv",
            "-o",
            NEW_OUTPUT,
        ]);
        super::apply_overrides(&mut pipeline, &matches);
        assert_eq!(pipeline.io.output_file, Some(NEW_OUTPUT.into()));
    }

    #[test]
    fn no_overrides_leave_model_unchanged() {
        let mut pipeline = make_model(vec!["in.csv".into()], Some(DEFAULT_OUTPUT.into()));
        let app = crate::cli::app::create_cli_app();
        let matches = app.get_matches_from(vec!["cli", "-p", DEFAULT_PIPE]);
        super::apply_overrides(&mut pipeline, &matches);
        assert_eq!(pipeline.io.input_files, vec!["in.csv".to_string()]);
        assert_eq!(pipeline.io.output_file, Some(DEFAULT_OUTPUT.into()));
    }
}
