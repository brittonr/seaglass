use super::*;

const P2P_CAPTURE_DIR_ENV: &str = "SEAGLASS_P2P_NETWORKING_CAPTURE_DIR";
const P2P_CHECK_SCRIPT: &str = "scripts/check-dogfood-p2p-networking-harness.sh";
const VM_APP_CAPTURE_DIR_ENV: &str = "SEAGLASS_VM_APP_CAPTURE_DIR";
const VM_APP_CHECK_SCRIPT: &str = "scripts/check-dogfood-vm-app-matrix.sh";
const BROWSER_MATRIX_CAPTURE_DIR_ENV: &str = "SEAGLASS_BROWSER_MATRIX_CAPTURE_DIR";
const BROWSER_MATRIX_CHECK_SCRIPT: &str = "scripts/check-dogfood-browser-matrix.sh";

pub fn capture_p2p_networking_main() -> Result<()> {
    debug_assert!(P2P_CAPTURE_DIR_ENV.starts_with("SEAGLASS_"));
    debug_assert!(std::path::Path::new(P2P_CHECK_SCRIPT)
        .components()
        .next()
        .is_some());

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--self-test") {
        println!("capture-dogfood-p2p-networking self-test ok");
        return Ok(());
    }
    let capture_dir = match args.as_slice() {
        [] => std::env::var(P2P_CAPTURE_DIR_ENV)
            .unwrap_or_else(|_| "target/dogfood-p2p-networking".to_string()),
        [flag, dir] if flag == "--evidence-dir" => dir.clone(),
        _ => {
            return Err(Error::Message(
                "usage: scripts/capture-dogfood-p2p-networking.sh [--evidence-dir DIR]".to_string(),
            ));
        }
    };
    let repo = project_root()?;
    let capture_path = repo.join(&capture_dir);
    if capture_path.exists() {
        std::fs::remove_dir_all(&capture_path)?;
    }
    std::fs::create_dir_all(&capture_path)?;
    let mut harness = std::process::Command::new("cargo");
    harness
        .current_dir(&repo)
        .env("RUSTC_WRAPPER", "")
        .env("RUSTC_BOOTSTRAP", "1")
        .args([
            "run",
            "-p",
            "seaglass-daemon",
            "--bin",
            "seaglass-p2p-harness",
            "--",
            "--evidence-dir",
            capture_path.to_str().unwrap_or(&capture_dir),
        ]);
    command_status(harness)?;
    let mut check = std::process::Command::new(P2P_CHECK_SCRIPT);
    check
        .current_dir(repo)
        .env("SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR", capture_path);
    command_status(check)
}

pub fn capture_vm_app_matrix_main() -> Result<()> {
    debug_assert!(VM_APP_CAPTURE_DIR_ENV.starts_with("SEAGLASS_"));
    debug_assert!(std::path::Path::new(VM_APP_CHECK_SCRIPT)
        .components()
        .next()
        .is_some());

    if self_test("capture-dogfood-vm-app-matrix") {
        return Ok(());
    }
    let repo = project_root()?;
    let out_dir = std::env::var_os(VM_APP_CAPTURE_DIR_ENV)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("seaglass-vm-app-{}", std::process::id()))
        });
    std::fs::create_dir_all(&out_dir)?;
    clear_dir(&out_dir)?;
    let system = std::process::Command::new("nix")
        .args([
            "eval",
            "--impure",
            "--raw",
            "--expr",
            "builtins.currentSystem",
        ])
        .output()?;
    if !system.status.success() {
        return Err(Error::CommandFailed {
            program: "nix eval".to_string(),
            status: system.status.code().unwrap_or(1),
        });
    }
    let system = String::from_utf8_lossy(&system.stdout).trim().to_string();
    let output = std::process::Command::new("nix")
        .current_dir(&repo)
        .args([
            "build",
            &format!(".#checks.{system}.vm-app-smoke"),
            "--print-out-paths",
            "--no-link",
            "-L",
        ])
        .output()?;
    if !output.status.success() {
        return Err(Error::CommandFailed {
            program: "nix build".to_string(),
            status: output.status.code().unwrap_or(1),
        });
    }
    let result = std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    copy_dir_contents(&result, &out_dir)?;
    let mut check = std::process::Command::new(VM_APP_CHECK_SCRIPT);
    check
        .current_dir(repo)
        .env("SEAGLASS_VM_APP_EVIDENCE_DIR", &out_dir);
    command_status(check)?;
    println!("dogfood vm/app capture evidence: {}", out_dir.display());
    Ok(())
}

