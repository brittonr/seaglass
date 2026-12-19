use super::{
    JOIN_INPUT_PORT_LABEL, MATCHED_OUTPUT_PORT_LABEL, NodePortRoleFacts, PRIMARY_INPUT_PORT_LABEL,
    PortDirection, PortRole, UNMATCHED_OUTPUT_PORT_LABEL,
};

impl PortRole {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each new built-in role must explicitly declare its endpoint direction"
        )
    )]
    pub const fn direction(self) -> PortDirection {
        match self {
            Self::PrimaryInput | Self::JoinInput => PortDirection::Input,
            Self::MatchedOutput | Self::UnmatchedOutput => PortDirection::Output,
        }
    }

    pub const fn is_input(self) -> bool {
        matches!(self.direction(), PortDirection::Input)
    }

    pub const fn is_output(self) -> bool {
        matches!(self.direction(), PortDirection::Output)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each new built-in role must explicitly declare its durable label"
        )
    )]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PrimaryInput => PRIMARY_INPUT_PORT_LABEL,
            Self::JoinInput => JOIN_INPUT_PORT_LABEL,
            Self::MatchedOutput => MATCHED_OUTPUT_PORT_LABEL,
            Self::UnmatchedOutput => UNMATCHED_OUTPUT_PORT_LABEL,
        }
    }

    /// Decode only built-in roles valid for this endpoint direction.
    pub fn from_label(direction: PortDirection, label: &str) -> Option<Self> {
        match (direction, label) {
            (PortDirection::Input, PRIMARY_INPUT_PORT_LABEL) => Some(Self::PrimaryInput),
            (PortDirection::Input, JOIN_INPUT_PORT_LABEL) => Some(Self::JoinInput),
            (PortDirection::Output, MATCHED_OUTPUT_PORT_LABEL) => Some(Self::MatchedOutput),
            (PortDirection::Output, UNMATCHED_OUTPUT_PORT_LABEL) => Some(Self::UnmatchedOutput),
            _ => None,
        }
    }
}
impl NodePortRoleFacts {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each new built-in role requires an explicit availability fact to remain fail-closed"
        )
    )]
    pub const fn allows(self, role: PortRole) -> bool {
        match role {
            PortRole::PrimaryInput => self.primary_input,
            PortRole::JoinInput => self.join_input,
            PortRole::MatchedOutput => self.matched_output,
            PortRole::UnmatchedOutput => self.unmatched_output,
        }
    }
}
