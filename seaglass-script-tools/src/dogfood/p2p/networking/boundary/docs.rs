use super::*;

pub(super) struct DocText<'a> {
    pub(super) text: &'a str,
    pub(super) name: &'static str,
}

pub(super) fn text(doc: DocText<'_>) -> Result<()> {
    let lowered = doc.text.to_lowercase();
    if !lowered.contains("p2p") {
        return Err(Error::MissingP2pText { name: doc.name });
    }
    if !doc.text.contains(TARGET_BOUNDARY) {
        return Err(Error::MissingTarget { name: doc.name });
    }
    Ok(())
}

pub(super) fn release_rail_profile_delegation(text: &str) -> Result<()> {
    if !text.contains("--profile")
        || !text.contains("readiness-profile")
        || !text.contains("scripts/check-dogfood-readiness-profile.sh")
    {
        return Err(Error::ReleaseRailProfileDelegation);
    }
    Ok(())
}
