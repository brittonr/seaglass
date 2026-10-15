/// Raw proof metadata decoded from the generated fixture manifest.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct RawFixtureSpec {
    pub id: String,
    pub pipeline_path: String,
    pub oracle: String,
    pub pipeline_identity: String,
    pub inputs: Vec<InputIdentity>,
    pub expected_exit: i32,
    pub required_nodes: Vec<String>,
    pub validations: Vec<ValidationObservation>,
    pub expected_diagnostic: Option<String>,
}

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct InputIdentity {
    pub path: String,
    pub digest: String,
    pub owners: Vec<String>,
}

#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct ValidationObservation {
    pub mode: String,
    pub minimum_count: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureOracle {
    RuntimeSmoke,
    OutputExact,
    ExpectedRuntimeFailure,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedFixtureSpec {
    raw: RawFixtureSpec,
    oracle: FixtureOracle,
}

impl ParsedFixtureSpec {
    pub fn parse(raw: RawFixtureSpec) -> Result<Self, FixtureEvidenceError> {
        let oracle = match raw.oracle.as_str() {
            "runtime-smoke" => FixtureOracle::RuntimeSmoke,
            "output-exact" => FixtureOracle::OutputExact,
            "expected-runtime-failure" => FixtureOracle::ExpectedRuntimeFailure,
            other => return Err(FixtureEvidenceError::UnknownOracle(other.to_string())),
        };
        validate_identity("pipeline", &raw.pipeline_identity)?;
        if raw.required_nodes.is_empty() {
            return Err(FixtureEvidenceError::RequiredNodesEmpty);
        }
        if raw.inputs.is_empty() {
            return Err(FixtureEvidenceError::InputIdentityMissing);
        }
        for input in &raw.inputs {
            validate_identity(&input.path, &input.digest)?;
            if input.owners.is_empty() {
                return Err(FixtureEvidenceError::InputOwnersEmpty(input.path.clone()));
            }
        }
        match oracle {
            FixtureOracle::ExpectedRuntimeFailure if raw.expected_exit == 0 => {
                return Err(FixtureEvidenceError::IncompatibleOutcome(
                    "expected-runtime-failure requires non-zero expected_exit".to_string(),
                ));
            }
            FixtureOracle::RuntimeSmoke | FixtureOracle::OutputExact if raw.expected_exit != 0 => {
                return Err(FixtureEvidenceError::IncompatibleOutcome(
                    "positive oracle requires zero expected_exit".to_string(),
                ));
            }
            _ => {}
        }
        Ok(Self { raw, oracle })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.raw.id
    }

    #[must_use]
    pub fn pipeline_path(&self) -> &str {
        &self.raw.pipeline_path
    }

    #[must_use]
    pub fn expected_exit(&self) -> i32 {
        self.raw.expected_exit
    }

    #[must_use]
    pub fn required_nodes(&self) -> &[String] {
        &self.raw.required_nodes
    }

    #[must_use]
    pub fn validations(&self) -> &[ValidationObservation] {
        &self.raw.validations
    }

    #[must_use]
    pub fn expected_diagnostic(&self) -> Option<&str> {
        self.raw.expected_diagnostic.as_deref()
    }
}

fn validate_identity(label: &str, digest: &str) -> Result<(), FixtureEvidenceError> {
    const BLAKE3_HEX_LEN: usize = 64usize;
    if digest.len() != BLAKE3_HEX_LEN || !digest.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(FixtureEvidenceError::IdentityInvalid(label.to_string()));
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureObservation {
    pub exit_code: i32,
    pub reached_nodes: Vec<String>,
    pub validations: Vec<ValidationObservation>,
    pub diagnostic: Option<String>,
}

/// Accepted evidence has no public constructor. The only creation path is
/// successful classification against a parsed specification.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AcceptedFixtureEvidence {
    fixture_id: String,
    pipeline_identity: String,
}

impl AcceptedFixtureEvidence {
    #[must_use]
    pub fn fixture_id(&self) -> &str {
        &self.fixture_id
    }

    #[must_use]
    pub fn pipeline_identity(&self) -> &str {
        &self.pipeline_identity
    }
}

pub fn classify_fixture_observation(
    spec: &ParsedFixtureSpec,
    observation: &FixtureObservation,
) -> Result<AcceptedFixtureEvidence, FixtureEvidenceError> {
    if observation.exit_code != spec.raw.expected_exit {
        return Err(FixtureEvidenceError::ExitMismatch {
            expected: spec.raw.expected_exit,
            actual: observation.exit_code,
        });
    }
    if spec.raw.expected_exit == 0 {
        for required in &spec.raw.required_nodes {
            if !observation
                .reached_nodes
                .iter()
                .any(|node| node == required)
            {
                return Err(FixtureEvidenceError::RequiredNodeMissing(required.clone()));
            }
        }
    }
    for expected in &spec.raw.validations {
        let actual = observation
            .validations
            .iter()
            .find(|actual| actual.mode == expected.mode)
            .ok_or_else(|| FixtureEvidenceError::ValidationMissing(expected.mode.clone()))?;
        if actual.minimum_count < expected.minimum_count {
            return Err(FixtureEvidenceError::ValidationCountMismatch {
                mode: expected.mode.clone(),
                expected_minimum: expected.minimum_count,
                actual: actual.minimum_count,
            });
        }
    }
    if let Some(expected) = spec.raw.expected_diagnostic.as_deref() {
        let actual = observation.diagnostic.as_deref().unwrap_or("");
        if !actual.contains(expected) {
            return Err(FixtureEvidenceError::DiagnosticMismatch(
                expected.to_string(),
            ));
        }
    }
    Ok(AcceptedFixtureEvidence {
        fixture_id: spec.raw.id.clone(),
        pipeline_identity: spec.raw.pipeline_identity.clone(),
    })
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum FixtureEvidenceError {
    #[error("unknown fixture oracle {0:?}")]
    UnknownOracle(String),
    #[error("identity is missing or invalid for {0}")]
    IdentityInvalid(String),
    #[error("required node list is empty")]
    RequiredNodesEmpty,
    #[error("input identity list is empty")]
    InputIdentityMissing,
    #[error("input {0:?} has no explicit owners")]
    InputOwnersEmpty(String),
    #[error("incompatible fixture outcome: {0}")]
    IncompatibleOutcome(String),
    #[error("exit mismatch: expected {expected}, actual {actual}")]
    ExitMismatch { expected: i32, actual: i32 },
    #[error("required node was not observed: {0}")]
    RequiredNodeMissing(String),
    #[error("validation mode was not observed: {0}")]
    ValidationMissing(String),
    #[error(
        "validation count mismatch for {mode}: expected >= {expected_minimum}, actual {actual}"
    )]
    ValidationCountMismatch {
        mode: String,
        expected_minimum: usize,
        actual: usize,
    },
    #[error("diagnostic mismatch: expected fragment {0:?}")]
    DiagnosticMismatch(String),
}
