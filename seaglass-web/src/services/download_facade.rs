//! Download facade — components call these instead of FileDownloadService directly.
//!
//! Imperative shell: wraps all file download operations.

use super::browser_platform::{
    download_csv_with, download_nickel_with, download_text_with, BrowserDownloadSink, DownloadError,
};

#[derive(Clone, Copy)]
pub struct DownloadRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
}

pub fn download_csv(request: DownloadRequest<'_>) -> Result<(), DownloadError> {
    download_csv_with(&BrowserDownloadSink, request.content, request.filename)
}

pub fn download_nickel(request: DownloadRequest<'_>) -> Result<(), DownloadError> {
    download_nickel_with(&BrowserDownloadSink, request.content, request.filename)
}

pub fn download_text(request: DownloadRequest<'_>) -> Result<(), DownloadError> {
    download_text_with(&BrowserDownloadSink, request.content, request.filename)
}
