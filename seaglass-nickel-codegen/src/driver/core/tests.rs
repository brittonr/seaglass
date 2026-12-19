#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&serde_json::Value]) -> Vec<String> {
        items
            .iter()
            .map(|item| value_str(&item["name"], "name").to_string())
            .collect()
    }

    #[test]
    fn output_target_plan_records_web_asset_targets_before_writes() {
        let config_dir = std::path::Path::new("/workspace/seaglass-config-nickel/src/configs");
        let contracts_dir = std::path::Path::new("/workspace/seaglass-config-nickel/src/contracts");
        let rust_output_dir = std::path::Path::new("/workspace/seaglass-constants/src/generated");
        let theme_output = std::path::Path::new("/workspace/seaglass-web/src/theme.ncl");
        let css_output = std::path::Path::new("/workspace/seaglass-web/src/generated_vars.css");

        let plan = match build_output_target_plan(OutputTargetPlanRequest {
            config_dir,
            contracts_dir,
            rust_output_dir,
            theme_output,
            css_output,
        }) {
            Ok(plan) => plan,
            Err(error) => panic!("expected output target plan: {error}"),
        };

        assert_eq!(plan.targets.len(), REQUIRED_OUTPUT_TARGET_FAMILIES.len());
        let theme_target = match plan.target_for(OutputTargetFamily::ThemeNickel) {
            Some(target) => target,
            None => panic!("theme Nickel target missing"),
        };
        assert_eq!(theme_target.output_path, Some(theme_output));
        assert_eq!(theme_target.owner, "seaglass-web generated theme Nickel");

        let css_target = match plan.target_for(OutputTargetFamily::CssVariables) {
            Some(target) => target,
            None => panic!("CSS variables target missing"),
        };
        assert_eq!(css_target.output_path, Some(css_output));
        assert_eq!(css_target.owner, "seaglass-web generated CSS variables");
    }

    #[test]
    fn output_target_plan_rejects_empty_css_output_path() {
        let config_dir = std::path::Path::new("/workspace/seaglass-config-nickel/src/configs");
        let contracts_dir = std::path::Path::new("/workspace/seaglass-config-nickel/src/contracts");
        let rust_output_dir = std::path::Path::new("/workspace/seaglass-constants/src/generated");
        let theme_output = std::path::Path::new("/workspace/seaglass-web/src/theme.ncl");
        let css_output = std::path::Path::new("");

        let error = match build_output_target_plan(OutputTargetPlanRequest {
            config_dir,
            contracts_dir,
            rust_output_dir,
            theme_output,
            css_output,
        }) {
            Ok(_) => panic!("empty CSS output path should fail"),
            Err(error) => error,
        };

        assert_eq!(error, "CSS variables output path is empty");
    }

    #[test]
    fn contract_import_paths_include_config_and_contract_parents() {
        let config_path = std::path::Path::new("/workspace/configs/colors.ncl");
        let contract_path = std::path::Path::new("/workspace/contracts/colors_config.ncl");

        let import_paths = contract_import_paths(config_path, contract_path);

        assert_eq!(
            import_paths,
            [
                std::ffi::OsString::from("/workspace/configs"),
                std::ffi::OsString::from("/workspace/contracts"),
            ]
        );
    }

    #[test]
    fn contract_import_paths_reject_duplicate_parent_entries() {
        let config_path = std::path::Path::new("/workspace/shared/colors.ncl");
        let contract_path = std::path::Path::new("/workspace/shared/colors_config.ncl");

        let import_paths = contract_import_paths(config_path, contract_path);

        assert_eq!(
            import_paths,
            [std::ffi::OsString::from("/workspace/shared")]
        );
    }

    #[test]
    fn canonical_object_arrays_sort_by_documented_keys() {
        let input = serde_json::json!([
            { "category": "Text", "name": "URL", "pattern": "https" },
            { "category": "Numbers", "name": "Integer", "pattern": "-?\\d+" },
            { "category": "Numbers", "name": "Currency", "pattern": "\\$" }
        ]);

        let sorted = canonical_array_items(&input, "patterns", &["category", "name", "pattern"]);

        assert_eq!(names(&sorted), ["Currency", "Integer", "URL"]);
    }

    #[test]
    fn canonical_string_arrays_sort_values_before_codegen() {
        let input = serde_json::json!(["Sales", "Engineering", "Finance"]);

        let sorted = canonical_string_items(&input, "departments");

        assert_eq!(sorted, ["Engineering", "Finance", "Sales"]);
    }
}
