#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

const USAGE: &str = "usage: seaglass-plugin-conformance <init|fixture|schema|explain> <value> | seaglass-plugin-conformance <inspect|validate|conformance|status|status-text> <fixture.json> | seaglass-plugin-conformance <installed-status|installed-status-text|authoring-status> <provider>";
const COMMAND_INDEX: usize = 1;
const FIXTURE_INDEX: usize = 2;
const EXPECTED_ARG_COUNT: usize = 3;

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambient_env,
        reason = "the CLI shell owns process argument capture"
    )
)]
fn main() -> std::process::ExitCode {
    match run_shell(std::env::args().collect()) {
        Ok(outcome) => {
            println!("{}", outcome.output);
            if outcome.success {
                std::process::ExitCode::SUCCESS
            } else {
                std::process::ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("ERROR: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

struct CliOutcome {
    success: bool,
    output: String,
}

struct AuthoringCommandRequest<'a> {
    command: &'a str,
    value: &'a str,
}

struct InstalledCommandRequest<'a> {
    command: &'a str,
    provider: &'a str,
}

fn run_shell(args: Vec<String>) -> Result<CliOutcome, String> {
    if args.len() != EXPECTED_ARG_COUNT {
        return Err(USAGE.to_string());
    }
    debug_assert!(args.get(COMMAND_INDEX).is_some());
    debug_assert!(args.get(FIXTURE_INDEX).is_some());
    let command = &args[COMMAND_INDEX];
    if is_authoring_command(command) {
        return run_authoring_command(AuthoringCommandRequest {
            command,
            value: &args[FIXTURE_INDEX],
        });
    }
    if is_installed_status_command(command) {
        return run_installed_command(InstalledCommandRequest {
            command,
            provider: &args[FIXTURE_INDEX],
        });
    }
    let fixture = read_fixture(std::path::Path::new(&args[FIXTURE_INDEX]))?;
    run_command(command, &fixture)
}

fn is_authoring_command(command: &str) -> bool {
    matches!(
        command,
        "init" | "fixture" | "schema" | "explain" | "authoring-status"
    )
}

fn is_installed_status_command(command: &str) -> bool {
    matches!(command, "installed-status" | "installed-status-text")
}

fn read_fixture(
    path: &std::path::Path,
) -> Result<seaglass_plugin_sdk::PluginConformanceFixture, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("decode {}: {error}", path.display()))
}

fn run_authoring_command(request: AuthoringCommandRequest<'_>) -> Result<CliOutcome, String> {
    match request.command {
        "init" => {
            let scaffold = seaglass_plugin_sdk::sdk_authoring_scaffold(request.value)
                .map_err(|error| error.to_string())?;
            let json =
                serde_json::to_string_pretty(&scaffold).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "fixture" => {
            let fixture = seaglass_plugin_sdk::sdk_authoring_fixture(request.value)
                .map_err(|error| error.to_string())?;
            let json =
                seaglass_plugin_sdk::fixture_json(&fixture).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "schema" => {
            let inventory = seaglass_plugin_sdk::sdk_authoring_schema_inventory();
            let json =
                serde_json::to_string_pretty(&inventory).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "explain" => {
            let explanation = seaglass_plugin_sdk::explain_sdk_diagnostic(request.value);
            let json =
                serde_json::to_string_pretty(&explanation).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: explanation.known,
                output: json,
            })
        }
        "authoring-status" => {
            let text = seaglass_plugin_sdk::render_sdk_authoring_status(request.value)
                .map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: text,
            })
        }
        _ => Err(USAGE.to_string()),
    }
}

fn run_installed_command(request: InstalledCommandRequest<'_>) -> Result<CliOutcome, String> {
    let report = seaglass_plugin_sdk::installed_provider_absent_status(request.provider);
    match request.command {
        "installed-status" => {
            let json = seaglass_plugin_sdk::installed_operator_status_json(&report)
                .map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "installed-status-text" => Ok(CliOutcome {
            success: true,
            output: seaglass_plugin_sdk::render_installed_operator_status_text(&report),
        }),
        _ => Err(USAGE.to_string()),
    }
}

fn run_command(
    command: &str,
    fixture: &seaglass_plugin_sdk::PluginConformanceFixture,
) -> Result<CliOutcome, String> {
    match command {
        "inspect" => {
            let report = seaglass_plugin_sdk::inspect_fixture(fixture);
            let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "validate" | "conformance" => {
            let policy = seaglass_plugin_sdk::default_declarative_conformance_policy();
            let report = seaglass_plugin_sdk::evaluate_conformance(fixture, &policy);
            let layered = seaglass_plugin_sdk::layer_conformance_report(&report);
            let json = serde_json::to_string_pretty(&layered).map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: layered.installable,
                output: json,
            })
        }
        "status" => {
            let report = seaglass_plugin_sdk::operator_status_report(fixture);
            let json = seaglass_plugin_sdk::operator_status_json(&report)
                .map_err(|error| error.to_string())?;
            Ok(CliOutcome {
                success: true,
                output: json,
            })
        }
        "status-text" => {
            let report = seaglass_plugin_sdk::operator_status_report(fixture);
            Ok(CliOutcome {
                success: true,
                output: seaglass_plugin_sdk::render_operator_status_text(&report),
            })
        }
        _ => Err(USAGE.to_string()),
    }
}
