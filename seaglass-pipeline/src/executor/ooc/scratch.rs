//! Bounded spill-to-disk segment controller for out-of-core execution.
//!
//! Writes temporary Arrow IPC (native) or Parquet spill segments inside an
//! authorized scratch directory and guarantees cleanup on drop.

type ExecError = crate::executor::ExecutorError;

const MAX_SPILL_SEGMENTS: usize = 65_536;

/// Tracks bounded spill files for one out-of-core execution and cleans them on drop.
pub(crate) struct SpillController {
    spill_dir: std::path::PathBuf,
    run_tag: String,
    written_paths: Vec<std::path::PathBuf>,
    spill_files_count: u64,
}

impl SpillController {
    /// Create a spill controller rooted at `spill_dir` with a deterministic run tag.
    pub(crate) fn new(spill_dir: std::path::PathBuf, run_tag: String) -> Self {
        debug_assert_ne!(run_tag.len(), 0);
        Self {
            spill_dir,
            run_tag,
            written_paths: Vec::new(),
            spill_files_count: 0,
        }
    }

    /// Return how many spill segment files have been written so far.
    pub(crate) const fn spill_files_written(&self) -> u64 {
        self.spill_files_count
    }

    /// Spill one batch to a bounded temporary segment file and return its path.
    pub(crate) fn write_chunk_spill(
        &mut self,
        chunk: &polars::prelude::DataFrame,
    ) -> Result<std::path::PathBuf, ExecError> {
        if self.written_paths.len() >= MAX_SPILL_SEGMENTS {
            return Err(ExecError::Configuration(format!(
                "out-of-core spill segment limit ({MAX_SPILL_SEGMENTS}) exceeded"
            )));
        }
        std::fs::create_dir_all(&self.spill_dir).map_err(|error| {
            ExecError::IoError(format!("failed to create out-of-core spill dir: {error}"))
        })?;
        let next_index = self.spill_files_count.checked_add(1).ok_or_else(|| {
            ExecError::Configuration("out-of-core spill counter overflowed u64".to_string())
        })?;
        let segment_path = self.segment_file_path(next_index);
        write_segment_file(&segment_path, chunk)?;
        self.written_paths.push(segment_path.clone());
        self.spill_files_count = next_index;
        debug_assert_eq!(self.written_paths.len() as u64, self.spill_files_count);
        Ok(segment_path)
    }

    /// Remove all tracked spill segment files cleanly.
    pub(crate) fn cleanup_all(&mut self) {
        for path in self.written_paths.drain(..) {
            remove_file_best_effort(&path);
        }
    }

    fn segment_file_path(&self, segment_index: u64) -> std::path::PathBuf {
        let extension = segment_extension();
        self.spill_dir.join(format!(
            "ooc-{}-{segment_index:06}.{extension}",
            self.run_tag
        ))
    }
}

impl Drop for SpillController {
    fn drop(&mut self) {
        self.cleanup_all();
    }
}

/// Remove a temporary file without propagating missing-file cleanup noise.
pub(crate) fn remove_file_best_effort(path: &std::path::Path) {
    if let Err(error) = std::fs::remove_file(path) {
        tracing::debug!("temporary out-of-core file cleanup skipped: {error}");
    }
}

const fn segment_extension() -> &'static str {
    #[cfg(not(target_arch = "wasm32"))]
    {
        "arrow"
    }
    #[cfg(target_arch = "wasm32")]
    {
        "parquet"
    }
}

fn write_segment_file(
    path: &std::path::Path,
    chunk: &polars::prelude::DataFrame,
) -> Result<(), ExecError> {
    debug_assert_ne!(path.as_os_str().len(), 0);
    let mut file = std::fs::File::create(path).map_err(|error| {
        ExecError::IoError(format!("failed to create out-of-core spill file: {error}"))
    })?;
    let mut borrowed = chunk.clone();
    borrowed.align_chunks();

    #[cfg(not(target_arch = "wasm32"))]
    {
        use polars_io::SerWriter;
        polars::prelude::IpcWriter::new(&mut file)
            .finish(&mut borrowed)
            .map_err(|error| {
                ExecError::DataLoading(format!("failed to write Arrow IPC spill segment: {error}"))
            })?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        polars::prelude::ParquetWriter::new(&mut file)
            .with_compression(polars::prelude::ParquetCompression::Snappy)
            .finish(&mut borrowed)
            .map_err(|error| {
                ExecError::DataLoading(format!("failed to write Parquet spill segment: {error}"))
            })?;
    }
    debug_assert!(path.exists());
    Ok(())
}

/// Derive a deterministic, path-safe tag for spill filenames without clocks or RNG.
pub(crate) fn deterministic_spill_tag(label: &str) -> String {
    debug_assert_ne!(label.len(), 0);
    let digest = blake3::hash(label.as_bytes()).to_hex().to_string();
    let short_len = digest.len().min(12);
    digest[..short_len].to_string()
}

/// Write a full materialized DataFrame to a Parquet file using Snappy compression.
pub(crate) fn write_single_parquet_file(
    path: &std::path::Path,
    frame: &polars::prelude::DataFrame,
) -> Result<(), ExecError> {
    let mut file = std::fs::File::create(path).map_err(|error| {
        ExecError::IoError(format!("failed to create fallback Parquet output: {error}"))
    })?;
    let mut aligned = frame.clone();
    aligned.align_chunks();
    polars::prelude::ParquetWriter::new(&mut file)
        .with_compression(polars::prelude::ParquetCompression::Snappy)
        .finish(&mut aligned)
        .map_err(|error| {
            ExecError::DataLoading(format!("failed to write fallback Parquet output: {error}"))
        })?;
    Ok(())
}

/// Derive a sibling staging path for atomic Parquet publication.
pub(crate) fn staging_output_path(output_path: &std::path::Path) -> std::path::PathBuf {
    let mut staged = output_path.as_os_str().to_os_string();
    staged.push(".ooc-tmp");
    std::path::PathBuf::from(staged)
}
