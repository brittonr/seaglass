#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_mapping::transform_generator::{
    TransformGenerator, TransformGeneratorError, TransformationFactoryFn,
};
use seaglass_mapping_runtime::transform_generator as owner;
use seaglass_types::mapping_schema::FieldMapping;
use seaglass_types::pipeline::Transformation;

#[test]
fn compatibility_facade_exports_owner_generator_symbols() {
    assert_legacy_generator_signature(TransformGenerator::generate_transformation);
    assert_owner_generator_signature(owner::TransformGenerator::generate_transformation);
    assert_factory_type::<TransformationFactoryFn>();
}

fn assert_legacy_generator_signature(
    _generate: fn(&FieldMapping) -> Result<Transformation, TransformGeneratorError>,
) {
}

fn assert_owner_generator_signature(
    _generate: fn(&FieldMapping) -> Result<Transformation, owner::TransformGeneratorError>,
) {
}

fn assert_factory_type<T>() {
    assert!(std::mem::size_of::<T>() > 0);
}

#[test]
fn compatibility_facade_exposes_negative_error_variant() {
    let error = TransformGeneratorError::InvalidOutputMode("   ".to_string());

    assert!(error.to_string().contains("Invalid output mode"));
}
