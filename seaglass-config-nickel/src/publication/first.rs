const SUPPORTED_FORMAT_NICKEL: &str = "nickel";
const CONTRACT_MODE_SCHEMA_CATALOG: &str = "schema-catalog";
const FRESHNESS_CHECK_ONLY: &str = "check-only";
const GENERATED_OUTPUT_PREFIX: &str = "seaglass-config-nickel/src/contracts/generated/";
const SCHEMA_CATALOG_JOB_NAME: &str = "schema-catalog-index";
const SCHEMA_CATALOG_SOURCE: &str = "seaglass-config-nickel/src/inventory.rs";
const SCHEMA_CATALOG_OUTPUT: &str =
    "seaglass-config-nickel/src/contracts/generated/schema-catalog.ncl";
const SCHEMA_CATALOG_DEPS: &[&str] = &[
    "seaglass-config-nickel/src/contracts/generated/agent-session.ncl",
    "seaglass-config-nickel/src/contracts/generated/mcp.ncl",
    "seaglass-config-nickel/src/contracts/generated/receipt.ncl",
    "seaglass-config-nickel/src/derivation.rs",
];
const MINIMUM_SCHEMA_CATALOG_DEPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportJobFacts {
    pub name: &'static str,
    pub source_path: &'static str,
    pub deps: &'static [&'static str],
    pub format: &'static str,
    pub contract_mode: &'static str,
    pub output_path: &'static str,
    pub freshness_policy: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportPlan {
    pub name: String,
    pub source_path: String,
    pub deps: Vec<String>,
    pub format: String,
    pub contract_mode: String,
    pub output_path: String,
    pub freshness_policy: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportDiagnostic {
    pub job: String,
    pub rule: &'static str,
    pub message: String,
    pub remediation: &'static str,
}

pub fn selected_export_jobs() -> Vec<ExportJobFacts> {
    vec![ExportJobFacts {
        name: SCHEMA_CATALOG_JOB_NAME,
        source_path: SCHEMA_CATALOG_SOURCE,
        deps: SCHEMA_CATALOG_DEPS,
        format: SUPPORTED_FORMAT_NICKEL,
        contract_mode: CONTRACT_MODE_SCHEMA_CATALOG,
        output_path: SCHEMA_CATALOG_OUTPUT,
        freshness_policy: FRESHNESS_CHECK_ONLY,
    }]
}

pub fn plan_exports(jobs: &[ExportJobFacts]) -> Result<Vec<ExportPlan>, ExportDiagnostic> {
    let mut plans = Vec::with_capacity(jobs.len());
    for job in jobs {
        plans.push(plan_export(job)?);
    }
    plans.sort_by(|left, right| left.name.cmp(&right.name));
    reject_duplicate_plan_names(&plans)?;
    Ok(plans)
}

pub fn expected_export_content(job_name: &str) -> Result<String, ExportDiagnostic> {
    if job_name == SCHEMA_CATALOG_JOB_NAME {
        return Ok(crate::inventory::render_schema_contract_catalog());
    }
    Err(diagnostic(
        JobName(job_name),
        ExportRule("unknown-job"),
        "selected export job is not registered",
        ExportRemediation("add the job to selected_export_jobs before checking freshness"),
    ))
}

fn plan_export(job: &ExportJobFacts) -> Result<ExportPlan, ExportDiagnostic> {
    validate_export_job(job)?;
    Ok(ExportPlan {
        name: job.name.to_string(),
        source_path: job.source_path.to_string(),
        deps: sorted_deps(job.deps),
        format: job.format.to_string(),
        contract_mode: job.contract_mode.to_string(),
        output_path: job.output_path.to_string(),
        freshness_policy: job.freshness_policy.to_string(),
    })
}

fn validate_export_job(job: &ExportJobFacts) -> Result<(), ExportDiagnostic> {
    let job_name = JobName(job.name);
    reject_blank(job_name, job.name, ExportRule("name"))?;
    reject_blank(job_name, job.source_path, ExportRule("source_path"))?;
    reject_blank(job_name, job.output_path, ExportRule("output_path"))?;
    reject_blank(job_name, job.contract_mode, ExportRule("contract_mode"))?;
    reject_blank(job_name, job.freshness_policy, ExportRule("freshness_policy"))?;
    reject_unsafe_path(job_name, job.source_path, ExportRule("source_path"))?;
    reject_unsafe_path(job_name, job.output_path, ExportRule("output_path"))?;
    reject_unsafe_deps(job.name, job.deps)?;
    reject_unsupported_format(job)?;
    reject_unsupported_contract_mode(job)?;
    reject_unsupported_freshness_policy(job)?;
    reject_non_generated_output(job)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct JobName<'a>(&'a str);

#[derive(Clone, Copy)]
struct ExportRule(&'static str);

#[derive(Clone, Copy)]
struct ExportRemediation(&'static str);

fn reject_blank(
    job_name: JobName<'_>,
    value: &str,
    field: ExportRule,
) -> Result<(), ExportDiagnostic> {
    if value.trim().is_empty() {
        return Err(diagnostic(
            job_name,
            field,
            format!("{} must not be blank", field.0),
            ExportRemediation("fill every required export job field"),
        ));
    }
    Ok(())
}

fn reject_unsafe_path(
    job_name: JobName<'_>,
    path: &str,
    rule: ExportRule,
) -> Result<(), ExportDiagnostic> {
    if path.starts_with('/') || path.contains("..") || path.contains('\\') {
        return Err(diagnostic(
            job_name,
            rule,
            format!("unsafe repository path: {path}"),
            ExportRemediation("use a repository-relative path without parent traversal"),
        ));
    }
    Ok(())
}

fn reject_unsafe_deps(job_name: &str, deps: &[&str]) -> Result<(), ExportDiagnostic> {
    if deps.len() < MINIMUM_SCHEMA_CATALOG_DEPS {
        return Err(diagnostic(
            JobName(job_name),
            ExportRule("deps"),
            "export job must declare all selected first-slice dependencies",
            ExportRemediation("add source and generated-contract dependencies to the manifest"),
        ));
    }
    for dep in deps {
        reject_blank(JobName(job_name), dep, ExportRule("deps"))?;
        reject_unsafe_path(JobName(job_name), dep, ExportRule("deps"))?;
    }
    Ok(())
}

fn reject_unsupported_format(job: &ExportJobFacts) -> Result<(), ExportDiagnostic> {
    if job.format != SUPPORTED_FORMAT_NICKEL {
        return Err(diagnostic(
            JobName(job.name),
            ExportRule("format"),
            format!("unsupported export format: {}", job.format),
            ExportRemediation("use format = nickel for the selected first slice"),
        ));
    }
    Ok(())
}

fn reject_unsupported_contract_mode(job: &ExportJobFacts) -> Result<(), ExportDiagnostic> {
    if job.contract_mode != CONTRACT_MODE_SCHEMA_CATALOG {
        return Err(diagnostic(
            JobName(job.name),
            ExportRule("contract_mode"),
            format!("unsupported contract mode: {}", job.contract_mode),
            ExportRemediation("use contract_mode = schema-catalog for this export job"),
        ));
    }
    Ok(())
}

fn reject_unsupported_freshness_policy(job: &ExportJobFacts) -> Result<(), ExportDiagnostic> {
    if job.freshness_policy != FRESHNESS_CHECK_ONLY {
        return Err(diagnostic(
            JobName(job.name),
            ExportRule("freshness_policy"),
            format!("unsupported freshness policy: {}", job.freshness_policy),
            ExportRemediation("use check-only until update mode is explicitly implemented"),
        ));
    }
    Ok(())
}

fn reject_non_generated_output(job: &ExportJobFacts) -> Result<(), ExportDiagnostic> {
    if !job.output_path.starts_with(GENERATED_OUTPUT_PREFIX) {
        return Err(diagnostic(
            JobName(job.name),
            ExportRule("output_path"),
            format!("output is outside generated contracts: {}", job.output_path),
            ExportRemediation("write only tracked generated Nickel contract artifacts"),
        ));
    }
    Ok(())
}

fn reject_duplicate_plan_names(plans: &[ExportPlan]) -> Result<(), ExportDiagnostic> {
    let mut previous: Option<&str> = None;
    for plan in plans {
        if let Some(previous_name) = previous {
            if previous_name == plan.name {
                return Err(diagnostic(
                    JobName(&plan.name),
                    ExportRule("name"),
                    "duplicate export job name",
                    ExportRemediation("use a stable unique job name"),
                ));
            }
        }
        previous = Some(&plan.name);
    }
    Ok(())
}

fn sorted_deps(deps: &[&str]) -> Vec<String> {
    let mut sorted: Vec<String> = deps.iter().map(|dep| (*dep).to_string()).collect();
    sorted.sort();
    sorted
}

fn diagnostic(
    job: JobName<'_>,
    rule: ExportRule,
    message: impl Into<String>,
    remediation: ExportRemediation,
) -> ExportDiagnostic {
    ExportDiagnostic {
        job: job.0.to_string(),
        rule: rule.0,
        message: message.into(),
        remediation: remediation.0,
    }
}
