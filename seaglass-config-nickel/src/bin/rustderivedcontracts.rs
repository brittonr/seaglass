#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
const CHECK_FLAG: &str = "--check";
const DOMAIN_FLAG: &str = "--domain";
const MAX_GENERATED_CONTRACT_ARTIFACTS: usize = 16;

#[derive(Debug, PartialEq, Eq)]
struct GeneratorOptions {
    is_check_only: bool,
    domain_id: Option<String>,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "generator CLI shell owns process arguments and temporary-directory discovery"
    )
)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = parse_options(std::env::args().skip(1)).map_err(|message| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid rust-derived contract generation command: {message}"),
        )
    })?;
    let artifacts = artifacts_for_options(&options)?;
    assert!(!artifacts.is_empty(), "contract artifacts must exist");
    assert!(
        artifacts.len() <= MAX_GENERATED_CONTRACT_ARTIFACTS,
        "contract artifacts remain bounded"
    );

    if options.is_check_only {
        let temp_dir = std::env::temp_dir().join(format!(
            "seaglass-rust-derived-contracts-{}",
            std::process::id()
        ));
        if temp_dir.exists() {
            std::fs::remove_dir_all(&temp_dir)?;
        }
        std::fs::create_dir_all(&temp_dir)?;
        let result = check_artifacts(&artifacts, &temp_dir);
        let cleanup = std::fs::remove_dir_all(&temp_dir);
        result?;
        cleanup?;
        return Ok(());
    }

    for (path, content) in artifacts {
        write_artifact(std::path::Path::new(&path), &content)?;
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "pure option parser returns structured errors while caller-owned tests assert outcomes"
    )
)]
fn parse_options(args: impl IntoIterator<Item = String>) -> Result<GeneratorOptions, String> {
    let mut options = GeneratorOptions {
        is_check_only: false,
        domain_id: None,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            CHECK_FLAG => options.is_check_only = true,
            DOMAIN_FLAG => {
                if options.domain_id.is_some() {
                    return Err("--domain was provided more than once".to_string());
                }
                let Some(domain_id) = args.next() else {
                    return Err("--domain requires a domain id".to_string());
                };
                if domain_id.starts_with("--") {
                    return Err("--domain requires a domain id before the next flag".to_string());
                }
                options.domain_id = Some(domain_id);
            }
            unknown => {
                return Err(format!("unsupported argument `{unknown}`"));
            }
        }
    }
    Ok(options)
}

fn artifacts_for_options(
    options: &GeneratorOptions,
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    if let Some(domain_id) = &options.domain_id {
        return Ok(
            seaglass_config_nickel::derivation::generated_contract_artifacts_for_domain(domain_id)?,
        );
    }
    Ok(seaglass_config_nickel::derivation::generated_contract_artifacts())
}

fn check_artifacts(
    artifacts: &[(String, String)],
    temp_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    assert!(!artifacts.is_empty(), "check mode must receive artifacts");
    assert!(
        temp_dir.is_absolute(),
        "temporary check directory must be absolute"
    );
    let mut stale = Vec::with_capacity(artifacts.len());
    for (path, expected) in artifacts {
        let temp_path = temp_dir.join(path);
        write_artifact(&temp_path, expected)?;
        let regenerated = std::fs::read_to_string(&temp_path)?;
        let actual = std::fs::read_to_string(path).unwrap_or_default();
        if actual != regenerated {
            stale.push(path.clone());
        }
    }
    if stale.is_empty() {
        return Ok(());
    }
    eprintln!("stale rust-derived Nickel contract artifacts:");
    for path in stale {
        eprintln!("  {path}");
    }
    Err("refresh generated rust-derived Nickel contracts".into())
}

fn write_artifact(path: &std::path::Path, content: &str) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(std::path::PathBuf::from(path), content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECEIPT_DOMAIN_ID: &str = "receipt";

    #[test]
    fn parse_options_accepts_check_and_domain() {
        let args = vec![
            CHECK_FLAG.to_string(),
            DOMAIN_FLAG.to_string(),
            RECEIPT_DOMAIN_ID.to_string(),
        ];
        let parsed = parse_options(args).expect("valid check/domain args must parse");

        assert!(parsed.is_check_only);
        assert_eq!(parsed.domain_id.as_deref(), Some(RECEIPT_DOMAIN_ID));
    }

    #[test]
    fn parse_options_rejects_missing_domain_id() {
        let args = vec![DOMAIN_FLAG.to_string(), CHECK_FLAG.to_string()];
        let error = parse_options(args).expect_err("missing domain id must fail");

        assert!(error.contains(DOMAIN_FLAG));
    }
}
