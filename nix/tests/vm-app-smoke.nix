# NixOS VM test: capture VM boot and served app HTTP evidence (no browser engine).
#
# Usage:
#   nix build .#checks.x86_64-linux.vm-app-smoke
#
# Output contract:
#   $out/vm-app-smoke.json plus referenced non-empty artifacts consumable by
#   scripts/check-dogfood-vm-app-matrix.sh.
{
  pkgs,
  webBuild,
}:

pkgs.testers.runNixOSTest {
  name = "vm-app-smoke";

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
        pkgs.curl
        pkgs.python3
      ];
    };

  testScript = ''
    server.wait_for_unit("default.target")
    app_ready_timeout_seconds = 1800

    evidence_dir = "/tmp/seaglass-vm-app-evidence"
    server.succeed(f"mkdir -p {evidence_dir}/artifacts")
    server.succeed("systemctl --no-pager --plain status default.target > /tmp/vm-boot.log || true")

    # Serve the separately verified Dioxus artifact. VM HTTP evidence composes
    # with the dx-web-build check; browser interactions run on the OMP rail.
    server.succeed("cp -r ${webBuild}/public /tmp/seaglass-public")
    server.succeed(
        "mkdir -p /run/systemd/system && "
        "cat > /run/systemd/system/dx-serve.service <<'UNIT'\n"
        "[Service]\n"
        "ExecStart=${pkgs.python3}/bin/python -m http.server 9876 --directory /tmp/seaglass-public\n"
        "StandardOutput=append:/tmp/dx-serve.log\n"
        "StandardError=append:/tmp/dx-serve.log\n"
        "UNIT\n"
        "systemctl daemon-reload && systemctl start dx-serve.service"
    )

    server.wait_until_succeeds(
        "systemctl is-failed --quiet dx-serve.service || "
        "curl -sS --max-time 1 -o /dev/null http://localhost:9876/",
        timeout=900,
    )
    server.succeed(
        "systemctl is-active --quiet dx-serve.service || "
        "(cat /tmp/dx-serve.log >&2 && false)"
    )
    server.wait_until_succeeds(
        "curl -fsS http://localhost:9876/ > /tmp/app-root.html && "
        "grep -Eiq 'wasm|dioxus|seaglass' /tmp/app-root.html && "
        "! grep -Eiq 'Err 404|not currently serving a web app' /tmp/app-root.html",
        timeout=app_ready_timeout_seconds,
    )


    server.succeed(f"cp /tmp/vm-boot.log {evidence_dir}/artifacts/vm-boot.log")
    server.succeed(f"cp /tmp/dx-serve.log {evidence_dir}/artifacts/dx-serve.log")
    server.succeed(f"cp /tmp/app-root.html {evidence_dir}/artifacts/app-root.html")
    server.succeed(
        f"cat > {evidence_dir}/vm-app-smoke.json <<'JSON'\n"
        "{\n"
        "  \"ok\": true,\n"
        "  \"targets\": [\n"
        "    {\n"
        "      \"name\": \"nixos-app-http-smoke\",\n"
        "      \"vm_booted\": true,\n"
        "      \"app_ready\": true,\n"
        "      \"artifacts\": [\n"
        "        \"artifacts/vm-boot.log\",\n"
        "        \"artifacts/dx-serve.log\",\n"
        "        \"artifacts/app-root.html\"\n"
        "      ]\n"
        "    }\n"
        "  ]\n"
        "}\n"
        "JSON"
    )

    server.copy_from_machine(f"{evidence_dir}/vm-app-smoke.json")
    server.copy_from_machine(f"{evidence_dir}/artifacts/vm-boot.log", "artifacts")
    server.copy_from_machine(f"{evidence_dir}/artifacts/dx-serve.log", "artifacts")
    server.copy_from_machine(f"{evidence_dir}/artifacts/app-root.html", "artifacts")
  '';
}
