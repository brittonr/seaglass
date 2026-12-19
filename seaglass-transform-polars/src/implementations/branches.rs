//! Functional core: pure conditional transformation logic

use crate::registry::*;
use polars::prelude::*;
type SchemaError = seaglass_types::errors::SchemaError;
type HashMap<K, V> = std::collections::HashMap<K, V>;

fn reject_blank_condition(params: &HashMap<String, String>) -> Result<(), ParamValidationError> {
    if params
        .get("condition")
        .is_some_and(|condition| condition.trim().is_empty())
    {
        return Err(ParamValidationError::InvalidParameter {
            parameter: "condition".to_string(),
            message: "must not be blank".to_string(),
        });
    }
    Ok(())
}

fn reject_unknown_branch_params(
    params: &HashMap<String, String>,
    allowed: &[&str],
) -> Result<(), ParamValidationError> {
    if let Some(key) = params
        .keys()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        return Err(ParamValidationError::InvalidParameter {
            parameter: key.clone(),
            message: "unknown parameter".to_string(),
        });
    }
    Ok(())
}

// ConditionalReplace transformation - replace values based on conditions
include!("branches/replace.rs");
include!("branches/transform.rs");
include!("branches/cast.rs");
include!("branches/null.rs");

/// Build all Polars-backed conditional transformations in deterministic registration order.
pub fn conditional_transformations() -> Vec<(&'static str, crate::registry::BoxedTransformation)> {
    vec![
        (
            "ConditionalReplace",
            Box::new(ConditionalReplaceTransformation),
        ),
        (
            "ConditionalTransform",
            Box::new(ConditionalTransformTransformation),
        ),
        ("ConditionalCast", Box::new(ConditionalCastTransformation)),
        ("ConditionalNull", Box::new(ConditionalNullTransformation)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditional_transform_rejects_a_blank_inner_name() {
        let error = ConditionalTransformTransformation
            .validate_params(&HashMap::from([
                ("condition".to_string(), "x > 0".to_string()),
                ("transformation".to_string(), " ".to_string()),
            ]))
            .expect_err("blank inner transformation name is rejected");
        assert!(error.to_string().contains("transformation"), "{error}");
    }

    #[test]
    fn conditional_transform_rejects_whole_frame_inner_steps() {
        for name in [
            "Filter",
            "Sort",
            "Deduplicate",
            "Export",
            "SqlQuery",
            "Aggregate",
            "ComputedColumn",
            "Join",
            "ConditionalSplit",
            "Sum",
            "Count",
            "Average",
            "Min",
            "Max",
            "GroupBy",
            "RenameColumn",
            "RemoveColumn",
            "ReorderColumns",
            "Mapping",
            "ValueMap",
        ] {
            let params = HashMap::from([
                ("condition".to_string(), "x > 0".to_string()),
                ("transformation".to_string(), name.to_string()),
            ]);
            let error = ConditionalTransformTransformation
                .validate_params(&params)
                .expect_err("a frame-shaping inner transformation is refused");
            assert!(
                error.to_string().contains("cannot run inside ConditionalTransform"),
                "{name}: {error}"
            );
            let error = ConditionalTransformTransformation
                .execute(&TransformationArgs {
                    column: "x".to_string(),
                    params,
                    where_clause: None,
                })
                .expect_err("execution also refuses a frame-shaping inner transformation");
            assert!(
                error.to_string().contains("cannot run inside ConditionalTransform"),
                "{name}: {error}"
            );
        }
        assert!(
            ConditionalTransformTransformation
                .validate_params(&HashMap::from([
                    ("condition".to_string(), "x > 0".to_string()),
                    ("transformation".to_string(), "UpperCase".to_string()),
                ]))
                .is_ok(),
            "a column transformation remains valid"
        );
    }

    #[test]
    fn conditional_transformations_reject_blank_conditions() {
        let cases: [(&str, &dyn TransformationDefinition, HashMap<String, String>); 4] = [
            (
                "ConditionalReplace",
                &ConditionalReplaceTransformation,
                HashMap::from([
                    ("condition".to_string(), " ".to_string()),
                    ("if_true".to_string(), "yes".to_string()),
                    ("if_false".to_string(), "no".to_string()),
                ]),
            ),
            (
                "ConditionalTransform",
                &ConditionalTransformTransformation,
                HashMap::from([
                    ("condition".to_string(), " ".to_string()),
                    ("transformation".to_string(), "UpperCase".to_string()),
                ]),
            ),
            (
                "ConditionalCast",
                &ConditionalCastTransformation,
                HashMap::from([
                    ("condition".to_string(), " ".to_string()),
                    ("to_type".to_string(), "string".to_string()),
                ]),
            ),
            (
                "ConditionalNull",
                &ConditionalNullTransformation,
                HashMap::from([("condition".to_string(), " ".to_string())]),
            ),
        ];
        for (name, transformation, params) in cases {
            let error = transformation
                .validate_params(&params)
                .expect_err("blank condition is rejected");
            assert!(error.to_string().contains("condition"), "{name}: {error}");
        }
    }

    #[test]
    fn conditional_transformations_reject_unknown_params() {
        let cases: Vec<(&str, Box<dyn TransformationDefinition>, HashMap<String, String>)> = vec![
            (
                "ConditionalReplace",
                Box::new(ConditionalReplaceTransformation),
                HashMap::from([
                    ("condition".to_string(), "x > 0".to_string()),
                    ("if_true".to_string(), "yes".to_string()),
                    ("if_false".to_string(), "no".to_string()),
                ]),
            ),
            (
                "ConditionalTransform",
                Box::new(ConditionalTransformTransformation),
                HashMap::from([
                    ("condition".to_string(), "x > 0".to_string()),
                    ("transformation".to_string(), "UpperCase".to_string()),
                ]),
            ),
            (
                "ConditionalCast",
                Box::new(ConditionalCastTransformation),
                HashMap::from([
                    ("condition".to_string(), "x > 0".to_string()),
                    ("to_type".to_string(), "string".to_string()),
                ]),
            ),
            (
                "ConditionalNull",
                Box::new(ConditionalNullTransformation),
                HashMap::from([("condition".to_string(), "x > 0".to_string())]),
            ),
        ];
        for (name, transformation, mut params) in cases {
            params.insert("bogus".to_string(), "1".to_string());
            let error = transformation
                .validate_params(&params)
                .expect_err("unknown parameter is rejected");
            assert!(error.to_string().contains("bogus"), "{name}: {error}");
        }
    }
}
