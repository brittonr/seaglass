#[derive(Debug, Default)]
pub(super) struct Draft {
    pub(super) profile: Option<String>,
    pub(super) command: Option<String>,
    pub(super) revision: Option<String>,
    pub(super) exit_status: Option<i32>,
    pub(super) checker: Option<String>,
    pub(super) source_artifacts: Option<Vec<String>>,
    pub(super) non_promoting: Option<bool>,
    pub(super) status: Option<String>,
    pub(super) public_production_claim: Option<bool>,
}

impl Draft {
    pub(super) fn build(self) -> super::Result<super::Receipt> {
        Ok(super::Receipt {
            profile: self.profile.ok_or(super::Error::MissingField {
                field: super::PROFILE_PREFIX,
            })?,
            command: self.command.ok_or(super::Error::MissingField {
                field: super::COMMAND_PREFIX,
            })?,
            revision: self.revision.ok_or(super::Error::MissingField {
                field: super::REVISION_PREFIX,
            })?,
            exit_status: self.exit_status.ok_or(super::Error::MissingField {
                field: super::EXIT_STATUS_PREFIX,
            })?,
            checker: self.checker.ok_or(super::Error::MissingField {
                field: super::CHECKER_PREFIX,
            })?,
            source_artifacts: self.source_artifacts.ok_or(super::Error::MissingField {
                field: super::SOURCE_ARTIFACTS_PREFIX,
            })?,
            non_promoting: self.non_promoting.ok_or(super::Error::MissingField {
                field: super::NON_PROMOTING_PREFIX,
            })?,
            status: self.status.ok_or(super::Error::MissingField {
                field: super::STATUS_PREFIX,
            })?,
            public_production_claim: self.public_production_claim.ok_or(
                super::Error::MissingField {
                    field: super::PUBLIC_PRODUCTION_CLAIM_PREFIX,
                },
            )?,
        })
    }
}
