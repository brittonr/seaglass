# NixOS VM test: verify seaglass-daemon + h3-proxy round-trip.
#
# Uses pre-built binaries (built by unit2nix outside the VM) to avoid
# compiling Rust inside QEMU. Matching aspen's pattern.
#
# Usage:
#   nix build .#checks.x86_64-linux.daemon
{
  pkgs,
  daemonPackage,
  h3ProxyPackage,
}:

let
  # Deterministic iroh secret key (64 hex chars = 32 bytes)
  daemonSecretKey = "0000000000000001000000000000000100000000000000010000000000000001";

  # Minimal Nickel pipeline for testing: uppercase a column
  testPipeline = pkgs.writeText "test_pipeline.ncl" ''
    {
      io = {
        delimiter = ",",
        has_header = true,
        input_files = [],
        input_format = "csv",
        output_file = "test_output.csv",
        output_format = "csv"
      },
      metadata = {
        author = "VM Test",
        created_at = "2025-01-01T00:00:00Z",
        description = "Test pipeline for VM integration test"
      },
      pipeline = [
        {
          id = "node_1",
          input_source = "original",
          name = "Uppercase Names",
          transformations = [
            {
              column = "name",
              description = "Convert to uppercase",
              enabled = true,
              index = 0,
              type = "UpperCase"
            }
          ]
        }
      ],
      version = "0.1.0"
    }
  '';

  testCsv = pkgs.writeText "test_input.csv" ''
    name,age
    alice,30
    bob,25
  '';
in

pkgs.testers.runNixOSTest {
  name = "seaglass-daemon";
  skipLint = true;

  nodes.machine =
    { config, pkgs, ... }:
    {
      virtualisation = {
        graphics = false;
        memorySize = 2048;
        cores = 2;
      };

      environment.systemPackages = [
        daemonPackage
        h3ProxyPackage
        pkgs.curl
        pkgs.jq
      ];

      # Iroh uses UDP — allow all local traffic
      networking.firewall.enable = false;
    };

  testScript = ''
    import json
    import re
    import time

    machine.wait_for_unit("default.target")

    # --- Verify binaries are available ---
    machine.succeed("which seaglass-daemon")
    machine.succeed("which seaglass-h3-proxy")

    # Copy test fixtures
    machine.succeed("cp ${testPipeline} /tmp/test_pipeline.ncl")
    machine.succeed("cp ${testCsv} /tmp/test_input.csv")

    # --- Start daemon ---
    # --no-relay: no relay, no discovery, no portmapper (offline VM)
    # --secret-key: deterministic node ID for reproducible testing
    machine.succeed(
        "RUST_LOG=info "
        "seaglass-daemon "
        "--pipeline /tmp/test_pipeline.ncl "
        "--no-relay "
        "--secret-key ${daemonSecretKey} "
        "> /tmp/daemon.log 2>&1 &"
    )

    # Wait for daemon to start and extract node ID + direct address from log.
    # Full flake checks can run VM tests alongside heavyweight Rust builds, so
    # give the daemon enough time to initialize and dump its log if it does not.
    try:
        machine.wait_until_succeeds("grep -q 'Daemon direct addr:' /tmp/daemon.log", timeout=120)
    except Exception:
        machine.succeed("cat /tmp/daemon.log >&2 || true")
        raise

    node_id = machine.succeed("grep 'Daemon node ID:' /tmp/daemon.log | awk '{print $NF}' | tr -d '\\n'")
    direct_addr = machine.succeed("grep 'Daemon direct addr:' /tmp/daemon.log | head -1 | awk '{print $NF}' | tr -d '\\n'")
    machine.log(f"Daemon node ID: {node_id}")
    machine.log(f"Daemon direct addr: {direct_addr}")

    # Extract port from direct_addr for 127.0.0.1 variant
    port_match = re.search(r':(\d+)$', direct_addr)
    port = port_match.group(1) if port_match else '0'

    # --- Start h3-proxy with direct address (no relay/mDNS in VM) ---
    # Pass both the reported address and 127.0.0.1 with the same port
    # since daemon and proxy run on the same VM.
    machine.succeed(
        f"RUST_LOG=info "
        f"seaglass-h3-proxy --node-id {node_id} "
        f"--addr {direct_addr} --addr 127.0.0.1:{port} "
        f"--port 8080 --no-relay "
        f"> /tmp/proxy.log 2>&1 &"
    )

    # Wait for proxy to bind and h3 connection to establish
    machine.wait_for_open_port(8080)
    machine.sleep(1)

    # --- Test: GET /health ---
    health_raw = machine.succeed("curl -s --max-time 10 http://127.0.0.1:8080/health")
    health = json.loads(health_raw)
    assert health["status"] == "ok", f"health status: {health['status']}"
    assert health["pipeline_loaded"] == True, "pipeline should be loaded"
    assert health["requests_processed"] == 0, f"expected 0 requests, got {health['requests_processed']}"
    machine.log("PASS: GET /health")

    # --- Test: POST /process with CSV ---
    result_raw = machine.succeed(
        "curl -s --max-time 10 -X POST http://127.0.0.1:8080/process "
        "-H 'Content-Type: text/csv' "
        "--data-binary @/tmp/test_input.csv"
    )
    machine.log(f"POST /process response: {result_raw}")

    # Verify the UpperCase transformation was applied
    assert "ALICE" in result_raw, f"expected 'ALICE' in output: {result_raw}"
    assert "BOB" in result_raw, f"expected 'BOB' in output: {result_raw}"
    assert "30" in result_raw, f"expected '30' in output: {result_raw}"
    machine.log("PASS: POST /process with UpperCase transformation")

    # --- Test: GET /health shows incremented counter ---
    health2_raw = machine.succeed("curl -s --max-time 10 http://127.0.0.1:8080/health")
    health2 = json.loads(health2_raw)
    assert health2["requests_processed"] == 1, f"expected 1 request, got {health2['requests_processed']}"
    machine.log("PASS: request counter incremented")

    # --- Test: unsupported content type returns 415 ---
    err_code = machine.succeed(
        "curl -s --max-time 10 -o /dev/null -w '%{http_code}' -X POST http://127.0.0.1:8080/process "
        "-H 'Content-Type: application/xml' "
        "-d '<data/>'"
    )
    assert err_code.strip() == "415", f"expected 415, got {err_code}"
    machine.log("PASS: unsupported content type returns 415")

    machine.log("All daemon integration tests passed!")
  '';
}
