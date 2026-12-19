//! Typed browser file-input import port.
//!
//! Functional core: classify selected browser-file metadata into a read plan before
//! any DOM, `FileReader`, Dioxus, radio, or persistence effects run.
//!
//! Imperative shell: on WASM, perform the selected-file DOM lookup, `FileReader`
//! setup, callback lifetime management, and typed payload extraction for the
//! compatibility wrappers in `file_import_service` and `wasm_file_reader`.

use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
};
use seaglass_pipeline_io::pipeline_format::PipelineFormat;
use std::fmt;

const BYTES_PER_KIBIBYTE: u64 = 1024;
const BYTES_PER_MEBIBYTE: u64 = BYTES_PER_KIBIBYTE * BYTES_PER_KIBIBYTE;
const DEFAULT_TEXT_IMPORT_MEBIBYTES: u64 = 1;
const DEFAULT_PIPELINE_IMPORT_MEBIBYTES: u64 = 16;
const MIN_BROWSER_FILE_SIZE_BYTES: f64 = 0.0;
#[cfg(target_arch = "wasm32")]
const FIRST_SELECTED_FILE_INDEX: u32 = 0;

/// Default browser text import budget: 1 MiB.
pub const DEFAULT_BROWSER_TEXT_IMPORT_MAX_BYTES: u64 =
    DEFAULT_TEXT_IMPORT_MEBIBYTES * BYTES_PER_MEBIBYTE;
/// Default browser pipeline import budget: 16 MiB.
pub const DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES: u64 =
    DEFAULT_PIPELINE_IMPORT_MEBIBYTES * BYTES_PER_MEBIBYTE;

/// Browser file import behavior selected by a feature wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFileImportKind {
    TextFile,
    Pipeline,
}

/// Read operation required after pure classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFileReadMode {
    Text,
    Binary,
}

/// Cleanup/lifetime behavior owned by the browser shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserFileInputCleanup {
    pub clear_after_read_start: bool,
    pub clear_oversized_selection: bool,
    pub begin_idle_guard: bool,
}

impl BrowserFileInputCleanup {
    pub const TEXT_IMPORT: Self = Self {
        clear_after_read_start: false,
        clear_oversized_selection: false,
        begin_idle_guard: false,
    };

    pub const PIPELINE_IMPORT: Self = Self {
        clear_after_read_start: true,
        clear_oversized_selection: true,
        begin_idle_guard: true,
    };
}

/// Shell request for one browser file input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrowserFileInputRequest<'a> {
    pub element_id: &'a str,
    pub import_kind: BrowserFileImportKind,
    pub max_bytes: u64,
    pub cleanup: BrowserFileInputCleanup,
}

impl<'a> BrowserFileInputRequest<'a> {
    pub fn text(element_id: &'a str) -> Self {
        Self {
            element_id,
            import_kind: BrowserFileImportKind::TextFile,
            max_bytes: DEFAULT_BROWSER_TEXT_IMPORT_MAX_BYTES,
            cleanup: BrowserFileInputCleanup::TEXT_IMPORT,
        }
    }

    pub fn pipeline(element_id: &'a str) -> Self {
        Self {
            element_id,
            import_kind: BrowserFileImportKind::Pipeline,
            max_bytes: DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
            cleanup: BrowserFileInputCleanup::PIPELINE_IMPORT,
        }
    }
}

/// Selected-file facts available before browser reads begin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrowserFileSelection<'a> {
    pub file_name: &'a str,
    pub file_size_bytes: f64,
}

/// Pure classification request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrowserFileClassificationRequest<'a> {
    pub element_id: &'a str,
    pub selected_file: Option<BrowserFileSelection<'a>>,
    pub import_kind: BrowserFileImportKind,
    pub max_bytes: u64,
}

/// Feature payload plan after pure classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFileImportPlan {
    TextFile,
    Pipeline { format: PipelineFormat },
}

/// Accepted read plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserFileClassification {
    pub file_name: String,
    pub read_mode: BrowserFileReadMode,
    pub plan: BrowserFileImportPlan,
}

/// Typed payload emitted by the WASM shell after `FileReader` succeeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserFilePayload {
    TextFile {
        file_name: String,
        text: String,
    },
    PipelineText {
        file_name: String,
        text: String,
        format: PipelineFormat,
    },
    PipelineBinary {
        file_name: String,
        bytes: Vec<u8>,
        format: PipelineFormat,
    },
}

