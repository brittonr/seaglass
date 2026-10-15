pub(crate) const SENSITIVE_DEPLOYMENT_TOPOLOGY_SENTINELS: &[&str] = &[
    "RAW_TOPOLOGY",
    "BEGIN PRIVATE KEY",
    "PRIVATE_OPERATOR_IDENTITY",
    "customer-topology-unredacted",
    "unredacted-topology-export",
    "PRODUCTION_SECRET",
];
pub(crate) const SENSITIVE_TRUST_BOUNDARIES_SENTINELS: &[&str] = &[
    "RAW_SECRET",
    "BEGIN PRIVATE KEY",
    "RAW_AUTHORITY_EXPORT",
    "RAW_IDP_CONFIG",
    "customer-record-unredacted",
    "unredacted-authority-material",
    "PRIVATE_OPERATOR_IDENTITY",
];
pub(crate) const RAW_AUTHORITY_SENTINELS: &[&str] = &[
    "RAW_SECRET",
    "BEGIN PRIVATE KEY",
    "customer-record-unredacted",
    "unredacted-authority-material",
];
pub(crate) const SENSITIVE_TELEMETRY_SENTINELS: &[&str] = &[
    "RAW_PRODUCTION_LOG",
    "RAW_TRACE_PAYLOAD",
    "customer-record-unredacted",
    "unredacted-telemetry",
];
pub(crate) const PRIVATE_INCIDENT_SENTINELS: &[&str] = &[
    "RAW_PAGER_ROTATION",
    "PERSONAL_PHONE",
    "customer-incident-transcript-unredacted",
    "unredacted-incident-export",
];
pub(crate) const SENSITIVE_BACKUP_RESTORE_DR_SENTINELS: &[&str] = &[
    "RAW_BACKUP_LOCATION",
    "ENCRYPTION_KEY",
    "RESTORE_SECRET",
    "customer-backup-export-unredacted",
    "unredacted-dr-account-export",
];
pub(crate) const SENSITIVE_ROLLBACK_UPGRADE_MIGRATIONS_SENTINELS: &[&str] = &[
    "RAW_MIGRATION_LOG",
    "ROLLBACK_SECRET",
    "customer-migration-export-unredacted",
    "unredacted-migration-account-export",
];
pub(crate) const SENSITIVE_CAPACITY_PERFORMANCE_LOAD_SENTINELS: &[&str] = &[
    "RAW_LOAD_LOG",
    "RAW_PERFORMANCE_TRACE",
    "customer-load-export-unredacted",
    "unredacted-capacity-account-export",
    "PRODUCTION_SECRET",
];
pub(crate) const SENSITIVE_RELEASE_CRITERIA_SENTINELS: &[&str] = &[
    "RAW_SIGNOFF",
    "PRIVATE_APPROVER",
    "customer-release-context-unredacted",
    "unredacted-release-monitoring-export",
    "PRODUCTION_SECRET",
];
pub(crate) const SENSITIVE_CUSTOMER_SUPPORT_HANDOFF_SENTINELS: &[&str] = &[
    "PRIVATE_SUPPORT_CONTACT",
    "RAW_CUSTOMER_ESCALATION",
    "customer-known-issue-unredacted",
    "unredacted-support-handoff-export",
    "PRODUCTION_SECRET",
];
