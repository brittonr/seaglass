//! Functional core: browser/native download request facts.

/// Unvalidated download request fields supplied by an export shell.
pub struct DownloadRequestInput<'a> {
    pub filename: &'a str,
    pub content: &'a str,
}

/// Validated download request data shared by export shells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
}

impl<'a> DownloadRequest<'a> {
    /// Build a download request from explicit shell-owned facts.
    pub fn new(input: DownloadRequestInput<'a>) -> Result<Self, DownloadRequestError> {
        if input.filename.trim().is_empty() {
            return Err(DownloadRequestError::EmptyFilename);
        }
        if input.content.is_empty() {
            return Err(DownloadRequestError::EmptyContent);
        }
        Ok(Self {
            filename: input.filename,
            content: input.content,
        })
    }
}

/// Pure validation errors for download request shaping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DownloadRequestError {
    #[error("download filename must not be empty")]
    EmptyFilename,
    #[error("download content must not be empty")]
    EmptyContent,
}
