#[cfg(test)]
mod tests {
    use super::*;

    const GENERATED_SCHEMA_CATALOG: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/contracts/generated/schema-catalog.ncl"
    ));

    #[test]
    fn selected_export_jobs_plan_deterministically() {
        let plans = plan_exports(&selected_export_jobs()).expect("selected jobs should plan");

        assert_eq!(plans.len(), selected_export_jobs().len());
        assert_eq!(SCHEMA_CATALOG_JOB_NAME, plans[0].name);
        assert_eq!(SCHEMA_CATALOG_OUTPUT, plans[0].output_path);
        assert_eq!(SCHEMA_CATALOG_DEPS.len(), plans[0].deps.len());
    }

    #[test]
    fn schema_catalog_export_is_fresh() {
        let expected = expected_export_content(SCHEMA_CATALOG_JOB_NAME)
            .expect("schema catalog job should have generated content");

        assert_eq!(GENERATED_SCHEMA_CATALOG, expected);
    }

    #[test]
    fn unsupported_format_is_rejected() {
        let bad = ExportJobFacts {
            format: "yaml",
            ..selected_export_jobs()[0]
        };

        let err = plan_exports(&[bad]).unwrap_err();

        assert_eq!(SCHEMA_CATALOG_JOB_NAME, err.job);
        assert_eq!("format", err.rule);
        assert!(err.message.contains("unsupported"));
    }

    #[test]
    fn unsafe_output_path_is_rejected() {
        let bad = ExportJobFacts {
            output_path: "target/schema-catalog.ncl",
            ..selected_export_jobs()[0]
        };

        let err = plan_exports(&[bad]).unwrap_err();

        assert_eq!(SCHEMA_CATALOG_JOB_NAME, err.job);
        assert_eq!("output_path", err.rule);
        assert!(err.message.contains("outside generated contracts"));
    }

    #[test]
    fn missing_dependencies_are_rejected() {
        let bad = ExportJobFacts {
            deps: &["seaglass-config-nickel/src/inventory.rs"],
            ..selected_export_jobs()[0]
        };

        let err = plan_exports(&[bad]).unwrap_err();

        assert_eq!(SCHEMA_CATALOG_JOB_NAME, err.job);
        assert_eq!("deps", err.rule);
        assert!(err.message.contains("dependencies"));
    }

    #[test]
    fn duplicate_job_names_are_rejected() {
        let jobs = selected_export_jobs();
        let duplicate = jobs[0];

        let err = plan_exports(&[duplicate, duplicate]).unwrap_err();

        assert_eq!(SCHEMA_CATALOG_JOB_NAME, err.job);
        assert_eq!("name", err.rule);
    }

    #[test]
    fn unknown_export_content_job_fails_closed() {
        let err = expected_export_content("missing-job").unwrap_err();

        assert_eq!("missing-job", err.job);
        assert_eq!("unknown-job", err.rule);
    }
}
