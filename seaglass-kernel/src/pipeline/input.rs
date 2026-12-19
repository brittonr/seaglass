const DEFAULT_VERSION: &str = "0.1.0";
const DEFAULT_DESCRIPTION: &str = "Pipeline created with Seaglass";
const DEFAULT_AUTHOR: &str = "Seaglass User";
const DEFAULT_DELIMITER: &str = ",";
const DEFAULT_LOG_LEVEL: &str = "info";
const DEFAULT_BATCH_SIZE_ROWS: u32 = 1_000;
const DEFAULT_MEMORY_LIMIT_MB: u32 = 512;
const DEFAULT_TIMEOUT_SECS: u32 = 300;
const DEFAULT_MAX_ERRORS_COUNT: u32 = 100;
const DEFAULT_MAX_WARNINGS_COUNT: u32 = 1_000;
const UNMATCHED_SUFFIX: &str = ":unmatched";

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize)]
pub enum InputSource {
    #[default]
    Original,
    File,
    Node(NodeId),
    NodeUnmatched(NodeId),
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum InputSourceRepr {
    LegacyString(alloc::string::String),
    Tagged(InputSourceTagged),
}

#[derive(serde::Deserialize)]
enum InputSourceTagged {
    Original,
    File,
    Node(NodeId),
    NodeUnmatched(NodeId),
}

impl InputSourceTagged {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "tagged input conversion moves validated IDs and new wire variants require explicit semantics"
        )
    )]
    fn into_input_source(self) -> InputSource {
        match self {
            Self::Original => InputSource::Original,
            Self::File => InputSource::File,
            Self::Node(node_id) => InputSource::Node(node_id),
            Self::NodeUnmatched(node_id) => InputSource::NodeUnmatched(node_id),
        }
    }
}

impl InputSource {
    pub fn from_string(input: &str) -> Result<Self, NodeIdError> {
        match input {
            "original" => Ok(Self::Original),
            "file" => Ok(Self::File),
            value if value.ends_with(UNMATCHED_SUFFIX) => {
                let node_id = value.strip_suffix(UNMATCHED_SUFFIX).ok_or(NodeIdError)?;
                Ok(Self::NodeUnmatched(NodeId::try_from(node_id)?))
            }
            node_id => Ok(Self::Node(NodeId::try_from(node_id)?)),
        }
    }

    /// Parse an owned legacy selector without cloning its node identifier.
    pub fn from_owned_string(mut input: alloc::string::String) -> Result<Self, NodeIdError> {
        match input.as_str() {
            "original" => Ok(Self::Original),
            "file" => Ok(Self::File),
            value if value.ends_with(UNMATCHED_SUFFIX) => {
                let suffix_start = input.len().checked_sub(UNMATCHED_SUFFIX.len()).ok_or(NodeIdError)?;
                input.truncate(suffix_start);
                Ok(Self::NodeUnmatched(NodeId::try_from(input)?))
            }
            _ => Ok(Self::Node(NodeId::try_from(input)?)),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "legacy input decoding owns validated IDs through non-const string APIs"
        )
    )]
    fn from_compat_string(input: alloc::string::String) -> Result<Self, NodeIdError> {
        match input.as_str() {
            "Original" => Ok(Self::Original),
            "File" => Ok(Self::File),
            _ => Self::from_owned_string(input),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Original => "original",
            Self::File => "file",
            Self::Node(node_id) | Self::NodeUnmatched(node_id) => node_id,
        }
    }

    pub fn display_string(&self) -> alloc::string::String {
        match self {
            Self::NodeUnmatched(node_id) => alloc::format!("{node_id}{UNMATCHED_SUFFIX}"),
            other => alloc::string::String::from(other.as_str()),
        }
    }

    pub fn is_node(&self) -> bool {
        matches!(self, Self::Node(_) | Self::NodeUnmatched(_))
    }

    pub fn get_node_id(&self) -> Option<&str> {
        match self {
            Self::Node(node_id) | Self::NodeUnmatched(node_id) => Some(node_id),
            Self::Original | Self::File => None,
        }
    }

    pub fn is_unmatched(&self) -> bool {
        matches!(self, Self::NodeUnmatched(_))
    }

}

impl<'de> serde::Deserialize<'de> for InputSource {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new compatibility wire forms must fail compilation until their durable mapping is defined"
        )
    )]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let repr = <InputSourceRepr as serde::Deserialize>::deserialize(deserializer)?;
        match repr {
            InputSourceRepr::LegacyString(input) => {
                Self::from_compat_string(input).map_err(serde::de::Error::custom)
            }
            InputSourceRepr::Tagged(tagged) => Ok(tagged.into_input_source()),
        }
    }
}

impl alloc::fmt::Display for InputSource {
    fn fmt(&self, f: &mut alloc::fmt::Formatter<'_>) -> alloc::fmt::Result {
        match self {
            Self::Original => f.write_str("original"),
            Self::File => f.write_str("file"),
            Self::Node(node_id) => f.write_str(node_id.as_str()),
            Self::NodeUnmatched(node_id) => {
                f.write_str(node_id.as_str())?;
                f.write_str(UNMATCHED_SUFFIX)
            }
        }
    }
}
