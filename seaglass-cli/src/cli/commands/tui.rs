//! Instant zero-dependency terminal table explorer (`seaglass-cli tui`).

pub mod overlays;
pub mod render;
pub mod state;

use std::io::BufRead;

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

const DEFAULT_TUI_MAX_ROWS: usize = 500;

/// Parsed options for `seaglass-cli tui`.
#[derive(Debug, Clone)]
pub struct Options {
    pub input_path: std::path::PathBuf,
    pub filter_expr: Option<String>,
    pub max_rows: usize,
    pub snapshot: bool,
}

/// Extract validated options from `clap::ArgMatches`.
pub fn extract_options(matches: &clap::ArgMatches) -> Result<Options> {
    let input =
        matches
            .get_one::<String>("input")
            .cloned()
            .ok_or_else(|| Error::InvalidArguments {
                message: "input file path is required for tui".to_string(),
            })?;
    let max_rows = match matches.get_one::<String>("max-rows") {
        Some(raw) => {
            let parsed = raw.parse::<usize>().map_err(|_| Error::InvalidArguments {
                message: format!("invalid --max-rows value '{raw}': expected positive integer"),
            })?;
            if parsed == 0 {
                return Err(Error::InvalidArguments {
                    message: "--max-rows must be greater than zero".to_string(),
                });
            }
            parsed
        }
        None => DEFAULT_TUI_MAX_ROWS,
    };
    Ok(Options {
        input_path: std::path::PathBuf::from(input),
        filter_expr: matches.get_one::<String>("filter").cloned(),
        max_rows,
        snapshot: matches.get_flag("snapshot"),
    })
}

/// Imperative shell: handle `seaglass-cli tui`.
pub fn handle(matches: &clap::ArgMatches) -> Result<()> {
    let options = extract_options(matches)?;
    let mut explorer = load_explorer_state(&options)?;
    if options.snapshot {
        print!("{}", render::render_frame(&explorer, false));
        return Ok(());
    }
    run_interactive_loop(&mut explorer)
}

/// Load a CSV, Parquet, JSON/NDJSON, or Arrow IPC file into a pure `TuiExplorerState`.
pub fn load_explorer_state(options: &Options) -> Result<state::TuiExplorerState> {
    if !options.input_path.is_file() {
        return Err(Error::InputFileNotFound {
            path: options.input_path.clone(),
        });
    }
    let ext = options
        .input_path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();

    let (table, profiles, format_label) = match ext.as_str() {
        "csv" | "tsv" => load_csv_table(&options.input_path, options.max_rows)?,
        "parquet" | "pq" => load_parquet_table(&options.input_path, options.max_rows)?,
        "json" | "ndjson" | "jsonl" => load_json_table(&options.input_path, options.max_rows)?,
        "arrow" | "ipc" | "feather" => load_arrow_table(&options.input_path, options.max_rows)?,
        _ => {
            return Err(Error::UnsupportedInputFormat {
                path: options.input_path.clone(),
            });
        }
    };

    let source_label = options
        .input_path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| options.input_path.to_string_lossy().to_string());

    Ok(state::TuiExplorerState::new(
        source_label,
        format_label,
        table,
        profiles,
        options.filter_expr.clone(),
    ))
}

type LoadedTable = (
    seaglass_dataframe_display_adapter::TableData,
    Vec<seaglass_display_model::column_profile_logic::ColumnProfile>,
    String,
);

fn load_csv_table(path: &std::path::Path, max_rows: usize) -> Result<LoadedTable> {
    let text = std::fs::read_to_string(path).map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    let (df, _) = seaglass_data_io::csv::read_csv_with_auto_detection(&text).map_err(|err| {
        Error::InputDataRead {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::other(err.to_string())),
        }
    })?;
    extract_loaded_table(&df, max_rows, "csv")
}

fn load_parquet_table(path: &std::path::Path, max_rows: usize) -> Result<LoadedTable> {
    let bytes = std::fs::read(path).map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    let df = seaglass_data_io::parquet::read_parquet_bytes(
        &bytes,
        seaglass_data_io::parquet::ParquetReadOptions,
    )
    .map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(std::io::Error::other(err.to_string())),
    })?;
    extract_loaded_table(&df, max_rows, "parquet")
}

fn load_json_table(path: &std::path::Path, max_rows: usize) -> Result<LoadedTable> {
    let bytes = std::fs::read(path).map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    let df = seaglass_data_io::json::read_json_to_dataframe(&bytes).map_err(|err| {
        Error::InputDataRead {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::other(err.to_string())),
        }
    })?;
    extract_loaded_table(&df, max_rows, "json")
}

