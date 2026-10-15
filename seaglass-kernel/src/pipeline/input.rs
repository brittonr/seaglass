const DEFAULT_VERSION: &str = "0.1.0";
const DEFAULT_DESCRIPTION: &str = "Pipeline created with Seaglass";
const DEFAULT_AUTHOR: &str = "Seaglass User";
const DEFAULT_DELIMITER: &str = ",";
const DEFAULT_LOG_LEVEL: &str = "info";
const DEFAULT_INPUT_FORMAT: &str = "csv";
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
    Node(alloc::string::String),
    NodeUnmatched(alloc::string::String),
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
    Node(alloc::string::String),
    NodeUnmatched(alloc::string::String),
}

impl InputSourceTagged {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "tagged input conversion moves owned strings and new wire variants require explicit semantics"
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
    pub fn from_string(input: &str) -> Self {
        match input {
            "original" => Self::Original,
            "file" => Self::File,
            value if value.ends_with(UNMATCHED_SUFFIX) => {
                let unmatched_suffix_start = value.len().saturating_sub(UNMATCHED_SUFFIX.len());
                let node_id = &value[..unmatched_suffix_start];
                Self::NodeUnmatched(alloc::string::String::from(node_id))
            }
            node_id => Self::Node(alloc::string::String::from(node_id)),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "legacy input decoding allocates owned identifiers through non-const string APIs"
        )
    )]
    fn from_compat_string(input: &str) -> Self {
        match input {
            "Original" => Self::Original,
            "File" => Self::File,
            other => Self::from_string(other),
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

    pub fn is_valid_node_ref(&self) -> bool {
        match self {
            Self::Node(node_id) | Self::NodeUnmatched(node_id) => node_id.starts_with("node_"),
            Self::Original | Self::File => true,
        }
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
        Ok(match repr {
            InputSourceRepr::LegacyString(input) => Self::from_compat_string(&input),
            InputSourceRepr::Tagged(tagged) => tagged.into_input_source(),
        })
    }
}

impl alloc::fmt::Display for InputSource {
    fn fmt(&self, f: &mut alloc::fmt::Formatter<'_>) -> alloc::fmt::Result {
        f.write_str(&self.display_string())
    }
}
