use super::*;

fn seed_clean_repo(root: &std::path::Path) {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    std::fs::create_dir_all(root.join(COMPONENTS_DIR)).expect("components dir");
    std::fs::create_dir_all(root.join("seaglass-ui/src/layout")).expect("layout dir");
    std::fs::create_dir_all(root.join("seaglass-web/src/services")).expect("services dir");
    std::fs::write(
        root.join("seaglass-web/src/components/editor.rs"),
        "use dioxus::prelude::*;\n// web_sys::Element is a comment\nfn view() {}\n",
    )
    .expect("component");
    std::fs::write(
            root.join(ZONE_LAYOUT_FILE),
            "/// transform translate historical note\nlet style = \"left: 1px; top: 2px;\";\nassert!(!style.is_empty());\n",
        )
        .expect("zone");
    std::fs::write(root.join("seaglass-web/src/main.rs"), "fn main() {}\n").expect("main");
    std::fs::write(
        root.join("seaglass-web/src/services/clipboard_service.rs"),
        "pub fn copy() {}\n",
    )
    .expect("clipboard");
}

#[test]
fn accepts_clean_surface() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());

    let check_result = check(temp.path()).expect("check_result");

    assert!(check_result.is_success());
    assert_eq!(check_result.failed_checks(), 0);
    assert_eq!(check_result.checks.len(), 14);
}

#[test]
fn reports_violations_but_ignores_comments() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());
    std::fs::write(
            temp.path().join("seaglass-web/src/components/editor.rs"),
            "// serde_json is allowed in comments\nuse seaglass_pipeline::Pipeline;\nlet _ = serde_json::json!({});\nspawn_local(async {});\n",
        )
        .expect("component violation");

    let check_result = check(temp.path()).expect("check_result");

    assert!(!check_result.is_success());
    assert_eq!(check_result.failed_checks(), 3);
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 2: Serialization (serde_json)" && check.findings.len() == 1
    }));
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 4: spawn_local (use dioxus::prelude::spawn instead)"
            && check.findings.len() == 1
    }));
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 6: Backend coupling (seaglass_pipeline)" && check.findings.len() == 1
    }));
}

#[test]
fn ignores_import_budget_patterns_inside_test_modules() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-web/src/components/editor.rs"),
        "#[cfg(test)]\nmod tests {\n    fn fixture() {\n        let _ = serde_json::json!({});\n        let _ = \"seaglass_nickel::templates\";\n    }\n}\n",
    )
    .expect("test module");

    let check_result = check(temp.path()).expect("check_result");

    assert!(check_result.is_success());
}

#[test]
fn reports_direct_nickel_template_imports() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-web/src/components/editor.rs"),
        "use seaglass_nickel::templates;\nfn view() {}\n",
    )
    .expect("template violation");

    let check_result = check(temp.path()).expect("check_result");

    assert!(!check_result.is_success());
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 14: Nickel templates behind web adapter" && check.findings.len() == 1
    }));
}

#[test]
fn platform_cfg_requires_legitimate_aidev_note() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());
    std::fs::write(
        temp.path().join("seaglass-web/src/components/editor.rs"),
        "#[cfg(target_arch = \"wasm32\")]\nfn wasm_only() {}\n",
    )
    .expect("cfg violation");

    let check_result = check(temp.path()).expect("check_result");
    let cfg_check = check_result
        .checks
        .iter()
        .find(|check| check.name == "Check 11: Platform conditionals (#[cfg(target_arch)])")
        .expect("cfg check");

    assert_eq!(cfg_check.findings.len(), 1);

    std::fs::write(
            temp.path().join("seaglass-web/src/components/editor.rs"),
            "// AIDEV-NOTE: legitimate component cfg for hydration boundary.\n#[cfg(target_arch = \"wasm32\")]\nfn wasm_only() {}\n",
        )
        .expect("cfg allowed");

    let check_result = check(temp.path()).expect("check_result");
    assert!(check_result.is_success());
}

#[test]
fn reports_zone_translate_and_shell_eval() {
    let temp = tempfile::tempdir().expect("tempdir");
    seed_clean_repo(temp.path());
    std::fs::write(
        temp.path().join(ZONE_LAYOUT_FILE),
        "let style = \"transform: translate(1px, 2px);\";\n",
    )
    .expect("zone violation");
    std::fs::write(
        temp.path().join("seaglass-web/src/main.rs"),
        "let _ = js_sys::eval(\"alert(1)\");\n",
    )
    .expect("eval violation");

    let check_result = check(temp.path()).expect("check_result");

    assert!(!check_result.is_success());
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 12: No transform:translate in zone positioning"
            && check.findings.len() == 1
    }));
    assert!(check_result.checks.iter().any(|check| {
        check.name == "Check 13: No js_sys::eval in production shell helpers"
            && check.findings.len() == 1
    }));
}
