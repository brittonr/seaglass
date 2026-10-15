#[test]
fn default_domain_plan_is_valid() {
    let domains = super::defaults();

    super::validate(&domains).expect("default domains valid");
}

#[test]
fn domain_plan_rejects_missing_domain() {
    let mut domains = super::defaults();
    domains.retain(|domain| domain.domain != super::Domain::Matrix);

    let error = super::validate(&domains).expect_err("missing matrix");

    assert!(error.contains("missing connector readiness domain"));
}

#[test]
fn domain_plan_rejects_duplicate_domain() {
    let mut domains = super::defaults();
    domains.push(super::Spec {
        domain: super::Domain::Catalog,
        label: "duplicate catalog",
        script: "scripts/check-production-connector-catalog-fixture.sh",
    });

    let error = super::validate(&domains).expect_err("duplicate catalog");

    assert!(error.contains("duplicate connector readiness domain"));
}

#[test]
fn domain_plan_rejects_empty_script() {
    let mut domains = super::defaults();
    domains[0].script = "";

    let error = super::validate(&domains).expect_err("empty script");

    assert!(error.contains("missing script"));
}
