/// Framing tag preceding every field's kind label.
const FIELD_KIND_TAG: &[u8] = b"field-kind";
/// Framing tag preceding every field's searchable name.
const FIELD_NAME_TAG: &[u8] = b"field-name";
/// Framing tag preceding every field's encoded value.
const FIELD_VALUE_TAG: &[u8] = b"field-value";

/// Searchable name for one framed identity field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldName(&'static str);

impl FieldName {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    const fn as_str(self) -> &'static str {
        self.0
    }
}

impl From<&'static str> for FieldName {
    fn from(name: &'static str) -> Self {
        Self::new(name)
    }
}

#[derive(Debug, Clone, Copy)]
enum FieldKind {
    String,
    Bytes,
    Boolean,
    UnsignedInteger,
    OptionalString,
    StringSequence,
    StringMap,
}

impl FieldKind {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new framing field kinds must fail compilation until a stable wire label is assigned"
        )
    )]
    const fn as_str(self) -> &'static str {
        match self {
            Self::String => "str",
            Self::Bytes => "bytes",
            Self::Boolean => "bool",
            Self::UnsignedInteger => "u64-le",
            Self::OptionalString => "option-str",
            Self::StringSequence => "sequence-str",
            Self::StringMap => "map-str",
        }
    }
}

/// Pure Seaglass compatibility writer backed by the reviewed shared framing core.
pub struct HashMaterialWriter {
    domain: crate::FingerprintDomain,
    canonicalization: String,
    hasher: content_identity_core::IdentityHasher,
}

impl HashMaterialWriter {
    /// Create a writer using the current Seaglass framed-material policy.
    pub fn new(domain: crate::FingerprintDomain) -> Self {
        Self::with_canonicalization(domain, crate::FRAMED_MATERIAL_CANONICALIZATION)
    }

    /// Create a writer with an explicit Seaglass canonicalization label.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "the closed FingerprintDomain enum and supported Rust lengths satisfy the reviewed core contract"
        )
    )]
    pub fn with_canonicalization(domain: crate::FingerprintDomain, canonicalization: &str) -> Self {
        let core_domain = content_identity_core::Domain::new(domain.as_str())
            .expect("FingerprintDomain labels are fixed, versioned, and content-safe");
        let mut hasher = content_identity_core::IdentityHasher::new(core_domain);
        hasher
            .update_tagged_str(b"canonicalization", canonicalization)
            .expect("Rust string lengths fit the shared u64 framing length");
        Self {
            domain,
            canonicalization: canonicalization.to_string(),
            hasher,
        }
    }

    /// Write a string field through shared tagged length framing.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "Rust string lengths fit the reviewed core u64 framing contract on supported targets"
        )
    )]
    pub fn field_str(&mut self, name: impl Into<FieldName>, value: &str) -> &mut Self {
        self.write_field_descriptor(FieldKind::String, name.into());
        self.hasher
            .update_tagged_str(FIELD_VALUE_TAG, value)
            .expect("Rust string lengths fit the shared u64 framing length");
        self
    }

    /// Write an arbitrary byte field through shared tagged length framing.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "Rust slice lengths fit the reviewed core u64 framing contract on supported targets"
        )
    )]
    pub fn field_bytes(&mut self, name: impl Into<FieldName>, value: &[u8]) -> &mut Self {
        self.write_field_descriptor(FieldKind::Bytes, name.into());
        self.hasher
            .update_tagged_bytes(FIELD_VALUE_TAG, value)
            .expect("Rust slice lengths fit the shared u64 framing length");
        self
    }

    /// Write a boolean field with the shared explicit marker encoding.
    pub fn field_bool(&mut self, name: impl Into<FieldName>, value: bool) -> &mut Self {
        self.write_field_descriptor(FieldKind::Boolean, name.into());
        self.hasher.update_tagged_bool(FIELD_VALUE_TAG, value);
        self
    }

    /// Write a `u64` field with the shared little-endian encoding.
    pub fn field_u64(&mut self, name: impl Into<FieldName>, value: u64) -> &mut Self {
        self.write_field_descriptor(FieldKind::UnsignedInteger, name.into());
        self.hasher.update_tagged_u64_le(FIELD_VALUE_TAG, value);
        self
    }

    /// Write an optional string with shared explicit presence markers.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "Rust optional string lengths fit the reviewed core u64 framing contract"
        )
    )]
    pub fn field_option_str(
        &mut self,
        name: impl Into<FieldName>,
        value: Option<&str>,
    ) -> &mut Self {
        self.write_field_descriptor(FieldKind::OptionalString, name.into());
        self.hasher
            .update_optional_str(FIELD_VALUE_TAG, value)
            .expect("Rust string lengths fit the shared u64 framing length");
        self
    }

    /// Write an ordered string sequence with the shared explicit length encoding.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "Rust sequence and string lengths fit the reviewed core u64 framing contract"
        )
    )]
    pub fn field_sequence_str(&mut self, name: impl Into<FieldName>, values: &[&str]) -> &mut Self {
        self.write_field_descriptor(FieldKind::StringSequence, name.into());
        self.hasher
            .update_ordered_strs(FIELD_VALUE_TAG, values)
            .expect("Rust sequence and string lengths fit shared lengths");
        self
    }

    /// Write a string map after shared deterministic key sorting.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "the compatibility API intentionally rejects duplicate product map keys through the reviewed core"
        )
    )]
    pub fn field_map_str(
        &mut self,
        name: impl Into<FieldName>,
        entries: &[(&str, &str)],
    ) -> &mut Self {
        self.write_field_descriptor(FieldKind::StringMap, name.into());
        self.hasher
            .update_sorted_map(FIELD_VALUE_TAG, entries)
            .expect("Seaglass product maps contain unique keys and fit shared lengths");
        self
    }

    /// Finish the framed material and return Seaglass-owned digest metadata.
    pub fn finish(self) -> crate::DomainSeparatedFingerprint {
        crate::DomainSeparatedFingerprint {
            algorithm: crate::BLAKE3_256_ALGORITHM.to_string(),
            domain: self.domain.as_str().to_string(),
            canonicalization: self.canonicalization,
            digest: self.hasher.finish().to_hex(),
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::no_unwrap,
            reason = "static field descriptors fit the reviewed core u64 framing contract"
        )
    )]
    fn write_field_descriptor(&mut self, kind: FieldKind, name: FieldName) {
        self.hasher
            .update_tagged_str(FIELD_KIND_TAG, kind.as_str())
            .expect("static field kinds fit the shared u64 framing length");
        self.hasher
            .update_tagged_str(FIELD_NAME_TAG, name.as_str())
            .expect("static field names fit the shared u64 framing length");
    }
}
