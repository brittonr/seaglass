use seaglass_sample_data_provider::synthetic_data;

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const DEFAULT_ROWS: usize = 10;
const DEFAULT_SEED: u64 = 0;
const CSV_EXTENSION: &str = "csv";
const CSV_FORMAT_LABEL: &str = "csv";
const UNKNOWN_INPUT_LABEL: &str = "<unknown>";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Options {
    pipeline_path: Option<std::path::PathBuf>,
    schema_path: Option<std::path::PathBuf>,
    import_paths: Vec<std::path::PathBuf>,
    rows: usize,
    seed: u64,
    mode: synthetic_data::SyntheticGenerationMode,
    out_path: std::path::PathBuf,
    summary_path: Option<std::path::PathBuf>,
}

impl Options {
    fn input_identity(&self) -> String {
        self.schema_path
            .as_ref()
            .or(self.pipeline_path.as_ref())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| UNKNOWN_INPUT_LABEL.to_string())
    }
}

#[derive(Debug, serde::Serialize)]
struct Summary {
    dataset: String,
    input: String,
    seed: u64,
    rows: usize,
    mode: synthetic_data::SyntheticGenerationMode,
    output_format: String,
    columns: Vec<String>,
    warnings: Vec<synthetic_data::SyntheticGenerationWarning>,
    output: String,
}

pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let has_schema_path = options.schema_path.is_some();
    let has_pipeline_path = options.pipeline_path.is_some();
    assert_ne!(has_schema_path, has_pipeline_path);
    assert_eq!(
        usize::from(has_schema_path).saturating_add(usize::from(has_pipeline_path)),
        1
    );
    let (spec, inference_warnings) = load_spec(&options)?;
    let request = synthetic_data::SyntheticGenerationRequest {
        spec: spec.clone(),
        seed: options.seed,
        rows: options.rows,
        mode: options.mode,
    };
    let result = synthetic_data::generate_synthetic_dataset(request).map_err(
        |error| Error::InvalidArguments {
            message: error.to_string(),
        },
    )?;
    let bytes = synthetic_data::synthetic_dataset_to_csv(&spec, &result.rows)
        .map_err(|error| Error::OutputWrite {
            path: options.out_path.clone(),
            source: Box::new(std::io::Error::other(error.to_string())),
        })?;
    write_output(&options.out_path, &bytes)?;

    let mut warnings = inference_warnings;
    warnings.extend(result.summary.warnings.iter().cloned());
    let generation_summary = result.summary;
    let summary = Summary {
        dataset: generation_summary.dataset,
        input: options.input_identity(),
        seed: generation_summary.seed,
        rows: generation_summary.rows,
        mode: generation_summary.mode,
        output_format: CSV_FORMAT_LABEL.to_string(),
        columns: generation_summary.columns,
        warnings,
        output: options.out_path.display().to_string(),
    };
    write_summary(&options, &summary)?;
    println!(
        "[OK] Generated {} synthetic rows at {}",
        summary.rows,
        options.out_path.display()
    );
    Ok(())
}

fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let pipeline_path = matches
        .get_one::<String>("pipeline")
        .map(std::path::PathBuf::from);
    let schema_path = matches
        .get_one::<String>("schema")
        .map(std::path::PathBuf::from);
    if pipeline_path.is_some() == schema_path.is_some() {
        return Err(Error::InvalidArguments {
            message: "provide exactly one of --pipeline or --schema".to_string(),
        });
    }
    let has_pipeline_path = pipeline_path.is_some();
    let has_schema_path = schema_path.is_some();
    assert_ne!(has_pipeline_path, has_schema_path);
    assert_eq!(
        usize::from(has_pipeline_path).saturating_add(usize::from(has_schema_path)),
        1
    );
    let out_path = matches
        .get_one::<String>("out")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| Error::InvalidArguments {
            message: "missing required --out path".to_string(),
        })?;
    Ok(Options {
        pipeline_path,
        schema_path,
        import_paths: matches
            .get_many::<String>("lib-path")
            .map(|values| values.map(std::path::PathBuf::from).collect())
            .unwrap_or_default(),
        rows: parse_usize(matches, "rows", DEFAULT_ROWS)?,
        seed: parse_u64(matches, "seed", DEFAULT_SEED)?,
        mode: matches
            .get_one::<String>("mode")
            .map(String::as_str)
            .unwrap_or("valid")
            .parse()
            .map_err(
                |error: synthetic_data::SyntheticDataError| {
                    Error::InvalidArguments {
                        message: error.to_string(),
                    }
                },
            )?,
        out_path,
        summary_path: matches
            .get_one::<String>("summary-json")
            .map(std::path::PathBuf::from),
    })
}

