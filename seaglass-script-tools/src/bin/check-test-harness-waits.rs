#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        tigerstyle::function_length,
        tigerstyle::too_many_parameters,
        tigerstyle::assertion_density,
        tigerstyle::renamed_imports,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::ambiguous_params,
        tigerstyle::numeric_units,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fallible_int_fallback,
        tigerstyle::sentinel_fallback,
        tigerstyle::catch_all_on_enum,
        tigerstyle::no_panic,
        tigerstyle::no_unwrap,
        tigerstyle::usize_in_public_api,
        tigerstyle::bool_naming,
        tigerstyle::multi_lock_ordering,
        tigerstyle::raw_arithmetic_overflow,
        tigerstyle::explicit_defaults,
        tigerstyle::compound_assertion,
        tigerstyle::unbounded_loop,
        tigerstyle::drop_must_use,
        tigerstyle::unchecked_division,
        tigerstyle::no_recursion,
        tigerstyle::ignored_result,
        tigerstyle::ambient_clock,
        tigerstyle::unchecked_narrowing,
        tigerstyle::magic_number,
        tigerstyle::module_file_count,
        tigerstyle::clone_then_borrow,
        tigerstyle::compound_condition,
        tigerstyle::platform_dependent_cast,
        reason = "script-tool binaries keep thin CLI shells while pure checks live in seaglass_script_tools modules"
    )
)]

const FAILURE_EXIT: u8 = 1;

fn main() -> std::process::ExitCode {
    let default_root = match default_repo_root() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT);
        }
    };
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let request =
        match seaglass_script_tools::test::harness::wait_guard::parse_args(&args, default_root) {
            Ok(request) => request,
            Err(seaglass_script_tools::test::harness::wait_guard::Error::Help(usage)) => {
                println!("{usage}");
                return std::process::ExitCode::SUCCESS;
            }
            Err(error) => {
                eprintln!("error: {error}");
                return std::process::ExitCode::from(FAILURE_EXIT);
            }
        };

    let report = match seaglass_script_tools::test::harness::wait_guard::run_request(&request) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("error: {error}");
            return std::process::ExitCode::from(FAILURE_EXIT);
        }
    };
    print!("{}", report.render());
    if report.gate_pass() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(FAILURE_EXIT)
    }
}

fn default_repo_root() -> Result<std::path::PathBuf, seaglass_script_tools::paths::PathError> {
    match std::env::var_os("ROOT") {
        Some(root) => Ok(std::path::PathBuf::from(root)),
        None => seaglass_script_tools::paths::current_repo_root(),
    }
}
