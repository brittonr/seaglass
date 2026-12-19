//! Mapping transformation bridge — depends on core::mapping module.

pub mod export;
pub mod mapping;
pub mod nickel_export;

pub mod generic_export_owner {
    pub use super::export::{
        build_transformations_from_mappings, format_import_result,
        generate_mapping_collection_nickel, generate_mapping_collection_nickel_at,
        transformation_to_mapping_rule,
    };
}

pub mod mapping_conversion_owner {
    pub use super::mapping::register_mapping_transformations;
}

pub mod nickel_export_owner {
    pub use super::nickel_export::generate_export_nickel;
}

pub use export::{
    build_transformations_from_mappings, format_import_result, generate_mapping_collection_nickel,
    transformation_to_mapping_rule,
};
pub use mapping::register_mapping_transformations;
pub use nickel_export::generate_export_nickel;