/// Stable import error class for tests and wrappers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFileImportErrorKind {
    WindowUnavailable,
    DocumentUnavailable,
    InputElementMissing,
    InputElementTypeMismatch,
    FileListUnavailable,
    NoFileSelected,
    InvalidFileSize,
    FileTooLarge,
    UnsupportedTabularDataIo,
    UnsupportedPipelineExtension,
    FileReaderCreateFailed,
    FileReadStartFailed,
    FileResultUnavailable,
    TextResultUnavailable,
    BinaryBufferTooLarge,
    UnexpectedReadMode,
    UnsupportedPlatform,
}

/// Structured browser import failure.
#[derive(Debug, Clone, PartialEq)]
pub enum BrowserFileImportError {
    WindowUnavailable,
    DocumentUnavailable,
    InputElementMissing {
        element_id: String,
    },
    InputElementTypeMismatch {
        element_id: String,
    },
    FileListUnavailable {
        element_id: String,
    },
    NoFileSelected {
        element_id: String,
    },
    InvalidFileSize {
        file_name: String,
        file_size_bytes: f64,
    },
    FileTooLarge {
        file_name: String,
        file_size_bytes: f64,
        max_bytes: u64,
    },
    UnsupportedTabularDataIo {
        file_name: String,
        reason: &'static str,
    },
    UnsupportedPipelineExtension {
        file_name: String,
        supported_extensions: String,
    },
    FileReaderCreateFailed {
        element_id: String,
    },
    FileReadStartFailed {
        file_name: String,
    },
    FileResultUnavailable {
        file_name: String,
    },
    TextResultUnavailable {
        file_name: String,
    },
    BinaryBufferTooLarge {
        file_name: String,
    },
    UnexpectedReadMode {
        file_name: String,
    },
    UnsupportedPlatform,
}

impl BrowserFileImportError {
    pub fn kind(&self) -> BrowserFileImportErrorKind {
        match self {
            Self::WindowUnavailable => BrowserFileImportErrorKind::WindowUnavailable,
            Self::DocumentUnavailable => BrowserFileImportErrorKind::DocumentUnavailable,
            Self::InputElementMissing { .. } => BrowserFileImportErrorKind::InputElementMissing,
            Self::InputElementTypeMismatch { .. } => {
                BrowserFileImportErrorKind::InputElementTypeMismatch
            }
            Self::FileListUnavailable { .. } => BrowserFileImportErrorKind::FileListUnavailable,
            Self::NoFileSelected { .. } => BrowserFileImportErrorKind::NoFileSelected,
            Self::InvalidFileSize { .. } => BrowserFileImportErrorKind::InvalidFileSize,
            Self::FileTooLarge { .. } => BrowserFileImportErrorKind::FileTooLarge,
            Self::UnsupportedTabularDataIo { .. } => {
                BrowserFileImportErrorKind::UnsupportedTabularDataIo
            }
            Self::UnsupportedPipelineExtension { .. } => {
                BrowserFileImportErrorKind::UnsupportedPipelineExtension
            }
            Self::FileReaderCreateFailed { .. } => {
                BrowserFileImportErrorKind::FileReaderCreateFailed
            }
            Self::FileReadStartFailed { .. } => BrowserFileImportErrorKind::FileReadStartFailed,
            Self::FileResultUnavailable { .. } => BrowserFileImportErrorKind::FileResultUnavailable,
            Self::TextResultUnavailable { .. } => BrowserFileImportErrorKind::TextResultUnavailable,
            Self::BinaryBufferTooLarge { .. } => BrowserFileImportErrorKind::BinaryBufferTooLarge,
            Self::UnexpectedReadMode { .. } => BrowserFileImportErrorKind::UnexpectedReadMode,
            Self::UnsupportedPlatform => BrowserFileImportErrorKind::UnsupportedPlatform,
        }
    }

    pub fn file_name(&self) -> Option<&str> {
        match self {
            Self::InvalidFileSize { file_name, .. }
            | Self::FileTooLarge { file_name, .. }
            | Self::UnsupportedTabularDataIo { file_name, .. }
            | Self::UnsupportedPipelineExtension { file_name, .. }
            | Self::FileReadStartFailed { file_name }
            | Self::FileResultUnavailable { file_name }
            | Self::TextResultUnavailable { file_name }
            | Self::BinaryBufferTooLarge { file_name }
            | Self::UnexpectedReadMode { file_name } => Some(file_name.as_str()),
            Self::WindowUnavailable
            | Self::DocumentUnavailable
            | Self::InputElementMissing { .. }
            | Self::InputElementTypeMismatch { .. }
            | Self::FileListUnavailable { .. }
            | Self::NoFileSelected { .. }
            | Self::FileReaderCreateFailed { .. }
            | Self::UnsupportedPlatform => None,
        }
    }
}

