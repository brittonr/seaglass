type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

use tracing_subscriber::prelude::*;

/// Bytes the log file held before this run opened it.
///
/// A `--log-file` that aliases a file the pipeline declares is only known once the
/// pipeline loads, and the "Logging to file" line is already appended by then, so an
/// admission rejection restores the file to this length.
static LOG_FILE_STATE: std::sync::OnceLock<LogFileState> = std::sync::OnceLock::new();

struct LogFileState {
    path: std::path::PathBuf,
    original_len: u64,
    existed: bool,
}

/// Imperative shell: sets up logging based on CLI arguments.
pub fn setup(matches: &clap::ArgMatches) -> Result<()> {
    debug_assert!(!log_destination_admitted());
    if let Some(log_path) = matches.get_one::<String>("log-file") {
        debug_assert_ne!(log_path, "");
        create_log_directory(log_path)?;
        let metadata = std::fs::metadata(log_path);
        let existed = metadata.is_ok();
        let original_len = metadata.map_or(0, |metadata| metadata.len());
        setup_dual(log_path, matches.get_flag("verbose"))?;
        let _previous = LOG_FILE_STATE.set(LogFileState {
            path: std::path::PathBuf::from(log_path),
            original_len,
            existed,
        });
        tracing::info!(
            "Logging to file: {}",
            crate::cli::results::console::escape_control_chars(log_path)
        );
        // The appender writes before the logging call returns, so a destination that
        // cannot take the first line fails here, before the run publishes anything.
        if let Some((_, reason)) = log_write_failure() {
            return Err(Error::logging_setup(
                std::path::PathBuf::from(log_path),
                std::io::Error::other(reason),
            ));
        }
    } else {
        setup_console(matches.get_flag("verbose"), false)?;
    }
    Ok(())
}

/// Imperative shell: undo this run's log lines after a rejected invocation.
///
/// `--log-file` opens before the pipeline loads, so a request that aliases a declared
/// input file is only rejected afterwards, when one log line is already appended to it.
/// A rejected invocation publishes nothing, so restore the bytes the file held before
/// this run opened it.
pub fn restore_after_rejected_invocation() {
    let Some(state) = LOG_FILE_STATE.get() else {
        return;
    };
    let restored = if state.existed {
        std::fs::OpenOptions::new()
            .write(true)
            .open(&state.path)
            .and_then(|file| file.set_len(state.original_len))
    } else {
        std::fs::remove_file(&state.path)
    };
    if let Err(error) = restored {
        tracing::warn!(
            "could not restore log file '{}' after the rejected invocation: {error}",
            state.path.display()
        );
    }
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

/// Imperative shell: builds the log-file layer.
///
/// The appender writes straight to the file, so every event is on disk when its
/// logging call returns. A background writer would hold events in a queue that
/// `std::process::exit`, which ends every run, never drains.
fn build_file_layer(
    log_path: &str,
) -> Result<Box<dyn tracing_subscriber::Layer<tracing_subscriber::Registry> + Send + Sync>> {
    let file_appender = create_file_appender(log_path)?;
    // The validation summary and the final `Error:` mirror exist for the file only, so the
    // file always records them at `info` even when `RUST_LOG=warn`/`off` quiets the rest (a
    // log file that omits the failure it was opened to capture is not evidence).
    let base = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let file_filter = tracing_subscriber::EnvFilter::new(format!(
        "{base},{}=info,{}=info",
        crate::cli::results::VALIDATION_SUMMARY_TARGET,
        crate::cli::errors::handling::ERROR_LOG_TARGET
    ));
    Ok(tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(RecordingAppender {
            inner: file_appender,
            path: log_path.to_string(),
        })
        .with_filter(file_filter)
        .boxed())
}

/// Imperative shell: builds the console log filter.
///
/// `RUST_LOG` wins when it parses, as it does for the log-file layer, so
/// `RUST_LOG=warn` quiets a console-only run too. Without it, `-v` selects
/// debug and the default is info.
fn console_filter(is_verbose: bool) -> tracing_subscriber::EnvFilter {
    // `RUST_LOG` wins when it parses, as it does for the log-file layer. The mirror targets
    // stay off either way: the validation summary and the final `Error:` line print to the
    // console directly, and the mirrors exist for the log file only.
    let level = if is_verbose { "debug" } else { "info" };
    let base = std::env::var("RUST_LOG")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .filter(|value| tracing_subscriber::EnvFilter::try_new(value).is_ok())
        .unwrap_or_else(|| level.to_string());
    tracing_subscriber::EnvFilter::new(format!(
        "{base},{}=off,{}=off",
        crate::cli::results::VALIDATION_SUMMARY_TARGET,
        crate::cli::errors::handling::ERROR_LOG_TARGET
    ))
}

/// Set once the invocation's log destination passed artifact admission.
///
/// `--log-file` opens before the pipeline loads, so a rejected invocation restores the file it
/// appended to; the final `Error:` line must not write to a destination that was never admitted
/// (it may be a declared input file).
static LOG_DESTINATION_ADMITTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Imperative shell: record that the log destination is safe to write for this run.
pub fn mark_log_destination_admitted() {
    LOG_DESTINATION_ADMITTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the log destination passed artifact admission.
pub fn log_destination_admitted() -> bool {
    LOG_DESTINATION_ADMITTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Imperative shell: configures dual logging to file and console.
fn setup_dual(log_path: &str, is_verbose: bool) -> Result<()> {
    debug_assert_ne!(log_path, "");

    let file_layer = build_file_layer(log_path)?;

    let console_layer = tracing_subscriber::fmt::layer()
        .with_ansi(true)
        .with_writer(std::io::stdout)
        .with_filter(console_filter(is_verbose));

    let subscriber = tracing_subscriber::registry()
        .with(file_layer)
        .with(console_layer);

    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::logging_setup("", error))?;
    Ok(())
}

/// First write or flush failure of this run's log file, if any.
///
/// `tracing`'s file layer ignores writer errors, so a full or failing destination used
/// to drop every line and still end the run with exit 0. The writer wrapper records the
/// first failure and `main` turns it into an error after the command returns.
static LOG_WRITE_FAILURE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// Imperative shell: the recorded log-file write failure as `(path, reason)`.
pub fn log_write_failure() -> Option<(String, String)> {
    LOG_WRITE_FAILURE.lock().ok().and_then(|slot| slot.clone())
}

fn record_log_write_failure(path: &str, error: &std::io::Error) {
    if let Ok(mut slot) = LOG_WRITE_FAILURE.lock() {
        if slot.is_none() {
            *slot = Some((path.to_string(), error.to_string()));
        }
    }
}

/// Writer wrapper that remembers the first error instead of dropping it.
struct RecordingAppender {
    inner: tracing_appender::rolling::RollingFileAppender,
    path: String,
}

impl<'a> tracing_subscriber::fmt::writer::MakeWriter<'a> for RecordingAppender {
    type Writer = RecordingWriter<'a, tracing_appender::rolling::RollingWriter<'a>>;

    fn make_writer(&'a self) -> Self::Writer {
        RecordingWriter {
            inner: self.inner.make_writer(),
            path: &self.path,
        }
    }
}

struct RecordingWriter<'a, W: std::io::Write> {
    inner: W,
    path: &'a str,
}

impl<W: std::io::Write> std::io::Write for RecordingWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self.inner.write(buf) {
            Ok(written) => Ok(written),
            Err(error) => {
                record_log_write_failure(self.path, &error);
                Err(error)
            }
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self.inner.flush() {
            Ok(()) => Ok(()),
            Err(error) => {
                record_log_write_failure(self.path, &error);
                Err(error)
            }
        }
    }
}

