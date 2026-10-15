pub const CONTRACT_SOURCE_PATH: &str = "docs/readiness-boundary-contract.ncl";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Checked(#[from] crate::checked_view::Error),
    #[error("readiness boundary contract mismatch: {field}")]
    Mismatch { field: &'static str },
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct Contract {
    pub profile_guard: SharedProfileGuard,
    pub redaction_policy: SharedRedactionPolicy,
    pub public_non_substitution_inputs: Vec<String>,
    pub release_non_substitution_inputs: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct SharedProfileGuard {
    pub public_production_status: String,
    pub required_by_default: bool,
    pub gate: String,
}

#[derive(Debug, Clone, serde::Deserialize, PartialEq, Eq)]
pub struct SharedRedactionPolicy {
    pub repo_owned_evidence: String,
    pub forbidden_repo_material: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicFacts {
    pub profile_guard: SharedProfileGuard,
    pub redaction_policy: SharedRedactionPolicy,
    pub non_substitution_inputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFacts {
    pub profile_guard: SharedProfileGuard,
    pub redaction_policy: SharedRedactionPolicy,
    pub non_substitution_inputs: Vec<String>,
}

pub fn load_contract(repo_root: &std::path::Path) -> Result<Contract> {
    crate::checked_view::export_nickel_json(repo_root, CONTRACT_SOURCE_PATH).map_err(Error::from)
}

pub fn validate_public(contract: &Contract, facts: &PublicFacts) -> Result<()> {
    validate_profile_guard(contract, &facts.profile_guard)?;
    validate_redaction_policy(contract, &facts.redaction_policy)?;
    if facts.non_substitution_inputs != contract.public_non_substitution_inputs {
        return Err(Error::Mismatch {
            field: "public_non_substitution_inputs",
        });
    }
    Ok(())
}

pub fn validate_release(contract: &Contract, facts: &ReleaseFacts) -> Result<()> {
    validate_profile_guard(contract, &facts.profile_guard)?;
    validate_redaction_policy(contract, &facts.redaction_policy)?;
    if facts.non_substitution_inputs != contract.release_non_substitution_inputs {
        return Err(Error::Mismatch {
            field: "release_non_substitution_inputs",
        });
    }
    Ok(())
}

fn validate_profile_guard(contract: &Contract, facts: &SharedProfileGuard) -> Result<()> {
    if *facts != contract.profile_guard {
        return Err(Error::Mismatch {
            field: "profile_guard",
        });
    }
    Ok(())
}

fn validate_redaction_policy(contract: &Contract, facts: &SharedRedactionPolicy) -> Result<()> {
    if *facts != contract.redaction_policy {
        return Err(Error::Mismatch {
            field: "redaction_policy",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_facts_match_contract() {
        let contract = valid_contract();
        let facts = PublicFacts {
            profile_guard: contract.profile_guard.clone(),
            redaction_policy: contract.redaction_policy.clone(),
            non_substitution_inputs: contract.public_non_substitution_inputs.clone(),
        };

        validate_public(&contract, &facts).expect("public facts match");
    }

    #[test]
    fn release_facts_match_contract() {
        let contract = valid_contract();
        let facts = ReleaseFacts {
            profile_guard: contract.profile_guard.clone(),
            redaction_policy: contract.redaction_policy.clone(),
            non_substitution_inputs: contract.release_non_substitution_inputs.clone(),
        };

        validate_release(&contract, &facts).expect("release facts match");
    }

    #[test]
    fn public_facts_reject_profile_overclaim() {
        let contract = valid_contract();
        let facts = PublicFacts {
            profile_guard: SharedProfileGuard {
                public_production_status: "ready".to_string(),
                ..contract.profile_guard.clone()
            },
            redaction_policy: contract.redaction_policy.clone(),
            non_substitution_inputs: contract.public_non_substitution_inputs.clone(),
        };

        let error = validate_public(&contract, &facts).expect_err("profile drift");

        assert!(error.to_string().contains("profile_guard"));
    }

    #[test]
    fn release_facts_reject_redaction_drift() {
        let contract = valid_contract();
        let facts = ReleaseFacts {
            profile_guard: contract.profile_guard.clone(),
            redaction_policy: SharedRedactionPolicy {
                repo_owned_evidence: "raw evidence".to_string(),
                forbidden_repo_material: contract.redaction_policy.forbidden_repo_material.clone(),
            },
            non_substitution_inputs: contract.release_non_substitution_inputs.clone(),
        };

        let error = validate_release(&contract, &facts).expect_err("redaction drift");

        assert!(error.to_string().contains("redaction_policy"));
    }

    #[test]
    fn release_facts_reject_non_substitution_drift() {
        let contract = valid_contract();
        let facts = ReleaseFacts {
            profile_guard: contract.profile_guard.clone(),
            redaction_policy: contract.redaction_policy.clone(),
            non_substitution_inputs: vec!["Dogfood readiness".to_string()],
        };

        let error = validate_release(&contract, &facts).expect_err("non-substitution drift");

        assert!(error
            .to_string()
            .contains("release_non_substitution_inputs"));
    }

    fn valid_contract() -> Contract {
        Contract {
            profile_guard: SharedProfileGuard {
                public_production_status: "unsupported-fail-closed".to_string(),
                required_by_default: false,
                gate: "gate=null".to_string(),
            },
            redaction_policy: SharedRedactionPolicy {
                repo_owned_evidence:
                    "redacted IDs, hashes, labels, placeholders, summaries, and checker receipts only"
                        .to_string(),
                forbidden_repo_material: vec!["raw secrets".to_string(), "credentials".to_string()],
            },
            public_non_substitution_inputs: vec![
                "dogfood".to_string(),
                "default-local".to_string(),
                "optional-expensive".to_string(),
            ],
            release_non_substitution_inputs: vec![
                "Dogfood readiness".to_string(),
                "optional-expensive gates".to_string(),
            ],
        }
    }
}
