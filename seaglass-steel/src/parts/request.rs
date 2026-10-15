/// A request to evaluate a Steel script through the bounded Seaglass boundary.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SteelEvalRequest {
    /// User-authored Steel source text.
    pub script: String,
    /// Stable caller-provided input values.
    pub inputs: std::collections::BTreeMap<String, SteelValue>,
    /// Declared output shape expected by the caller.
    pub output: SteelOutputContract,
    /// Explicit evaluator budget and policy options.
    pub options: SteelEvalOptions,
}

impl SteelEvalRequest {
    /// Construct a new request with default options.
    pub fn new(
        script: impl Into<String>,
        inputs: std::collections::BTreeMap<String, SteelValue>,
        output: SteelOutputContract,
    ) -> Self {
        Self {
            script: script.into(),
            inputs,
            output,
            options: SteelEvalOptions::default(),
        }
    }

    /// Return the stable fingerprint for the durable script contract.
    pub fn fingerprint(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(STEEL_SCRIPT_FINGERPRINT_VERSION.as_bytes());
        hasher.update(&[0]);
        hasher.update(self.script.as_bytes());
        hasher.update(&[0]);
        hasher.update(self.output.canonical_bytes().as_bytes());
        hasher.update(&[0]);
        hasher.update(self.options.canonical_bytes().as_bytes());
        hasher.finalize().to_hex().to_string()
    }

    /// Validate request budgets, contracts, and forbidden host capability tokens.
    ///
    /// This is a pure preflight check. It does not parse or execute Steel code.
    pub fn validate(&self) -> Result<(), SteelBoundaryError> {
        validate_script_bytes(&self.script, self.options.max_script_bytes)?;
        validate_prelude_version(&self.options.prelude_version)?;
        validate_output_contract(&self.output)?;
        validate_inputs(&self.inputs, &self.options)?;
        validate_forbidden_capabilities(&self.script)?;
        validate_unbudgeted_loop_forms(&self.script)?;

        Ok(())
    }
}

/// Evaluate a Steel request through the bounded boundary.
///
/// Without the `engine` feature, this returns an explicit unsupported-policy
/// diagnostic after pure validation succeeds.
#[cfg(not(feature = "engine"))]
pub fn evaluate_request(request: &SteelEvalRequest) -> Result<SteelEvalResult, SteelBoundaryError> {
    request.validate()?;

    Err(diagnostic_error(
        SteelDiagnosticKind::UnsupportedPolicy,
        "Steel VM execution requires the seaglass-steel `engine` feature",
    ))
}

#[cfg(feature = "engine")]
fn run_steel_program(program: String) -> Result<steel::rvals::SteelVal, SteelBoundaryError> {
    let mut engine = steel::steel_vm::engine::Engine::new_sandboxed();
    let mut values = engine.run(program).map_err(|error| {
        diagnostic_error(
            classify_steel_error(&error.to_string()),
            format!("Steel evaluation failed: {error}"),
        )
    })?;
    values.pop().ok_or_else(|| {
        diagnostic_error(
            SteelDiagnosticKind::Runtime,
            "Steel evaluation did not return a value",
        )
    })
}

/// Evaluate a Steel request through the bounded boundary.
///
/// This native path uses Steel's sandboxed engine constructor, injects inputs as
/// Scheme literals, and converts only values covered by the declared output
/// contract back into Seaglass-owned types.
#[cfg(feature = "engine")]
pub fn evaluate_request(request: &SteelEvalRequest) -> Result<SteelEvalResult, SteelBoundaryError> {
    request.validate()?;

    let program = render_program(request)?;
    let raw_value = run_steel_program(program)?;
    let value = steel_value_to_boundary_value(raw_value, &request.output)?;
    let result = SteelEvalResult {
        value,
        metadata: SteelEvalMetadata {
            script_fingerprint: request.fingerprint(),
            evaluator_version: STEEL_EVALUATOR_VERSION.to_owned(),
            prelude_version: request.options.prelude_version.clone(),
            diagnostics: Vec::new(),
        },
    };
    validate_value_depth(&result.value, request.options.max_value_depth)?;
    validate_row_budget(&result.value, request.options.max_output_rows)?;

    Ok(result)
}

/// Explicit evaluator budget and policy options.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SteelEvalOptions {
    /// Maximum accepted script bytes before parsing.
    pub max_script_bytes: u32,
    /// Maximum accepted input rows.
    pub max_input_rows: u32,
    /// Maximum accepted output rows.
    pub max_output_rows: u32,
    /// Maximum nested value depth for inputs and outputs.
    pub max_value_depth: u16,
    /// Allowlisted prelude version used by validation and fingerprinting.
    pub prelude_version: String,
}

impl Default for SteelEvalOptions {
    fn default() -> Self {
        Self {
            max_script_bytes: DEFAULT_MAX_SCRIPT_BYTES,
            max_input_rows: DEFAULT_MAX_INPUT_ROWS,
            max_output_rows: DEFAULT_MAX_OUTPUT_ROWS,
            max_value_depth: DEFAULT_MAX_VALUE_DEPTH,
            prelude_version: DEFAULT_PRELUDE_VERSION.to_owned(),
        }
    }
}

impl SteelEvalOptions {
    fn canonical_bytes(&self) -> String {
        format!(
            "max_script_bytes={};max_input_rows={};max_output_rows={};max_value_depth={};prelude_version={}",
            self.max_script_bytes,
            self.max_input_rows,
            self.max_output_rows,
            self.max_value_depth,
            self.prelude_version
        )
    }
}
