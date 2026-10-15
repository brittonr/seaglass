pub(super) fn validate(text: &str) -> super::Result<()> {
    super::readiness::release_scope(text)
}
