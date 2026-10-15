//! Shared transform registry and plugin limits.
//!
//! These bounds are pure compile-time policy values used by registry metadata,
//! Nickel contracts, plugin templates, and backend-neutral transform registry
//! behavior.

macro_rules! define_u32_limit {
    ($(#[$meta:meta])* $name:ident = $value:literal;) => {
        $(#[$meta])*
        pub const $name: u32 = $value;
    };
}

macro_rules! define_dual_limit {
    ($(#[$meta:meta])* $name:ident, $usize_name:ident = $value:literal;) => {
        $(#[$meta])*
        pub const $name: u32 = $value;

        #[doc = concat!("`usize` view of [`", stringify!($name), "`] for collection capacities and byte-length checks.")]
        pub const $usize_name: usize = $value;
    };
}

define_dual_limit! {
    /// Maximum transformations accepted by a registry inventory.
    MAX_REGISTRY_ENTRIES, MAX_REGISTRY_ENTRIES_USIZE = 512;
}

define_u32_limit! {
    /// Maximum length of a generated or plugin command chain.
    MAX_COMMAND_CHAIN_LENGTH = 256;
}

define_u32_limit! {
    /// Maximum nested plugin command depth.
    MAX_COMMAND_NESTING_DEPTH = 16;
}

define_dual_limit! {
    /// Maximum parameters accepted by one transformation definition.
    MAX_PARAMETERS_PER_TRANSFORMATION, MAX_PARAMETERS_PER_TRANSFORMATION_USIZE = 32;
}

define_u32_limit! {
    /// Maximum batch values passed to one plugin call.
    MAX_BATCH_VALUES_PER_PLUGIN_CALL = 65_536;
}

define_u32_limit! {
    /// Maximum entries emitted in generated contract output.
    MAX_CONTRACT_OUTPUT_ENTRIES = 512;
}

define_dual_limit! {
    /// Maximum UTF-8 byte length for a transformation name.
    MAX_TRANSFORMATION_NAME_BYTES, MAX_TRANSFORMATION_NAME_BYTES_USIZE = 128;
}

define_dual_limit! {
    /// Maximum UTF-8 byte length for a column name.
    MAX_COLUMN_NAME_BYTES, MAX_COLUMN_NAME_BYTES_USIZE = 256;
}

const _: () = {
    assert!(MAX_REGISTRY_ENTRIES >= 64);
    assert!(MAX_REGISTRY_ENTRIES_USIZE >= 64);
    assert!(MAX_COMMAND_CHAIN_LENGTH >= 2);
    assert!(MAX_COMMAND_NESTING_DEPTH >= 2);
    assert!(MAX_PARAMETERS_PER_TRANSFORMATION >= 1);
    assert!(MAX_PARAMETERS_PER_TRANSFORMATION_USIZE >= 1);
    assert!(MAX_CONTRACT_OUTPUT_ENTRIES >= MAX_REGISTRY_ENTRIES);
    assert!(MAX_TRANSFORMATION_NAME_BYTES > 0);
    assert!(MAX_TRANSFORMATION_NAME_BYTES_USIZE > 0);
    assert!(MAX_COLUMN_NAME_BYTES > 0);
    assert!(MAX_COLUMN_NAME_BYTES_USIZE > 0);
};
