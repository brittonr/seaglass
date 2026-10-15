use super::*;

pub fn serve_app_main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--self-test") {
        println!("serve-app self-test ok");
        return Ok(());
    }
    if args.first().is_some_and(|arg| arg == "-h" || arg == "--help") {
        print!("{USAGE_SERVE_APP}");
        return Ok(());
    }
    let options = parse_serve_app_options(&args)?;
    if options.should_stop {
        return runtime::stop_servers();
    }
    run_serve_app(options)
}

struct ServeAppOptions {
    should_skip_build: bool,
    should_daemonize: bool,
    should_stop: bool,
}

struct ServeAppConfig {
    serve_endpoint_text: String,
    build_profile: String,
    target: std::path::PathBuf,
    build_dir: std::path::PathBuf,
}

fn parse_serve_app_options(args: &[String]) -> Result<ServeAppOptions> {
    let mut options = ServeAppOptions {
        should_skip_build: false,
        should_daemonize: false,
        should_stop: false,
    };
    for arg in args {
        match arg.as_str() {
            "--skip-build" => options.should_skip_build = true,
            "--rebuild" => options.should_skip_build = false,
            "--daemon" => options.should_daemonize = true,
            "--stop" => options.should_stop = true,
            _ => return Err(Error::Message(format!("Unknown flag: {arg}"))),
        }
    }
    Ok(options)
}

fn run_serve_app(options: ServeAppOptions) -> Result<()> {
    let repo = project_root()?;
    let config = config::load(&repo)?;
    config::maybe_build(&repo, &config, options.should_skip_build)?;
    config::ensure_output(&config.build_dir)?;
    let children = vec![runtime::start_http_server(&repo, &config)?];
    runtime::print_banner(&config.serve_endpoint_text);
    if options.should_daemonize {
        return runtime::daemonize(children);
    }
    runtime::wait_children(children)
}

#[path = "browser/config.rs"]
pub(super) mod config;
#[path = "browser/runtime.rs"]
mod runtime;
