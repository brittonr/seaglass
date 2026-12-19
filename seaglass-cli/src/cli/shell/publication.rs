//! Thin CLI shell for product-owned durable output publication.

/// Publish one CLI output and retain explicit commit-state diagnostics on failure.
pub fn publish(
    path: &std::path::Path,
    bytes: &[u8],
    class: seaglass_platform::output_publication::OutputPublicationClass,
) -> std::io::Result<()> {
    seaglass_platform::output_publication::publish_output(path, bytes, class)
        .map(|receipt| {
            debug_assert!(receipt.parent_synchronized);
            debug_assert_eq!(receipt.payload_bytes, bytes.len());
        })
        .map_err(|error| std::io::Error::new(error.kind, error))
}
