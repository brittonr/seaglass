#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const INVENTORY_FLAG: &str = "--inventory";
const JSON_FLAG: &str = "--json";
const REPORT_FLAG: &str = "--report";
const SUCCESS_EXIT_CODE: i32 = 0;
const FAILURE_EXIT_CODE: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    Report,
    Inventory,
    Json,
}

fn main() {
    let mode = output_mode(std::env::args().skip(1));
    let repo_root = std::env::current_dir().unwrap_or_else(|error| {
        eprintln!("failed to resolve current directory: {error}");
        std::process::exit(FAILURE_EXIT_CODE);
    });
    let result = seaglass_script_tools::browser::e2e::scheduling::run_check(&repo_root);
    match result {
        Ok(output) => {
            print_output(mode, &output);
            std::process::exit(SUCCESS_EXIT_CODE);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(FAILURE_EXIT_CODE);
        }
    }
}

fn output_mode<I>(args: I) -> OutputMode
where
    I: IntoIterator<Item = String>,
{
    for arg in args {
        match arg.as_str() {
            INVENTORY_FLAG => return OutputMode::Inventory,
            JSON_FLAG => return OutputMode::Json,
            REPORT_FLAG => return OutputMode::Report,
            _ => {}
        }
    }
    OutputMode::Report
}

fn print_output(
    mode: OutputMode,
    output: &seaglass_script_tools::browser::e2e::scheduling::RunOutput,
) {
    match mode {
        OutputMode::Report => {
            println!(
                "{}",
                seaglass_script_tools::browser::e2e::scheduling::render_report(output)
            );
        }
        OutputMode::Inventory => {
            println!(
                "{}",
                seaglass_script_tools::browser::e2e::scheduling::render_inventory(&output.facts)
            );
        }
        OutputMode::Json => match serde_json::to_string_pretty(output) {
            Ok(json) => println!("{json}"),
            Err(error) => {
                eprintln!("failed to render browser scheduling JSON: {error}");
                std::process::exit(FAILURE_EXIT_CODE);
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_report_mode() {
        let args: Vec<String> = Vec::new();

        assert_eq!(output_mode(args), OutputMode::Report);
    }

    #[test]
    fn accepts_inventory_mode() {
        let args = vec![INVENTORY_FLAG.to_string()];

        assert_eq!(output_mode(args), OutputMode::Inventory);
    }

    #[test]
    fn accepts_json_mode() {
        let args = vec![JSON_FLAG.to_string()];

        assert_eq!(output_mode(args), OutputMode::Json);
    }
}