impl fmt::Display for BrowserFileImportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowUnavailable => write!(formatter, "Browser window is unavailable"),
            Self::DocumentUnavailable => write!(formatter, "Browser document is unavailable"),
            Self::InputElementMissing { element_id } => {
                write!(formatter, "File input element '{element_id}' was not found")
            }
            Self::InputElementTypeMismatch { element_id } => {
                write!(formatter, "Element '{element_id}' is not a file input")
            }
            Self::FileListUnavailable { element_id } => {
                write!(formatter, "File input '{element_id}' has no file list")
            }
            Self::NoFileSelected { element_id } => {
                write!(formatter, "No file selected in '{element_id}'")
            }
            Self::InvalidFileSize {
                file_name,
                file_size_bytes,
            } => write!(
                formatter,
                "File {file_name} has an invalid size ({file_size_bytes} bytes)"
            ),
            Self::FileTooLarge {
                file_name,
                file_size_bytes,
                max_bytes,
            } => write!(
                formatter,
                "File {file_name} is too large to import ({file_size_bytes:.0} bytes, max {max_bytes} bytes)"
            ),
            Self::UnsupportedTabularDataIo { file_name, reason } => {
                write!(formatter, "Unsupported tabular file {file_name}: {reason}")
            }
            Self::UnsupportedPipelineExtension {
                file_name,
                supported_extensions,
            } => write!(
                formatter,
                "Unsupported pipeline file extension: {file_name}. Supported: {supported_extensions}"
            ),
            Self::FileReaderCreateFailed { element_id } => {
                write!(formatter, "Failed to create file reader for '{element_id}'")
            }
            Self::FileReadStartFailed { file_name } => {
                write!(formatter, "Failed to read file {file_name}")
            }
            Self::FileResultUnavailable { file_name } => {
                write!(
                    formatter,
                    "File reader result is unavailable for {file_name}"
                )
            }
            Self::TextResultUnavailable { file_name } => {
                write!(formatter, "File reader did not return text for {file_name}")
            }
            Self::BinaryBufferTooLarge { file_name } => write!(
                formatter,
                "Binary file {file_name} is too large to buffer in this browser"
            ),
            Self::UnexpectedReadMode { file_name } => {
                write!(formatter, "Unexpected read mode for {file_name}")
            }
            Self::UnsupportedPlatform => {
                write!(formatter, "File reading is only supported in WASM")
            }
        }
    }
}

impl std::error::Error for BrowserFileImportError {}

/// Functional core: decide whether a browser file can be read into memory.
pub fn is_within_browser_import_budget(file_size_bytes: f64, max_bytes: u64) -> bool {
    file_size_bytes.is_finite()
        && file_size_bytes >= MIN_BROWSER_FILE_SIZE_BYTES
        && file_size_bytes <= max_bytes as f64
}

/// Functional core: build a stable oversized-file diagnostic.
pub fn browser_import_size_error(file_name: &str, file_size_bytes: f64, max_bytes: u64) -> String {
    BrowserFileImportError::FileTooLarge {
        file_name: file_name.to_string(),
        file_size_bytes,
        max_bytes,
    }
    .to_string()
}

/// Functional core: classify selected metadata before browser reads begin.
pub fn classify_browser_file_selection(
    request: BrowserFileClassificationRequest<'_>,
) -> Result<BrowserFileClassification, BrowserFileImportError> {
    let Some(selected_file) = request.selected_file else {
        return Err(BrowserFileImportError::NoFileSelected {
            element_id: request.element_id.to_string(),
        });
    };

    validate_browser_file_size(
        selected_file.file_name,
        selected_file.file_size_bytes,
        request.max_bytes,
    )?;

    match request.import_kind {
        BrowserFileImportKind::TextFile => {
            ensure_tabular_path_supported(selected_file.file_name).map_err(|_| {
                BrowserFileImportError::UnsupportedTabularDataIo {
                    file_name: selected_file.file_name.to_string(),
                    reason: PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
                }
            })?;
            Ok(BrowserFileClassification {
                file_name: selected_file.file_name.to_string(),
                read_mode: BrowserFileReadMode::Text,
                plan: BrowserFileImportPlan::TextFile,
            })
        }
        BrowserFileImportKind::Pipeline => classify_pipeline_selection(selected_file),
    }
}

fn validate_browser_file_size(
    file_name: &str,
    file_size_bytes: f64,
    max_bytes: u64,
) -> Result<(), BrowserFileImportError> {
    if !file_size_bytes.is_finite() || file_size_bytes < MIN_BROWSER_FILE_SIZE_BYTES {
        return Err(BrowserFileImportError::InvalidFileSize {
            file_name: file_name.to_string(),
            file_size_bytes,
        });
    }

    if file_size_bytes > max_bytes as f64 {
        return Err(BrowserFileImportError::FileTooLarge {
            file_name: file_name.to_string(),
            file_size_bytes,
            max_bytes,
        });
    }

    Ok(())
}

