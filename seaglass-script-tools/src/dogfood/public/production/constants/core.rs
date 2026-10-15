pub(crate) const REQUIRED_RECEIPT_REQUIREMENTS: &[&str] = &[
    "revision",
    "environment",
    "owner",
    "artifact_paths",
    "rollback_context",
];

pub(crate) const REQUIRED_ARTIFACT_FIELDS: &[&str] = &[
    "family_id",
    "status",
    "revision",
    "environment",
    "owner",
    "artifact_paths",
    "rollback_context",
    "captured_at",
];

pub(crate) const REQUIRED_EVIDENCE_FAMILY_IDS: &[&str] = &[
    "sla-support-policy",
    "deployment-topology",
    "trust-boundaries",
    "security-privacy-review",
    "observability",
    "incident-ownership",
    "backup-restore-disaster-recovery",
    "rollback-upgrade-migrations",
    "capacity-performance-load",
    "release-criteria",
    "customer-support-handoff",
];

pub(crate) const NON_PROMOTING_GATES: &[&str] = &[
    "vm-app-matrix",
    "browser-matrix",
    "optional-expensive",
    "p2p-networking",
    "synthetic",
];
