#[derive(Clone, Copy)]
pub(super) struct StandardEvidenceSpec {
    pub(super) family_id: &'static str,
    pub(super) artifact_paths: &'static [&'static str],
    pub(super) artifact_components: &'static [&'static str],
    pub(super) extra_text_fields: &'static [&'static str],
    pub(super) artifacts_field: &'static str,
    pub(super) link_prefix: &'static str,
    pub(super) sensitive_sentinels: &'static [&'static str],
    pub(super) sensitive_field: &'static str,
    pub(super) has_non_promoting_requirement: bool,
    pub(super) field_error: fn(&'static str) -> super::super::Error,
}

#[derive(Clone, Copy)]
pub(super) struct OwnerIntakeSpec {
    pub(super) artifacts_field: &'static str,
    pub(super) components: &'static [&'static str],
    pub(super) handoff_path: &'static str,
    pub(super) contract_path: &'static str,
    pub(super) field_error: fn(&'static str) -> super::super::Error,
}

#[derive(Clone, Copy)]
pub(crate) struct Expectation {
    pub(super) family_status: &'static str,
    pub(super) status: &'static str,
}

#[cfg(test)]
pub(crate) const READY_PASSING: Expectation = Expectation {
    family_status: "ready",
    status: "passing",
};

pub(super) const NOT_READY_PARTIAL: Expectation = Expectation {
    family_status: "not-ready",
    status: "partial",
};
