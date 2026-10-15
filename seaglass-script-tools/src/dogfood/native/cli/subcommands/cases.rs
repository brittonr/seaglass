use super::*;

pub(super) fn run(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    run_templates(repo_root, temp_dir)?;
    run_validation_case(repo_root, temp_dir)?;
    run_conversions(repo_root, temp_dir)?;
    run_listing(repo_root, temp_dir)?;
    run_contracts(repo_root, temp_dir)?;
    run_stdio_conversion_case(repo_root, temp_dir)
}

fn run_templates(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let basic = TemplateCase {
        template: "basic",
        output: "basic.ncl",
    };
    let composed = TemplateCase {
        template: "composed",
        output: "composed.ncl",
    };
    let parameterized = TemplateCase {
        template: "parameterized",
        output: "parameterized.ncl",
    };
    let new_basic = run_template_case(repo_root, temp_dir, basic)?;
    let new_composed = run_template_case(repo_root, temp_dir, composed)?;
    let new_parameterized = run_template_case(repo_root, temp_dir, parameterized)?;
    assert_template_case(temp_dir, basic, &new_basic)?;
    assert_template_case(temp_dir, composed, &new_composed)?;
    assert_template_case(temp_dir, parameterized, &new_parameterized)
}

#[derive(Clone, Copy)]
struct TemplateCase {
    template: &'static str,
    output: &'static str,
}

fn run_template_case(
    repo_root: &std::path::Path,
    temp_dir: &std::path::Path,
    case: TemplateCase,
) -> Result<Output> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!case.template.is_empty());
    debug_assert!(!case.output.is_empty());

    process::invoke(
        repo_root,
        temp_dir,
        &["new", "--template", case.template, "--output", case.output],
    )
}

fn assert_template_case(
    temp_dir: &std::path::Path,
    case: TemplateCase,
    output_text: &Output,
) -> Result<()> {
    debug_assert!(!temp_dir.as_os_str().is_empty());
    debug_assert!(!case.template.is_empty());
    debug_assert!(!case.output.is_empty());

    process::assert_non_empty(&temp_dir.join(case.output))?;
    let expected = format!("Created {} ({} template)", case.output, case.template);
    process::assert_output_contains("new-template", output_text, &expected)
}

fn run_validation_case(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let validate = process::invoke(repo_root, temp_dir, &["validate", "-p", "basic.ncl", "-v"])?;
    process::assert_output_contains(
        "validate-basic",
        &validate,
        "[OK] Pipeline validation successful",
    )?;
    process::assert_output_contains("validate-basic", &validate, "Pipeline details:")
}

fn run_conversions(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    process::invoke(repo_root, temp_dir, &["convert", "basic.ncl", "basic.json"])?;
    process::assert_non_empty(&temp_dir.join("basic.json"))?;
    process::assert_json_pipeline(&temp_dir.join("basic.json"))?;
    let roundtrip = process::invoke(
        repo_root,
        temp_dir,
        &["convert", "basic.json", "basic-roundtrip.ncl"],
    )?;
    process::assert_non_empty(&temp_dir.join("basic-roundtrip.ncl"))?;
    process::assert_output_contains("convert-roundtrip", &roundtrip, "[OK] Converted")
}

fn run_listing(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let list_transformations = process::invoke(repo_root, temp_dir, &["list-transformations"])?;
    let list_alias = process::invoke(repo_root, temp_dir, &["list"])?;
    let ls_alias = process::invoke(repo_root, temp_dir, &["ls"])?;
    process::assert_output_contains(
        "list-transformations",
        &list_transformations,
        "Available Transformations",
    )?;
    process::assert_output_contains("list-transformations", &list_transformations, "Total:")?;
    process::assert_output_contains("list", &list_alias, "Available Transformations")?;
    process::assert_output_contains("ls", &ls_alias, "Available Transformations")
}

fn run_contracts(repo_root: &std::path::Path, temp_dir: &std::path::Path) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let contracts_human = process::invoke(repo_root, temp_dir, &["contracts"])?;
    let contracts_nickel = process::invoke(repo_root, temp_dir, &["contracts", "--nickel"])?;
    let contracts_uppercase = process::invoke(repo_root, temp_dir, &["contracts", "UpperCase"])?;
    process::assert_output_contains(
        "contracts-human",
        &contracts_human,
        "Transformation Parameter Contracts",
    )?;
    process::assert_output_contains("contracts-human", &contracts_human, "UpperCase:")?;
    process::assert_output_contains(
        "contracts-nickel",
        &contracts_nickel,
        "Generated Nickel contracts",
    )?;
    process::assert_output_contains("contracts-nickel", &contracts_nickel, "UpperCase")?;
    process::assert_output_contains(
        "contracts-uppercase",
        &contracts_uppercase,
        "Contract for UpperCase",
    )
}

fn run_stdio_conversion_case(
    repo_root: &std::path::Path,
    temp_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!temp_dir.as_os_str().is_empty());

    let stdout_pipeline = process::invoke(
        repo_root,
        temp_dir,
        &["convert", "basic.ncl", "-", "--to", "json"],
    )?;
    process::write_stdout_pipeline(temp_dir, &stdout_pipeline)?;
    process::assert_output_contains("stdout-convert", &stdout_pipeline, "[OK] Converted")?;
    let stdin_roundtrip = process::invoke_with_stdin(
        repo_root,
        temp_dir,
        &["convert", "-", "stdout-roundtrip.ncl", "--from", "json"],
        &stdout_pipeline.stdout,
    )?;
    process::assert_non_empty(&temp_dir.join("stdout-roundtrip.ncl"))?;
    process::assert_output_contains("stdin-convert", &stdin_roundtrip, "[OK] Converted")
}
