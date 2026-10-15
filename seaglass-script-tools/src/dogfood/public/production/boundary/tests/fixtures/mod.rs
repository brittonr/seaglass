mod core_json;
mod docs;
mod evidence_a;
mod evidence_b;
mod repo;

#[derive(Clone, Copy)]
pub(crate) struct EvidenceState<'a> {
    pub(crate) family_status: &'a str,
    pub(crate) status: &'a str,
}

pub(crate) const PARTIAL_STATE: EvidenceState<'static> = EvidenceState {
    family_status: "not-ready",
    status: "partial",
};
pub(crate) const PASSING_STATE: EvidenceState<'static> = EvidenceState {
    family_status: "ready",
    status: "passing",
};
pub(crate) const COMPLETE_STATE: EvidenceState<'static> = EvidenceState {
    family_status: "ready",
    status: "complete",
};

pub(crate) use core_json::*;
pub(crate) use docs::*;
pub(crate) use evidence_a::*;
pub(crate) use evidence_b::*;
pub(crate) use repo::*;
