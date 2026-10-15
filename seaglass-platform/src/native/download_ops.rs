//! Native download shell for the platform adapter.

use seaglass_platform_core::{download::payload::DownloadPayloadPlan, PlatformError};

/// Save an already-planned download payload through the native file adapter boundary.
pub fn download_payload(plan: &DownloadPayloadPlan) -> Result<(), PlatformError> {
    super::file_ops::save_file(&plan.safe_filename, &plan.bytes)
}