fn clear_dir(dir: &std::path::Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            std::fs::remove_dir_all(path)?;
        } else {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

const COPY_DIR_WALK_CAPACITY: usize = 256;

fn copy_dir_contents(src: &std::path::Path, dst: &std::path::Path) -> Result<()> {
    debug_assert!(!src.as_os_str().is_empty());
    debug_assert!(!dst.as_os_str().is_empty());

    let mut pending = Vec::with_capacity(COPY_DIR_WALK_CAPACITY);
    pending.push((src.to_path_buf(), dst.to_path_buf()));
    while let Some((current_src, current_dst)) = pending.pop() {
        for entry in std::fs::read_dir(&current_src)? {
            let entry = entry?;
            let to = current_dst.join(entry.file_name());
            if entry.path().is_dir() {
                std::fs::create_dir_all(&to)?;
                pending.push((entry.path(), to));
            } else {
                std::fs::copy(entry.path(), to)?;
            }
        }
    }
    Ok(())
}

pub fn capture_browser_matrix_main() -> Result<()> {
    debug_assert!(BROWSER_MATRIX_CAPTURE_DIR_ENV.starts_with("SEAGLASS_"));
    debug_assert!(std::path::Path::new(BROWSER_MATRIX_CHECK_SCRIPT)
        .components()
        .next()
        .is_some());

    if self_test("capture-dogfood-browser-matrix") {
        return Ok(());
    }
    let port = std::env::var("SEAGLASS_OMP_BROWSER_PORT").unwrap_or_else(|_| "8234".to_string());
    let bridge_url = format!("http://127.0.0.1:{port}/v1/tabs");
    let ready = std::process::Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--max-time", "5", &bridge_url])
        .output()?;
    if !ready.status.success()
        || serde_json::from_slice::<serde_json::Value>(&ready.stdout)
            .ok()
            .and_then(|json| json.get("tabs")?.as_array().cloned())
            .is_none()
    {
        return Err(Error::Message(format!(
            "OMP browser bridge unavailable at {bridge_url}; use OMP JavaScript Eval: %load ./scripts/omp-browser-bridge.js then await runOmpBrowserRail({{ command: ['./scripts/capture-dogfood-browser-matrix.sh'] }})"
        )));
    }
    let repo = project_root()?;
    let out = std::env::var_os(BROWSER_MATRIX_CAPTURE_DIR_ENV)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo.join("target/dogfood-browser-matrix"));
    let artifacts = out.join("artifacts");
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    std::fs::create_dir_all(&artifacts)?;
    let cargo_target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo.join("target/dogfood-browser-matrix-cargo"));
    let mut stop = std::process::Command::new("scripts/serve-app.sh");
    match stop.current_dir(&repo).arg("--stop").status() {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("app stop exited with status {status}"),
        Err(error) => eprintln!("app stop could not start: {error}"),
    }
    let mut serve = std::process::Command::new("scripts/serve-app.sh");
    serve
        .current_dir(&repo)
        .env("CARGO_TARGET_DIR", cargo_target)
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_INCREMENTAL", "0")
        .arg("--daemon")
        .stdout(std::fs::File::create(artifacts.join("app-serve.log"))?)
        .stderr(std::process::Stdio::from(
            std::fs::File::options()
                .append(true)
                .open(artifacts.join("app-serve.log"))?,
        ));
    command_status(serve)?;
    let capture = (|| -> Result<()> {
    let python = browser_capture_python();
    let py_path = artifacts.join("capture-browser-matrix.py");
    std::fs::write(&py_path, python)?;
    let mut py = std::process::Command::new("python3");
    py.current_dir(&repo).arg(&py_path).arg(&out);
    command_status(py)?;
    let log = artifacts.join("browser-visual-editor.log");
    let mut nextest = std::process::Command::new("bash");
    nextest.current_dir(&repo).arg("-c").arg(format!("set -euo pipefail; cargo nextest run -p seaglass-test-harness -E 'test(interaction_pipeline_)' --run-ignored all --build-jobs 1 --test-threads 1 --no-fail-fast && cargo nextest run -p seaglass-test-harness -E 'test(visual_)' --run-ignored all --build-jobs 1 --test-threads 1 --no-fail-fast 2>&1 | tee {}", shell_quote(&log.display().to_string())));
    command_status(nextest)?;
    mark_browser_summary_ok(&out.join("browser-matrix-summary.json"))?;
    let mut check = std::process::Command::new(BROWSER_MATRIX_CHECK_SCRIPT);
    check
        .current_dir(&repo)
        .env("SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR", &out);
    command_status(check)?;
    println!("dogfood browser matrix capture evidence: {}", out.display());
    Ok(())
    })();
    let mut stop = std::process::Command::new("scripts/serve-app.sh");
    stop.current_dir(&repo).arg("--stop");
    let teardown = command_status(stop);
    capture.and(teardown)
}

