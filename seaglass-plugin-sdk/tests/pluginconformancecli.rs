#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

const PROVIDER_NAME: &str = "cli-fixture-provider";
const PROVIDER_VERSION: &str = "0.1.0";
const OPERATION_NAME: &str = "add_literal";
const INPUT_FIELD: &str = "name";
const CLI_BINARY: &str = env!("CARGO_BIN_EXE_seaglass-plugin-conformance");
const OVER_LIMIT_PLAN_STEP_COUNT: usize = 257;
const DENIED_CAPABILITY_JSON: &str = r#"{
  "installable": false,
  "layers": [
    {
      "layer": "policy",
      "diagnostics": [
        {
          "code": "denied_manifest_capability",
          "message": "capability Network is not allowed"
        }
      ]
    }
  ]
}"#;

trait TestOutcome<T> {
    fn or_abort(self, context: &str) -> T;
}

impl<T, E: std::fmt::Display> TestOutcome<T> for Result<T, E> {
    fn or_abort(self, context: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => {
                eprintln!("{context}: {error}");
                std::process::abort();
            }
        }
    }
}

impl<T> TestOutcome<T> for Option<T> {
    fn or_abort(self, context: &str) -> T {
        match self {
            Some(value) => value,
            None => {
                eprintln!("{context}");
                std::process::abort();
            }
        }
    }
}

include!("pluginconformancecli/commands.rs");
include!("pluginconformancecli/status.rs");
include!("pluginconformancecli/fixtures.rs");
