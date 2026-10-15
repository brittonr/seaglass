use super::*;

pub fn build_wasm_optimized_main() -> Result<()> {
    debug_assert!(!USAGE_SERVE_APP.is_empty());
    debug_assert!(!APP_PIDFILE.is_empty());

    if self_test("build-wasm-optimized") {
        return Ok(());
    }
    let repo = project_root()?;
    let dist = repo.join("dist");
    if dist.exists() {
        std::fs::remove_dir_all(&dist)?;
    }
    println!("Building optimized WASM bundle for Seaglass...");
    println!("Building with wasm-release profile...");
    command_status_in(
        &repo,
        "dx",
        &[
            "build",
            "--release",
            "--profile",
            "wasm-release",
            "--features",
            "web,wasm-opt",
        ],
    )?;
    let wasm = dist.join("seaglass.wasm");
    if wasm.is_file() {
        println!(
            "WASM bundle size: {}",
            human_size(std::fs::metadata(&wasm)?.len())
        );
        if command_exists("wasm-opt") {
            println!("Running wasm-opt for additional optimizations...");
            let opt = dist.join("seaglass-opt.wasm");
            command_status_in(
                &repo,
                "wasm-opt",
                &[
                    "-Oz",
                    "-o",
                    opt.to_str().unwrap_or("dist/seaglass-opt.wasm"),
                    wasm.to_str().unwrap_or("dist/seaglass.wasm"),
                ],
            )?;
            println!(
                "Optimized WASM size: {}",
                human_size(std::fs::metadata(&opt)?.len())
            );
            std::fs::rename(opt, wasm)?;
        } else {
            println!("wasm-opt not found. Install with: cargo install wasm-opt");
        }
    }
    println!("Build complete!");
    Ok(())
}

pub(super) fn human_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let value = bytes as f64;
    if value >= KIB * KIB {
        format!("{:.1}M", value / KIB / KIB)
    } else if value >= KIB {
        format!("{:.1}K", value / KIB)
    } else {
        format!("{bytes}B")
    }
}

fn command_exists(name: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {} >/dev/null 2>&1", shell_quote(name)))
        .status()
        .is_ok_and(|status| status.success())
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