fn load_spec(
    options: &Options,
) -> Result<(
    synthetic_data::SyntheticDatasetSpec,
    Vec<synthetic_data::SyntheticGenerationWarning>,
)> {
    let has_schema_path = options.schema_path.is_some();
    let has_pipeline_path = options.pipeline_path.is_some();
    assert_ne!(has_schema_path, has_pipeline_path);
    assert_eq!(
        usize::from(has_schema_path).saturating_add(usize::from(has_pipeline_path)),
        1
    );
    if let Some(schema_path) = &options.schema_path {
        let bytes = std::fs::read(schema_path).map_err(|error| Error::PipelineLoad {
            path: schema_path.clone(),
            source: Box::new(error),
        })?;
        let spec = serde_json::from_slice::<synthetic_data::SyntheticDatasetSpec>(&bytes)?;
        return Ok((spec, Vec::new()));
    }

    let Some(pipeline_path) = options.pipeline_path.as_ref() else {
        return Err(Error::InvalidArguments {
            message: "provide --pipeline when --schema is absent".to_string(),
        });
    };
    let pipeline =
        seaglass_pipeline_io::service::load_pipeline_file(pipeline_path, &options.import_paths)
            .map_err(|error| Error::PipelineConfig {
                reason: error.to_string(),
            })?;
    Ok(synthetic_data::infer_synthetic_dataset_spec_from_pipeline_adapter(
        &pipeline,
    ))
}

fn parse_usize(matches: &clap::ArgMatches, name: &str, default_value: usize) -> Result<usize> {
    matches
        .get_one::<String>(name)
        .map(|value| {
            value
                .parse::<usize>()
                .map_err(|error| Error::InvalidArguments {
                    message: format!("invalid --{name} value '{value}': {error}"),
                })
        })
        .unwrap_or(Ok(default_value))
}

fn parse_u64(matches: &clap::ArgMatches, name: &str, default_value: u64) -> Result<u64> {
    matches
        .get_one::<String>(name)
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|error| Error::InvalidArguments {
                    message: format!("invalid --{name} value '{value}': {error}"),
                })
        })
        .unwrap_or(Ok(default_value))
}

fn write_output(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    if path.extension().and_then(|extension| extension.to_str()) != Some(CSV_EXTENSION) {
        return Err(Error::InvalidArguments {
            message: "generate-data currently supports CSV output paths only".to_string(),
        });
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    crate::cli::shell::publication::publish(
        path,
        bytes,
        seaglass_platform::output_publication::OutputPublicationClass::UserExport,
    )
    .map_err(|error| Error::OutputWrite {
        path: path.to_path_buf(),
        source: Box::new(error),
    })
}

fn write_summary(options: &Options, summary: &Summary) -> Result<()> {
    let json = serde_json::to_vec_pretty(summary)?;
    if let Some(path) = &options.summary_path {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        crate::cli::shell::publication::publish(
            path,
            &json,
            seaglass_platform::output_publication::OutputPublicationClass::UserExport,
        )
        .map_err(|error| Error::OutputWrite {
            path: path.clone(),
            source: Box::new(error),
        })?;
    } else {
        println!("{}", String::from_utf8_lossy(&json));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
