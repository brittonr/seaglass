pub mod args;
pub mod audit;
pub mod destinations;
pub mod finalization;
pub mod publication;
pub mod runtime;

/// Write and flush stdout bytes through the shared output error contract.
pub(super) fn write_stdout(bytes: &[u8]) -> crate::cli::errors::Result<()> {
    let mut stdout = std::io::stdout().lock();
    std::io::Write::write_all(&mut stdout, bytes)
        .and_then(|()| std::io::Write::flush(&mut stdout))
        .map_err(|error| crate::cli::errors::Error::output_write("stdout", error))
}