fn classify_pipeline_selection(
    selected_file: BrowserFileSelection<'_>,
) -> Result<BrowserFileClassification, BrowserFileImportError> {
    let Some(format) = PipelineFormat::from_extension(selected_file.file_name) else {
        return Err(BrowserFileImportError::UnsupportedPipelineExtension {
            file_name: selected_file.file_name.to_string(),
            supported_extensions: PipelineFormat::all_extensions_csv(),
        });
    };

    Ok(BrowserFileClassification {
        file_name: selected_file.file_name.to_string(),
        read_mode: read_mode_for_pipeline_format(format),
        plan: BrowserFileImportPlan::Pipeline { format },
    })
}

fn read_mode_for_pipeline_format(format: PipelineFormat) -> BrowserFileReadMode {
    if format.is_binary() {
        BrowserFileReadMode::Binary
    } else {
        BrowserFileReadMode::Text
    }
}

#[cfg(target_arch = "wasm32")]
type SharedPayloadCallback = std::rc::Rc<std::cell::RefCell<Box<dyn FnMut(BrowserFilePayload)>>>;
#[cfg(target_arch = "wasm32")]
type SharedErrorCallback = std::rc::Rc<std::cell::RefCell<Box<dyn FnMut(BrowserFileImportError)>>>;

/// Imperative shell: read the first selected browser file through one typed port.
#[cfg(target_arch = "wasm32")]
pub fn read_browser_file_input<OnPayload, OnError>(
    request: BrowserFileInputRequest<'_>,
    on_payload: OnPayload,
    on_error: OnError,
) where
    OnPayload: FnMut(BrowserFilePayload) + 'static,
    OnError: FnMut(BrowserFileImportError) + 'static,
{
    use std::{cell::RefCell, rc::Rc};
    use wasm_bindgen::JsCast;
    use web_sys::HtmlInputElement;

    let payload_callback: SharedPayloadCallback = Rc::new(RefCell::new(Box::new(on_payload)));
    let error_callback: SharedErrorCallback = Rc::new(RefCell::new(Box::new(on_error)));

    let Some(window) = web_sys::window() else {
        notify_import_error(&error_callback, BrowserFileImportError::WindowUnavailable);
        return;
    };
    let Some(document) = window.document() else {
        notify_import_error(&error_callback, BrowserFileImportError::DocumentUnavailable);
        return;
    };
    let Some(el) = document.get_element_by_id(request.element_id) else {
        notify_import_error(
            &error_callback,
            BrowserFileImportError::InputElementMissing {
                element_id: request.element_id.to_string(),
            },
        );
        return;
    };
    let Ok(input) = el.dyn_into::<HtmlInputElement>() else {
        notify_import_error(
            &error_callback,
            BrowserFileImportError::InputElementTypeMismatch {
                element_id: request.element_id.to_string(),
            },
        );
        return;
    };
    let Some(files) = input.files() else {
        notify_import_error(
            &error_callback,
            BrowserFileImportError::FileListUnavailable {
                element_id: request.element_id.to_string(),
            },
        );
        return;
    };
    let Some(file) = files.get(FIRST_SELECTED_FILE_INDEX) else {
        notify_import_error(
            &error_callback,
            BrowserFileImportError::NoFileSelected {
                element_id: request.element_id.to_string(),
            },
        );
        return;
    };

    let file_name = file.name();
    let classification = match classify_browser_file_selection(BrowserFileClassificationRequest {
        element_id: request.element_id,
        selected_file: Some(BrowserFileSelection {
            file_name: &file_name,
            file_size_bytes: file.size(),
        }),
        import_kind: request.import_kind,
        max_bytes: request.max_bytes,
    }) {
        Ok(classification) => classification,
        Err(error) => {
            if request.cleanup.clear_oversized_selection
                && error.kind() == BrowserFileImportErrorKind::FileTooLarge
            {
                input.set_value("");
            }
            notify_import_error(&error_callback, error);
            return;
        }
    };

    let reader = match web_sys::FileReader::new() {
        Ok(reader) => reader,
        Err(_) => {
            notify_import_error(
                &error_callback,
                BrowserFileImportError::FileReaderCreateFailed {
                    element_id: request.element_id.to_string(),
                },
            );
            return;
        }
    };
    let reader_clone = reader.clone();
    let read_mode = classification.read_mode;
    let onload_classification = classification.clone();
    let onload_payload_callback = payload_callback.clone();
    let onload_error_callback = error_callback.clone();
    let idle_guard = Rc::new(RefCell::new(begin_import_idle_guard(request.cleanup)));
    let onload_idle_guard = idle_guard.clone();

    let onload = wasm_bindgen::closure::Closure::wrap(Box::new(move |_: web_sys::Event| {
        let _finished_idle_guard = onload_idle_guard.borrow_mut().take();
        let result = match reader_clone.result() {
            Ok(result) => result,
            Err(_) => {
                notify_import_error(
                    &onload_error_callback,
                    BrowserFileImportError::FileResultUnavailable {
                        file_name: onload_classification.file_name.clone(),
                    },
                );
                return;
            }
        };

        match payload_from_reader_result(result, onload_classification.clone()) {
            Ok(payload) => notify_import_payload(&onload_payload_callback, payload),
            Err(error) => notify_import_error(&onload_error_callback, error),
        }
    }) as Box<dyn FnMut(_)>);

    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    let read_result = match read_mode {
        BrowserFileReadMode::Text => reader.read_as_text(&file),
        BrowserFileReadMode::Binary => reader.read_as_array_buffer(&file),
    };

    if let Err(error) = read_result {
        tracing::error!("Failed to read browser file: {:?}", error);
        let _finished_idle_guard = idle_guard.borrow_mut().take();
        if request.cleanup.clear_after_read_start {
            input.set_value("");
        }
        notify_import_error(
            &error_callback,
            BrowserFileImportError::FileReadStartFailed {
                file_name: classification.file_name,
            },
        );
        return;
    }

    onload.forget();
    if request.cleanup.clear_after_read_start {
        input.set_value("");
    }
}

