//! The finite value domain of the supported fragment.
//!
//! Every value an evaluation can produce already occurs in a supplied snapshot,
//! a rule constant, or an input row reference, so the domain is finite and
//! fixed before evaluation starts.

/// Column type of a declared relation. Discriminants are the canonical
/// encoding tags used by [`crate::digest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[repr(u8)]
pub enum ValueType {
    /// Signed 64-bit integer.
    Int = 2,
    /// UTF-8 text compared byte for byte.
    Text = 3,
    /// Boolean.
    Bool = 4,
    /// Reference to one input row occurrence. Never supplied by snapshots;
    /// bound only through an atom's record variable.
    Record = 5,
}

/// Identity of one input row occurrence: the input relation's position in the
/// program's input list and the row's position in the supplied snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct RecordId {
    /// Index of the input relation in `Program::inputs`.
    pub input: u32,
    /// Zero-based row position in the supplied snapshot.
    pub position: u32,
}

/// One cell or rule constant.
///
/// Equality is structural and typed: values of different types never compare
/// equal, and the fragment's type check rejects rules that would compare them.
/// `Null` and `Unavailable` are not domain values: they never bind a variable,
/// never satisfy a constant or join position, and never appear in a derived
/// tuple. `Null` is a known absent value; `Unavailable` means the backend could
/// not provide the value, so a rule that reads it cannot be decided.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub enum Value {
    /// Known absent value.
    Null,
    /// The backend could not supply this value.
    Unavailable,
    /// Integer value.
    Int(i64),
    /// Text value.
    Text(std::sync::Arc<str>),
    /// Boolean value.
    Bool(bool),
    /// Input row occurrence reference.
    Record(RecordId),
}

impl Value {
    /// Build a text value.
    pub fn text(text: &str) -> Self {
        Self::Text(std::sync::Arc::from(text))
    }

    /// The value's type, or `None` for `Null` and `Unavailable`.
    pub const fn value_type(&self) -> Option<ValueType> {
        match self {
            Self::Null | Self::Unavailable => None,
            Self::Int(_) => Some(ValueType::Int),
            Self::Text(_) => Some(ValueType::Text),
            Self::Bool(_) => Some(ValueType::Bool),
            Self::Record(_) => Some(ValueType::Record),
        }
    }

    /// Whether the value can bind a variable or satisfy a join position.
    pub const fn is_matchable(&self) -> bool {
        self.value_type().is_some()
    }

    /// Whether a cell of this value is admissible in a column of `column`.
    pub(crate) fn fits_column(&self, column: ValueType) -> bool {
        self.value_type().is_none_or(|found| found == column)
    }

    /// Bytes retained on the heap by this value beyond its inline size.
    pub(crate) fn heap_bytes(&self) -> u64 {
        match self {
            Self::Text(text) => (text.len() as u64).saturating_add(ARC_HEADER_BYTES),
            Self::Null | Self::Unavailable | Self::Int(_) | Self::Bool(_) | Self::Record(_) => 0,
        }
    }
}

/// Reference-count header bytes of one `Arc<str>` allocation.
const ARC_HEADER_BYTES: u64 = 16;
