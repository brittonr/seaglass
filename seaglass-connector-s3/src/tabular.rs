/// Table accumulated across one incremental object-read window.
///
/// Every object is decoded as a self-framed file in the requested format,
/// its schema must equal the first object's schema, and the window is
/// re-encoded once as a single file of that format. Concatenating object
/// bytes is never valid: two Parquet or Arrow IPC files back to back are
/// not one file.
struct S3WindowTable {
    function: &'static str,
    format: DataPlaneFormat,
    max_rows: u64,
    frame: Option<polars_core::prelude::DataFrame>,
}

impl S3WindowTable {
    const fn new(function: &'static str, format: DataPlaneFormat, max_rows: u64) -> Self {
        Self {
            function,
            format,
            max_rows,
            frame: None,
        }
    }

    fn row_count(&self) -> u64 {
        self.frame
            .as_ref()
            .map_or(0, |frame| frame.height() as u64)
    }

    fn ensure_row_budget(&self, object_rows: u64) -> RegistryResult<()> {
        let total_rows = self.row_count().checked_add(object_rows).ok_or_else(|| {
            local_endpoint_denied(self.function, "object window row count overflowed")
        })?;
        if total_rows > self.max_rows {
            return Err(local_endpoint_denied(
                self.function,
                "object window rows exceed host row limit",
            ));
        }
        Ok(())
    }

    fn decode(&self, bytes: &[u8]) -> RegistryResult<polars_core::prelude::DataFrame> {
        use polars_io::SerReader;

        let cursor = std::io::Cursor::new(bytes);
        let frame = match self.format {
            DataPlaneFormat::Parquet => {
                let mut reader = polars_io::prelude::ParquetReader::new(cursor);
                let object_rows = reader.num_rows().map_err(|error| {
                    local_endpoint_failed(
                        self.function,
                        format!("object is not a readable Parquet file: {error}"),
                    )
                })?;
                // Footer row counts bound the decode before Polars allocates columns.
                self.ensure_row_budget(object_rows as u64)?;
                reader.finish()
            }
            DataPlaneFormat::ArrowIpc => polars_io::prelude::IpcReader::new(cursor).finish(),
        }
        .map_err(|error| {
            local_endpoint_failed(
                self.function,
                format!(
                    "object is not a readable {} file: {error}",
                    s3_format_label(self.format)
                ),
            )
        })?;
        self.ensure_row_budget(frame.height() as u64)?;
        Ok(frame)
    }

    /// Decode one object and append its rows to the window table.
    fn push_object(&mut self, bytes: &[u8]) -> RegistryResult<()> {
        let frame = self.decode(bytes)?;
        match self.frame.as_mut() {
            None => self.frame = Some(frame),
            Some(window) => {
                if window.schema() != frame.schema() {
                    return Err(local_endpoint_denied(
                        self.function,
                        "objects in one read window have differing schemas",
                    ));
                }
                window
                    .vstack_mut_owned(frame)
                    .map_err(|error| local_endpoint_failed(self.function, error))?;
            }
        }
        Ok(())
    }

    /// Encode the window once in the requested format. An empty window has
    /// no schema to encode and returns no bytes with zero rows.
    fn finish(self) -> RegistryResult<S3EncodedWindow> {
        use polars_io::SerWriter;

        let Some(mut frame) = self.frame else {
            return Ok(S3EncodedWindow {
                bytes: Vec::new(),
                row_count: 0,
            });
        };
        frame.rechunk_mut();
        let row_count = frame.height() as u64;
        let mut bytes = Vec::new();
        match self.format {
            DataPlaneFormat::Parquet => polars_io::prelude::ParquetWriter::new(&mut bytes)
                .with_compression(polars_io::prelude::ParquetCompression::Snappy)
                .finish(&mut frame)
                .map(|_| ()),
            DataPlaneFormat::ArrowIpc => {
                polars_io::prelude::IpcWriter::new(&mut bytes).finish(&mut frame)
            }
        }
        .map_err(|error| local_endpoint_failed(self.function, error))?;
        Ok(S3EncodedWindow { bytes, row_count })
    }
}

struct S3EncodedWindow {
    bytes: Vec<u8>,
    row_count: u64,
}

const fn s3_format_label(format: DataPlaneFormat) -> &'static str {
    match format {
        DataPlaneFormat::Parquet => "Parquet",
        DataPlaneFormat::ArrowIpc => "Arrow IPC",
    }
}
