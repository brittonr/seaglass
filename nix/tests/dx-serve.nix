# NixOS VM test: verify `dx serve` starts and serves the app.
#
# Builds the project, starts the dev server, and curls it to verify
# the response contains a working Dioxus web application.
#
# Usage:
#   nix build .#checks.x86_64-linux.dx-serve
{
  pkgs,
  src,
  cargoVendorConfig,
  rust,
  dioxusPrimitivesSrc,
}:

pkgs.testers.runNixOSTest {
  name = "dx-serve";

  nodes.server =
    { config, pkgs, ... }:
    {
      virtualisation = {
        graphics = false;
        memorySize = 8192;
        diskSize = 30 * 1024;
        cores = 4;
      };

      environment.systemPackages = [
        rust
        pkgs.wasm-bindgen-cli_0_2_121
        pkgs.pkg-config
        pkgs.openssl.dev
        pkgs.dioxus-cli
        pkgs.llvmPackages.libclang.lib
        pkgs.cacert
        pkgs.gcc
        pkgs.curl
      ];

      environment.variables = {
        LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
        SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
      };
    };

  testScript = ''
    server.wait_for_unit("default.target")
    # Cold Dioxus dev builds in nested NixOS VMs can exceed 15 minutes under
    # concurrent local preflight load; keep readiness bounded but non-flaky.
    app_ready_timeout_seconds = 1800

    # Copy source tree and make writable
    server.succeed("cp -r ${src} /tmp/seaglass && chmod -R u+w /tmp/seaglass")

    # Place dioxus-primitives workspace where the path dependency expects it
    # Must copy entire workspace (not just primitives/) because Cargo.toml
    # inherits workspace.dependencies from the root
    server.succeed(
        "mkdir -p /home/brittonr/git && "
        "cp -r ${dioxusPrimitivesSrc} /home/brittonr/git/components && "
        "chmod -R u+w /home/brittonr/git/components"
    )

    # Wire up vendored cargo deps for offline build
    server.succeed(
        "mkdir -p /tmp/seaglass/.cargo && "
        "cp ${cargoVendorConfig} /tmp/seaglass/.cargo/config.toml && "
        "cat >> /tmp/seaglass/.cargo/config.toml << 'CARGO_CFG'\n"
        "\n"
        "[target.wasm32-unknown-unknown]\n"
        "rustflags = [\"-C\", \"target-feature=+simd128\", \"--cfg\", \"getrandom_backend=\\\"wasm_js\\\"\"]\n"
        "CARGO_CFG"
    )

    # Start dx serve under systemd so the test driver does not wait for the
    # long-running dev server process to close inherited command channels.
    server.succeed(
        "mkdir -p /run/systemd/system && "
        "cat > /run/systemd/system/dx-serve.service <<'UNIT'\n"
        "[Service]\n"
        "WorkingDirectory=/tmp/seaglass\n"
        "Environment=SEAGLASS_SAMPLE_DATA=false\n"
        "ExecStart=${pkgs.bash}/bin/bash -lc 'dx serve --package seaglass-web --port 9876 --open false'\n"
        "StandardOutput=append:/tmp/dx-serve.log\n"
        "StandardError=append:/tmp/dx-serve.log\n"
        "UNIT\n"
        "systemctl daemon-reload && systemctl start dx-serve.service"
    )

    # Wait for the dev server to start (compiles first, then serves).
    # Keep this above the historical dx build runtime so slow VMs do not fail
    # before the initial Dioxus build can publish the listening socket.
    server.wait_until_succeeds(
        "systemctl is-failed --quiet dx-serve.service || "
        "curl -sS --max-time 1 -o /dev/null http://localhost:9876/",
        timeout=900,
    )
    server.succeed(
        "systemctl is-active --quiet dx-serve.service || "
        "(cat /tmp/dx-serve.log >&2 && false)"
    )

    # Verify the root document is served successfully after the dev build has
    # launched the app, not just while dx is serving its pre-build 404 shell.
    try:
        server.wait_until_succeeds(
            "curl -fsS http://localhost:9876/ > /tmp/app-root.html && "
            "grep -Eiq 'wasm|dioxus|seaglass' /tmp/app-root.html && "
            "! grep -Eiq 'Err 404|not currently serving a web app' /tmp/app-root.html",
            timeout=app_ready_timeout_seconds,
        )
    except Exception:
        for label, command in [
            ("service status", "systemctl --no-pager --plain status dx-serve.service"),
            ("port 9876 listener", "${pkgs.iproute2}/bin/ss -ltnp '( sport = :9876 )'"),
            ("last 120 dx log lines", "tail -n 120 /tmp/dx-serve.log"),
            ("root HTTP status and body", "curl -sS -i --max-time 5 http://localhost:9876/ | head -c 4096"),
            ("guest disk", "df -h /tmp /"),
            ("guest memory", "free -h"),
        ]:
            try:
                status, output = server.execute(command)
                print(f"{label} (exit {status}):\n{output}", flush=True)
            except Exception as diagnostic_error:
                print(f"{label} unavailable: {diagnostic_error}", flush=True)
        raise
    output = server.succeed("cat /tmp/app-root.html")
    assert "<html" in output.lower() or "<!doctype" in output.lower(), \
        f"Expected HTML response, got: {output[:200]}"

    assert "wasm" in output.lower() or "dioxus" in output.lower() or "seaglass" in output.lower(), \
        f"Expected WASM/Dioxus app references in response, got: {output[:500]}"
  '';
}