/// Non-WASM shell shim for callers that accidentally request browser reads.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_browser_file_input<OnPayload, OnError>(
    _request: BrowserFileInputRequest<'_>,
    _on_payload: OnPayload,
    mut on_error: OnError,
) where
    OnPayload: FnMut(BrowserFilePayload) + 'static,
    OnError: FnMut(BrowserFileImportError) + 'static,
{
    on_error(BrowserFileImportError::UnsupportedPlatform);
}

#[cfg(target_arch = "wasm32")]
fn begin_import_idle_guard(
    cleanup: BrowserFileInputCleanup,
) -> Option<crate::services::app_idle_service::AppIdleOperation> {
    if cleanup.begin_idle_guard {
        Some(crate::services::app_idle_service::begin_file_import())
    } else {
        None
    }
}

#[cfg(target_arch = "wasm32")]
fn payload_from_reader_result(
    result: wasm_bindgen::JsValue,
    classification: BrowserFileClassification,
) -> Result<BrowserFilePayload, BrowserFileImportError> {
    let BrowserFileClassification {
        file_name,
        read_mode,
        plan,
    } = classification;

    match (plan, read_mode) {
        (BrowserFileImportPlan::TextFile, BrowserFileReadMode::Text) => {
            let Some(text) = result.as_string() else {
                return Err(BrowserFileImportError::TextResultUnavailable { file_name });
            };
            Ok(BrowserFilePayload::TextFile { file_name, text })
        }
        (BrowserFileImportPlan::Pipeline { format }, BrowserFileReadMode::Text) => {
            let Some(text) = result.as_string() else {
                return Err(BrowserFileImportError::TextResultUnavailable { file_name });
            };
            Ok(BrowserFilePayload::PipelineText {
                file_name,
                text,
                format,
            })
        }
        (BrowserFileImportPlan::Pipeline { format }, BrowserFileReadMode::Binary) => {
            let buffer = js_sys::Uint8Array::new(&result);
            let Ok(buffer_len) = usize::try_from(buffer.length()) else {
                return Err(BrowserFileImportError::BinaryBufferTooLarge { file_name });
            };
            let mut bytes = vec![0u8; buffer_len];
            buffer.copy_to(&mut bytes);
            Ok(BrowserFilePayload::PipelineBinary {
                file_name,
                bytes,
                format,
            })
        }
        (BrowserFileImportPlan::TextFile, BrowserFileReadMode::Binary) => {
            Err(BrowserFileImportError::UnexpectedReadMode { file_name })
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn notify_import_payload(callback: &SharedPayloadCallback, payload: BrowserFilePayload) {
    let mut callback = callback.borrow_mut();
    callback(payload);
}

#[cfg(target_arch = "wasm32")]
fn notify_import_error(callback: &SharedErrorCallback, error: BrowserFileImportError) {
    let mut callback = callback.borrow_mut();
    callback(error);
}

/// Explicit row/column mappings for browser-granted tabular files. Unmapped
/// generated XML and flat JSON keep their existing strict format readers.
#[derive(Debug, Default, Clone, Copy)]
pub struct BrowserTabularMapping<'a> {
    pub json_row_pointer: Option<&'a str>,
    pub json_column_paths: Option<&'a std::collections::BTreeMap<String, String>>,
    pub xml_row_path: Option<&'a str>,
    pub xml_column_paths: Option<&'a std::collections::BTreeMap<String, String>>,
}

/// Parse only a bounded user-granted byte payload, never a browser host path.
/// Unsupported formats and incomplete selectors are rejected before parsing.
pub fn parse_granted_tabular_bytes(
    file_name: &str,
    bytes: &[u8],
    mapping: BrowserTabularMapping<'_>,
) -> Result<seaglass_data_io::TabularDataFrame, String> {
    use seaglass_data_io::file_formats::FileFormat;
    if bytes.len() as u64 > DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES {
        return Err(browser_import_size_error(
            file_name, bytes.len() as f64, DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES,
        ));
    }
    ensure_tabular_path_supported(file_name).map_err(|error| error.to_string())?;
    let format = FileFormat::from_filename(file_name).map_err(|error| error.to_string())?;
    let has_json_mapping = mapping.json_row_pointer.is_some() || mapping.json_column_paths.is_some();
    let has_xml_mapping = mapping.xml_row_path.is_some() || mapping.xml_column_paths.is_some();
    if has_json_mapping && (format != FileFormat::Json
        || mapping.json_row_pointer.is_none() || mapping.json_column_paths.is_none())
        || has_xml_mapping && (format != FileFormat::Xml
            || mapping.xml_row_path.is_none() || mapping.xml_column_paths.is_none())
    {
        return Err("JSON/XML row and column selectors must be paired with their matching file format".to_string());
    }
    match format {
        FileFormat::Json if has_json_mapping => {
            seaglass_data_io::records::read_mapped_json_to_dataframe(
                bytes,
                mapping.json_row_pointer.unwrap_or_default(),
                mapping.json_column_paths.ok_or("Missing JSON column paths")?,
            ).map_err(|error| error.to_string())
        }
        FileFormat::Xml if has_xml_mapping => {
            let xml = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
            seaglass_data_io::markup::read_mapped_xml_to_dataframe(
                xml,
                mapping.xml_row_path.unwrap_or_default(),
                mapping.xml_column_paths.ok_or("Missing XML column paths")?,
            ).map_err(|error| error.to_string())
        }
        FileFormat::Csv | FileFormat::Json | FileFormat::Xml | FileFormat::Excel =>
            format.handler().process_bytes(bytes, file_name, None)
                .map_err(|error| error.to_string()),
        FileFormat::Parquet | FileFormat::Yaml | FileFormat::Toml =>
            Err(format!("Browser byte import for {format:?} is not available")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_ELEMENT_ID: &str = "browser-file-input";
    const TEST_TEXT_FILE: &str = "rules.json";
    const TEST_PIPELINE_TEXT_FILE: &str = "workflow.ncl";
    const TEST_PIPELINE_BINARY_FILE: &str = "workflow.sg";
    const TEST_PRESERVES_TABLE_FILE: &str = "table.pr";
    const TEST_PRESERVES_PIPELINE_FILE: &str = "workflow.pr";
    const TEST_PACKED_PRESERVES_PIPELINE_FILE: &str = "workflow.prb";
    const TEST_UNSUPPORTED_PIPELINE_FILE: &str = "workflow.toml";
    const TEST_LIMIT_BYTES: u64 = BYTES_PER_KIBIBYTE;
    const TEST_LIMIT_BYTES_FLOAT: f64 = 1024.0;
    const TEST_OVER_LIMIT_BYTES_FLOAT: f64 = 1025.0;
    const TEST_NEGATIVE_FILE_SIZE_BYTES: f64 = -1.0;
    const TEST_DISPLAY_FILE_SIZE_BYTES: f64 = 2048.0;

    fn classify(
        import_kind: BrowserFileImportKind,
        selected_file: Option<BrowserFileSelection<'_>>,
    ) -> Result<BrowserFileClassification, BrowserFileImportError> {
        classify_browser_file_selection(BrowserFileClassificationRequest {
            element_id: TEST_ELEMENT_ID,
            selected_file,
            import_kind,
            max_bytes: TEST_LIMIT_BYTES,
        })
    }

    fn selected_file(file_name: &str, file_size_bytes: f64) -> BrowserFileSelection<'_> {
        BrowserFileSelection {
            file_name,
            file_size_bytes,
        }
    }

    #[test]
    fn classifies_supported_text_import_metadata() {
        let classification = classify(
            BrowserFileImportKind::TextFile,
            Some(selected_file(TEST_TEXT_FILE, TEST_LIMIT_BYTES_FLOAT)),
        )
        .expect("valid text metadata should classify");

        assert_eq!(classification.file_name, TEST_TEXT_FILE);
        assert_eq!(classification.read_mode, BrowserFileReadMode::Text);
        assert_eq!(classification.plan, BrowserFileImportPlan::TextFile);
    }

    #[test]
    fn rejects_preserves_text_file_before_browser_read_planning() {
        let error = classify(
            BrowserFileImportKind::TextFile,
            Some(selected_file(
                TEST_PRESERVES_TABLE_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect_err("Preserves table request should fail before FileReader effects");

        assert_eq!(
            error.kind(),
            BrowserFileImportErrorKind::UnsupportedTabularDataIo
        );
        assert_eq!(error.file_name(), Some(TEST_PRESERVES_TABLE_FILE));
        assert!(error
            .to_string()
            .contains(PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON));
    }

    #[test]
    fn preserves_pipeline_import_remains_typed_non_tabular_interchange() {
        let classification = classify(
            BrowserFileImportKind::Pipeline,
            Some(selected_file(
                TEST_PRESERVES_PIPELINE_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect("Preserves pipeline interchange should remain supported");

        assert_eq!(classification.read_mode, BrowserFileReadMode::Text);
        assert_eq!(
            classification.plan,
            BrowserFileImportPlan::Pipeline {
                format: PipelineFormat::PreservesText,
            }
        );
    }

    #[test]
    fn packed_preserves_pipeline_import_remains_typed_non_tabular_interchange() {
        let classification = classify(
            BrowserFileImportKind::Pipeline,
            Some(selected_file(
                TEST_PACKED_PRESERVES_PIPELINE_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect("packed Preserves pipeline interchange should remain supported");

        assert_eq!(classification.read_mode, BrowserFileReadMode::Binary);
        assert_eq!(
            classification.plan,
            BrowserFileImportPlan::Pipeline {
                format: PipelineFormat::PreservesBinary,
            }
        );
    }

    #[test]
    fn classifies_supported_pipeline_text_format() {
        let classification = classify(
            BrowserFileImportKind::Pipeline,
            Some(selected_file(
                TEST_PIPELINE_TEXT_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect("valid text pipeline metadata should classify");

        assert_eq!(classification.file_name, TEST_PIPELINE_TEXT_FILE);
        assert_eq!(classification.read_mode, BrowserFileReadMode::Text);
        assert_eq!(
            classification.plan,
            BrowserFileImportPlan::Pipeline {
                format: PipelineFormat::Nickel,
            }
        );
    }

    #[test]
    fn classifies_supported_pipeline_binary_format() {
        let classification = classify(
            BrowserFileImportKind::Pipeline,
            Some(selected_file(
                TEST_PIPELINE_BINARY_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect("valid binary pipeline metadata should classify");

        assert_eq!(classification.file_name, TEST_PIPELINE_BINARY_FILE);
        assert_eq!(classification.read_mode, BrowserFileReadMode::Binary);
        assert_eq!(
            classification.plan,
            BrowserFileImportPlan::Pipeline {
                format: PipelineFormat::SeaglassBinary,
            }
        );
    }

    #[test]
    fn rejects_missing_selection() {
        let error = classify(BrowserFileImportKind::TextFile, None)
            .expect_err("missing file selection should fail");

        assert_eq!(error.kind(), BrowserFileImportErrorKind::NoFileSelected);
        assert!(error.to_string().contains(TEST_ELEMENT_ID));
    }

    #[test]
    fn rejects_unsupported_pipeline_extension() {
        let error = classify(
            BrowserFileImportKind::Pipeline,
            Some(selected_file(
                TEST_UNSUPPORTED_PIPELINE_FILE,
                TEST_LIMIT_BYTES_FLOAT,
            )),
        )
        .expect_err("unsupported pipeline extension should fail");

        assert_eq!(
            error.kind(),
            BrowserFileImportErrorKind::UnsupportedPipelineExtension
        );
        assert_eq!(error.file_name(), Some(TEST_UNSUPPORTED_PIPELINE_FILE));
        assert!(error.to_string().contains(".ncl"));
    }

    #[test]
    fn rejects_oversized_file() {
        let error = classify(
            BrowserFileImportKind::TextFile,
            Some(selected_file(TEST_TEXT_FILE, TEST_OVER_LIMIT_BYTES_FLOAT)),
        )
        .expect_err("oversized file should fail");

        assert_eq!(error.kind(), BrowserFileImportErrorKind::FileTooLarge);
        assert_eq!(error.file_name(), Some(TEST_TEXT_FILE));
        assert!(error.to_string().contains("max 1024 bytes"));
    }

    #[test]
    fn rejects_invalid_file_sizes() {
        for invalid_size in [TEST_NEGATIVE_FILE_SIZE_BYTES, f64::NAN, f64::INFINITY] {
            let error = classify(
                BrowserFileImportKind::TextFile,
                Some(selected_file(TEST_TEXT_FILE, invalid_size)),
            )
            .expect_err("invalid file size should fail");

            assert_eq!(error.kind(), BrowserFileImportErrorKind::InvalidFileSize);
            assert_eq!(error.file_name(), Some(TEST_TEXT_FILE));
        }
    }

    #[test]
    fn classifies_file_reader_setup_and_read_failures() {
        let setup_error = BrowserFileImportError::FileReaderCreateFailed {
            element_id: TEST_ELEMENT_ID.to_string(),
        };
        let read_error = BrowserFileImportError::FileReadStartFailed {
            file_name: TEST_TEXT_FILE.to_string(),
        };

        assert_eq!(
            setup_error.kind(),
            BrowserFileImportErrorKind::FileReaderCreateFailed
        );
        assert!(setup_error.to_string().contains(TEST_ELEMENT_ID));
        assert_eq!(
            read_error.kind(),
            BrowserFileImportErrorKind::FileReadStartFailed
        );
        assert_eq!(read_error.file_name(), Some(TEST_TEXT_FILE));
    }

    #[test]
    fn browser_import_budget_allows_exact_limit() {
        assert!(is_within_browser_import_budget(
            TEST_LIMIT_BYTES_FLOAT,
            TEST_LIMIT_BYTES
        ));
    }

    #[test]
    fn browser_import_budget_rejects_oversized_file() {
        assert!(!is_within_browser_import_budget(
            TEST_OVER_LIMIT_BYTES_FLOAT,
            TEST_LIMIT_BYTES
        ));
    }

    #[test]
    fn browser_import_budget_rejects_invalid_sizes() {
        assert!(!is_within_browser_import_budget(
            TEST_NEGATIVE_FILE_SIZE_BYTES,
            TEST_LIMIT_BYTES
        ));
        assert!(!is_within_browser_import_budget(f64::NAN, TEST_LIMIT_BYTES));
        assert!(!is_within_browser_import_budget(
            f64::INFINITY,
            TEST_LIMIT_BYTES
        ));
    }

    #[test]
    fn browser_import_size_error_reports_budget() {
        let message = browser_import_size_error(
            TEST_TEXT_FILE,
            TEST_DISPLAY_FILE_SIZE_BYTES,
            TEST_LIMIT_BYTES,
        );

        assert!(message.contains(TEST_TEXT_FILE));
        assert!(message.contains("2048 bytes"));
        assert!(message.contains("max 1024 bytes"));
    }
    #[test]
    fn browser_granted_json_bytes_select_nested_rows_without_paths() {
        let columns = std::collections::BTreeMap::from([
            ("person".to_string(), "/person/name".to_string()),
            ("score".to_string(), "/score".to_string()),
        ]);
        let frame = parse_granted_tabular_bytes(
            "selected.json",
            br#"{"data":[{"person":{"name":"Ada"},"score":8}]}"#,
            BrowserTabularMapping {
                json_row_pointer: Some("/data"),
                json_column_paths: Some(&columns),
                ..BrowserTabularMapping::default()
            },
        ).expect("granted JSON bytes should select a mapped row");
        assert_eq!(frame.column("person").unwrap().str().unwrap().get(0), Some("Ada"));
        assert_eq!(frame.column("score").unwrap().str().unwrap().get(0), Some("8"));
    }

    #[test]
    fn browser_granted_bytes_reject_unmapped_nested_and_oversized_payloads() {
        let nested = br#"[{"person":{"name":"Ada"}}]"#;
        assert!(parse_granted_tabular_bytes("selected.json", nested, BrowserTabularMapping::default()).is_err());
        assert!(parse_granted_tabular_bytes(
            "selected.xlsm", nested, BrowserTabularMapping::default(),
        ).is_err());
        let oversized = vec![b'x'; DEFAULT_BROWSER_PIPELINE_IMPORT_MAX_BYTES as usize + 1];
        assert!(parse_granted_tabular_bytes(
            "selected.json", &oversized, BrowserTabularMapping::default(),
        ).is_err());
    }

}