fn load_arrow_table(path: &std::path::Path, max_rows: usize) -> Result<LoadedTable> {
    let mut spec = seaglass_kernel::pipeline::PipelineSpec::new("1970-01-01T00:00:00Z".to_string());
    spec.io.input =
        seaglass_kernel::pipeline::InputEndpoint::Files(vec![path.to_string_lossy().to_string()]);
    spec.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Arrow;
    let node_id = seaglass_kernel::pipeline::NodeId::try_from("inspect").map_err(|err| {
        Error::ExecutionFailure {
            stage: crate::cli::errors::FailedStage::Execution,
            reason: err.to_string(),
        }
    })?;
    spec.pipeline
        .push(seaglass_kernel::pipeline::NodeSpec::new(node_id, "Inspect"));
    let mut exec_options = seaglass_runtime::ExecutionOptions::new();
    exec_options.dry_run = true;
    let result = seaglass_runtime::execute_spec_with_optional_input(spec, None, exec_options)
        .map_err(|err| Error::InputDataRead {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::other(err.to_string())),
        })?;
    let df = seaglass_runtime::adapter_owner::runtime_table_to_dataframe(result.output).map_err(
        |err| Error::InputDataRead {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::other(err.to_string())),
        },
    )?;
    extract_loaded_table(&df, max_rows, "arrow")
}

fn extract_loaded_table(
    df: &seaglass_data_io::TabularDataFrame,
    max_rows: usize,
    format_label: &str,
) -> Result<LoadedTable> {
    let table =
        seaglass_dataframe_display_adapter::DataFrameDisplayService::extract_table_data_cached(
            df, 0, max_rows,
        );
    let profiles =
        seaglass_dataframe_display_adapter::column_profiles_from_dataframe(df).map_err(|err| {
            Error::ExecutionFailure {
                stage: crate::cli::errors::FailedStage::Profile,
                reason: err.to_string(),
            }
        })?;
    Ok((table, profiles, format_label.to_string()))
}

fn run_interactive_loop(explorer: &mut state::TuiExplorerState) -> Result<()> {
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("\x1b[2J\x1b[H{}", render::render_frame(explorer, true));
        let Some(next) = lines.next() else {
            break;
        };
        let line = next?;
        if let Some(cmd) = state::parse_command_line(&line) {
            if !explorer.apply_command(cmd) {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{load_explorer_state, render, state, Options};

    #[test]
    fn tui_snapshot_renders_csv_with_filter_stats_and_diagnostics() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let csv_path = tmp.path().join("people.csv");
        std::fs::write(
            &csv_path,
            "id,name,region,score\n1,Alice,US,95\n2,\" Bob \",EU,\n3,Carol,US,88\n",
        )
        .expect("write csv");

        let mut explorer = load_explorer_state(&Options {
            input_path: csv_path,
            filter_expr: None,
            max_rows: 100,
            snapshot: true,
        })
        .expect("load csv");
        assert_eq!(explorer.filtered_row_indices.len(), 3);
        let plain = render::render_frame(&explorer, false);
        assert!(plain.contains("Seaglass TUI | people.csv [csv]"));
        assert!(plain.contains("Alice"));
        assert!(plain.contains("┌"));
        assert!(plain.contains("┘"));

        assert!(explorer.apply_command(state::TuiCommand::ToggleStats));
        assert!(explorer.apply_command(state::TuiCommand::MoveDown));
        assert!(explorer.apply_command(state::TuiCommand::MoveRight));
        assert!(explorer.apply_command(state::TuiCommand::MoveRight));
        assert!(explorer.apply_command(state::TuiCommand::MoveRight));
        assert!(explorer.apply_command(state::TuiCommand::ToggleDiagnostics));
        let with_overlays = render::render_frame(&explorer, false);
        assert!(with_overlays.contains("Column Stats Overlay"));
        assert!(with_overlays.contains("Cell Diagnostic Inspector"));
        assert!(with_overlays.contains("CELL_NULL_OR_EMPTY"));

        assert!(explorer.apply_command(state::TuiCommand::SetFilter("region=US".to_string())));
        assert_eq!(explorer.filtered_row_indices.len(), 2);
        let filtered = render::render_frame(&explorer, false);
        assert!(filtered.contains("filter: /region=US"));
        assert!(!filtered.contains("EU"));
    }

    #[test]
    fn tui_loads_json_and_parquet_inputs_deterministically() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let json_path = tmp.path().join("items.json");
        std::fs::write(
            &json_path,
            r#"[{"sku":"A1","qty":10},{"sku":"B2","qty":25}]"#,
        )
        .expect("write json");

        let explorer = load_explorer_state(&Options {
            input_path: json_path,
            filter_expr: Some("B2".to_string()),
            max_rows: 50,
            snapshot: true,
        })
        .expect("load json");
        assert_eq!(explorer.filtered_row_indices.len(), 1);
        let snap = render::render_frame(&explorer, false);
        assert!(snap.contains("items.json [json]"));
        assert!(snap.contains("B2"));
    }
}