pub(super) fn mark_browser_summary_ok(path: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(path)?;
    let text = text.replace("\"ok\": false", "\"ok\": true").replace(
        "\"visual_editor\": \"pending\"",
        "\"visual_editor\": \"passed\"",
    );
    std::fs::write(path, text)?;
    Ok(())
}

fn browser_capture_python() -> &'static str {
    r#"import base64, json, os, sys, time, urllib.request
from pathlib import Path
out_dir=Path(sys.argv[1]); artifacts_dir=out_dir/'artifacts'; base='http://127.0.0.1:'+os.environ.get('SEAGLASS_OMP_BROWSER_PORT','8234')+'/v1'; app_url='http://localhost:8090'; ready_selector='.dock-tab'; placeholders=('Err 404','not currently serving a web app')
def request_json(method,url,body=None,timeout=30):
 data=None; headers={'Content-Type':'application/json'}
 if body is not None: data=json.dumps(body).encode('utf-8')
 req=urllib.request.Request(url,data=data,headers=headers,method=method)
 with urllib.request.urlopen(req,timeout=timeout) as resp: raw=resp.read()
 return json.loads(raw.decode('utf-8') or '{}')
def wait_for_bridge():
 deadline=time.time()+120
 while time.time()<deadline:
  try:
   if isinstance(request_json('GET',f'{base}/tabs',timeout=5).get('tabs'),list): return
  except Exception: time.sleep(1)
 raise SystemExit('OMP browser bridge did not become ready')
def exec_js(tab_id,script):
 resp=request_json('POST',f'{base}/tabs/{tab_id}/execute',{'script':script}); result=resp.get('result',{})
 if isinstance(result,dict) and result.get('error'): raise SystemExit(f"JS execution failed: {result['error']}")
 value=result.get('value') if isinstance(result,dict) else result
 return value if isinstance(value,str) else json.dumps(value)
def screenshot_bytes(tab_id):
 resp=request_json('POST',f'{base}/tabs/{tab_id}/screenshot',{})
 data=resp.get('screenshot',{}).get('data')
 if not data: raise SystemExit('OMP screenshot response did not include image data')
 return base64.b64decode(data)
def configured_targets():
 config=json.loads(Path('docs/dogfood-browser-matrix-readiness.json').read_text()); targets=config.get('configured_targets',[])
 if not targets: raise SystemExit('browser matrix config has no configured targets')
 for target in targets:
  if target.get('browser')!='omp-browser' or target.get('device')!='desktop' or target.get('viewport')!='1280x800': raise SystemExit(f"capture-dogfood-browser-matrix.sh only supports the configured OMP desktop viewport; unsupported capture target: {target!r}")
 return targets
def capture_target(target):
 name=target['name']; tab=request_json('POST',f'{base}/tabs',{'url':app_url}); tab_id=tab.get('id')
 if not tab_id: raise SystemExit(f'missing tab id from OMP bridge response: {tab!r}')
 ready_script=f"Boolean(document.querySelector({ready_selector!r}))"; deadline=time.time()+120
 while time.time()<deadline:
  try:
   if exec_js(tab_id,ready_script)=='true': break
  except Exception: pass
  time.sleep(1)
 else: raise SystemExit(f'Seaglass app did not expose ready selector {ready_selector!r}')
 html=exec_js(tab_id,'document.documentElement.outerHTML')
 if any(marker in html for marker in placeholders): raise SystemExit(f'browser matrix DOM for {name} captured Dioxus placeholder/404 output')
 if 'data-testid' not in html and 'dock' not in html.lower(): raise SystemExit(f'browser matrix DOM for {name} does not look like the Seaglass app')
 dom_rel=f'artifacts/{name}-dom.html'; screenshot_rel=f'artifacts/{name}-screenshot.png'; log_rel='artifacts/browser-visual-editor.log'
 (artifacts_dir/f'{name}-dom.html').write_text(html+'\n',encoding='utf-8'); (artifacts_dir/f'{name}-screenshot.png').write_bytes(screenshot_bytes(tab_id))
 request_json('POST',f'{base}/tabs/{tab_id}/close',{})
 return {'name':name,'browser':target['browser'],'device':target['device'],'viewport':target['viewport'],'dom_artifact':dom_rel,'screenshot_artifact':screenshot_rel,'log_artifact':log_rel,'visual_editor':'pending'}
wait_for_bridge(); summary={'ok':False,'targets':[capture_target(t) for t in configured_targets()]}; (out_dir/'browser-matrix-summary.json').write_text(json.dumps(summary,indent=2)+'\n',encoding='utf-8'); print('captured browser target artifacts for '+', '.join(t['name'] for t in summary['targets']))
"#
}
