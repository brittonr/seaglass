//! Mapping transformation bridge — depends on core::mapping module.

pub mod export;
pub mod mapping;
pub mod nickel_export;
pub mod validation_nickel_export;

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

pub mod validation_export_owner {
    pub use super::validation_nickel_export::generate_validation_nickel;
}

pub use export::{
    build_transformations_from_mappings, format_import_result, generate_mapping_collection_nickel,
    transformation_to_mapping_rule,
};
pub use mapping::register_mapping_transformations;
pub use nickel_export::generate_export_nickel;
pub use validation_nickel_export::generate_validation_nickel;

#[cfg(test)]
mod owner_export_tests {
    use super::*;
    use seaglass_types::pipeline::validation_item::Validation;

    const REQUIRED_VALIDATION_NAME: &str = "required email";
    const REQUIRED_VALIDATION_EXPR: &str = "email IS NOT NULL";
    const REQUIRED_VALIDATION_MESSAGE: &str = "email is required";

    fn required_email_validation() -> Validation {
        let mut validation = Validation::new(
            REQUIRED_VALIDATION_NAME,
            REQUIRED_VALIDATION_EXPR,
            REQUIRED_VALIDATION_MESSAGE,
        );
        validation.column = Some("email".to_string());
        validation
    }

    #[test]
    fn validation_export_owner_generates_mapping_not_null_helper() {
        let nickel =
            validation_export_owner::generate_validation_nickel(&[required_email_validation()]);

        assert!(nickel.contains("V.mapping_not_null"));
        assert!(nickel.contains("email is required"));
    }

    #[test]
    fn validation_export_owner_excludes_disabled_validation() {
        let mut validation = required_email_validation();
        validation.enabled = false;

        let nickel = validation_export_owner::generate_validation_nickel(&[validation]);

        assert!(!nickel.contains("V.mapping_not_null"));
        assert!(nickel.contains("let V ="));
    }
}