/// Imperative shell: creates a file appender for log output.
///
/// The infallible `RollingFileAppender::new` panics when the log path cannot be
/// created (for example when it names a directory), so build fallibly and
/// surface the failure as a logging setup error.
fn create_file_appender(log_path: &str) -> Result<tracing_appender::rolling::RollingFileAppender> {
    let path = std::path::Path::new(log_path);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let file_name = path.file_name().unwrap_or_default();
    tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::NEVER)
        .filename_prefix(file_name.to_string_lossy())
        .build(parent)
        .map_err(|error| Error::logging_setup(std::path::PathBuf::from(log_path), error))
}

/// Imperative shell: configures console-only logging for a subcommand's own flags.
pub fn setup_console_for_subcommand(is_verbose: bool, json: bool) -> Result<()> {
    setup_console(is_verbose, json)
}

/// Imperative shell: configures console-only logging.
fn setup_console(is_verbose: bool, json: bool) -> Result<()> {
    if json {
        // JSON is the command's only stdout payload; keep diagnostic logs on stderr.
        let subscriber = tracing_subscriber::FmtSubscriber::builder()
            .with_env_filter(console_filter(is_verbose))
            .with_writer(std::io::stderr)
            .finish();
        return tracing::subscriber::set_global_default(subscriber)
            .map_err(|error| Error::logging_setup("", error));
    }
    let subscriber = tracing_subscriber::FmtSubscriber::builder()
        .with_env_filter(console_filter(is_verbose))
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|error| Error::logging_setup("", error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use tracing_subscriber::prelude::*;

    #[test]
    fn file_layer_writes_each_event_before_the_logging_call_returns() {
        let dir = tempfile::tempdir().expect("temp directory should build");
        let log_path = dir.path().join("run.log");
        let log_path_text = log_path.to_str().expect("temp path should be UTF-8");
        let layer = super::build_file_layer(log_path_text).expect("file layer should build");
        let subscriber = tracing_subscriber::registry().with(layer);

        let mut written = String::new();
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!("final line before exit");
            // Read while the subscriber is alive: a run ends with `process::exit`,
            // which drops nothing and flushes nothing.
            written = std::fs::read_to_string(&log_path).expect("log file should exist");
        });

        assert!(written.contains("final line before exit"), "{written}");
    }
}
