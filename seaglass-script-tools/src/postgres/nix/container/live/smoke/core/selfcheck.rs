use super::*;

pub(super) struct MarkerCheck<'a> {
    pub(super) haystack: &'a str,
    pub(super) needle: &'a str,
}

pub(super) fn run() -> Result<()> {
    debug_assert!(!POSTGRES_SCHEMA.is_empty());
    debug_assert!(!POSTGRES_TABLE.is_empty());
    let image = assets::image_expression("path:/repo");
    debug_assert!(image.contains("dockerTools.streamLayeredImage"));
    require_marker(MarkerCheck {
        haystack: &image,
        needle: "dockerTools.streamLayeredImage",
    })?;
    require_marker(MarkerCheck {
        haystack: &image,
        needle: "postgresql_17",
    })?;
    require_marker(MarkerCheck {
        haystack: &image,
        needle: "ssl=on",
    })?;
    require_marker(MarkerCheck {
        haystack: &image,
        needle: "hostssl all all all scram-sha-256",
    })?;
    let readme = assets::readme();
    debug_assert!(readme.contains("production_supported=false"));
    require_marker(MarkerCheck {
        haystack: &readme,
        needle: "production_supported=false",
    })?;
    require_marker(MarkerCheck {
        haystack: &readme,
        needle: "eligible_for_promotion=false",
    })?;
    require_marker(MarkerCheck {
        haystack: &assets::seed_sql(),
        needle: POSTGRES_SCHEMA,
    })?;
    require_marker(MarkerCheck {
        haystack: &assets::seed_sql(),
        needle: POSTGRES_TABLE,
    })?;
    Ok(())
}

pub(super) fn require_marker(check: MarkerCheck<'_>) -> Result<()> {
    if check.haystack.contains(check.needle) {
        Ok(())
    } else {
        Err(RailError::Message(format!(
            "self-test missing marker: {}",
            check.needle
        )))
    }
}
