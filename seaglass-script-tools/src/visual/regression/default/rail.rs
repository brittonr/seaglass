#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Valid,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("visual capture metadata invalid: {diagnostics}")]
    InvalidVisualMetadata { diagnostics: String },
}

type Result<T> = std::result::Result<T, Error>;

pub fn run_check(_repo_root: &std::path::Path) -> Result<Outcome> {
    validate_visual_capture_inventory()?;
    println!("visual capture metadata inventory valid (browser captures and baseline refresh not run)");
    Ok(Outcome::Valid)
}

fn validate_visual_capture_inventory() -> Result<()> {
    crate::visual::regression::ergonomics::validate_capture_facts(
        crate::visual::regression::ergonomics::VISUAL_CAPTURE_FACTS,
    )
    .map_err(|diagnostics| Error::InvalidVisualMetadata {
        diagnostics: diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "),
    })
}
