type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

use tracing_subscriber::prelude::*;

/// Imperative shell: sets up logging based on CLI arguments.
pub fn setup(matches: &clap::ArgMatches) -> Result<()> {
    if let Some(log_path) = matches.get_one::<String>("log-file") {
        create_log_directory(log_path)?;
        setup_dual(log_path, matches.get_flag("verbose"))?;
        tracing::info!("Logging to file: {}", log_path);
    } else {
        setup_console(matches.get_flag("verbose"))?;
    }
    Ok(())
}

/// Imperative shell: creates the log directory if it does not exist.
fn create_log_directory(log_path: &str) -> Result<()> {
    if let Some(parent) = std::path::Path::new(log_path).parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|error| Error::logging_setup(std::path::PathBuf::from(log_path), error))?;
        }
    }
    Ok(())
}

/// Imperative shell: configures dual logging to file and console.
fn setup_dual(log_path: &str, is_verbose: bool) -> Result<()> {
    debug_assert!(!log_path.is_empty());

    let file_appender = create_file_appender(log_path);
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(non_blocking)
        .with_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        );

    let console_layer = tracing_subscriber::fmt::layer()
        .with_ansi(true)
        .with_writer(std::io::stdout)
        .with_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(if is_verbose { "debug" } else { "info" })
            }),
        );

    let subscriber = tracing_subscriber::registry()
        .with(file_layer)
        .with(console_layer);

    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::logging_setup("", error))?;
    Ok(())
}

/// Imperative shell: creates a file appender for log output.
fn create_file_appender(log_path: &str) -> tracing_appender::rolling::RollingFileAppender {
    tracing_appender::rolling::RollingFileAppender::new(
        tracing_appender::rolling::Rotation::NEVER,
        std::path::Path::new(log_path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(".")),
        std::path::Path::new(log_path)
            .file_name()
            .unwrap_or_default(),
    )
}

/// Imperative shell: configures console-only logging.
fn setup_console(is_verbose: bool) -> Result<()> {
    let subscriber = tracing_subscriber::FmtSubscriber::builder()
        .with_max_level(if is_verbose {
            tracing::Level::DEBUG
        } else {
            tracing::Level::INFO
        })
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::logging_setup("", error))?;
    Ok(())
}
