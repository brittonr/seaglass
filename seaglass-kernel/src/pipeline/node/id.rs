/// A nonempty node identifier. The original bytes are retained, including reserved-looking
/// names and colons; source variants determine their own meaning.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(transparent)]
pub struct NodeId(alloc::string::String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeIdError;

impl alloc::fmt::Display for NodeIdError {
    fn fmt(&self, f: &mut alloc::fmt::Formatter<'_>) -> alloc::fmt::Result {
        f.write_str("node id cannot be empty")
    }
}

impl core::error::Error for NodeIdError {}

impl NodeId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> alloc::string::String {
        self.0
    }
}

impl TryFrom<alloc::string::String> for NodeId {
    type Error = NodeIdError;

    fn try_from(value: alloc::string::String) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            Err(NodeIdError)
        } else {
            Ok(Self(value))
        }
    }
}

impl TryFrom<&str> for NodeId {
    type Error = NodeIdError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            Err(NodeIdError)
        } else {
            Ok(Self(alloc::string::String::from(value)))
        }
    }
}

impl<'de> serde::Deserialize<'de> for NodeId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = <alloc::string::String as serde::Deserialize>::deserialize(deserializer)?;
        Self::try_from(value).map_err(serde::de::Error::custom)
    }
}

impl alloc::fmt::Display for NodeId {
    fn fmt(&self, f: &mut alloc::fmt::Formatter<'_>) -> alloc::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::ops::Deref for NodeId {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl core::borrow::Borrow<str> for NodeId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for NodeId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<str> for NodeId {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "PartialEq trait methods cannot be declared const"
        )
    )]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for NodeId {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "PartialEq trait methods cannot be declared const"
        )
    )]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<alloc::string::String> for NodeId {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "PartialEq trait methods cannot be declared const"
        )
    )]
    fn eq(&self, other: &alloc::string::String) -> bool {
        self.as_str() == other
    }
}
