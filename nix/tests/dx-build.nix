# NixOS VM test: verify `dx build` produces valid WASM artifacts.
#
# Runs the full Dioxus web build inside a VM with vendored cargo deps.
# Checks that index.html, .wasm, and .js assets are produced.
#
# Usage:
#   nix build .#checks.x86_64-linux.dx-build
{
  pkgs,
  src,
  cargoVendorConfig,
  rust,
  dioxusPrimitivesSrc,
}:

pkgs.testers.runNixOSTest {
  name = "dx-build";

  nodes.builder =
    { config, pkgs, ... }:
    {
      virtualisation = {
        graphics = false;
        memorySize = 8192;
        diskSize = 30 * 1024; # 30GB — Rust compilation needs space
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
      ];

      environment.variables = {
        LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
        BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
        SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
      };
    };

  testScript = ''
    builder.wait_for_unit("default.target")

    # Copy source tree and make writable
    builder.succeed("cp -r ${src} /tmp/seaglass && chmod -R u+w /tmp/seaglass")

    # Place dioxus-primitives workspace where the path dependency expects it
    # Must copy entire workspace (not just primitives/) because Cargo.toml
    # inherits workspace.dependencies from the root
    builder.succeed(
        "mkdir -p /home/brittonr/git && "
        "cp -r ${dioxusPrimitivesSrc} /home/brittonr/git/components && "
        "chmod -R u+w /home/brittonr/git/components"
    )

    # Wire up vendored cargo deps for offline build
    builder.succeed(
        "mkdir -p /tmp/seaglass/.cargo && "
        "cp ${cargoVendorConfig} /tmp/seaglass/.cargo/config.toml && "
        "cat >> /tmp/seaglass/.cargo/config.toml << 'CARGO_CFG'\n"
        "\n"
        "[target.wasm32-unknown-unknown]\n"
        "rustflags = [\"-C\", \"target-feature=+simd128\", \"--cfg\", \"getrandom_backend=\\\"wasm_js\\\"\"]\n"
        "CARGO_CFG"
    )

    # Run dx build (debug profile — faster than release)
    builder.succeed(
        "cd /tmp/seaglass && "
        "SEAGLASS_SAMPLE_DATA=false "
        "dx build --package seaglass-web 2>&1 | tail -40"
    )

    # Verify output artifacts exist
    builder.succeed("test -f /tmp/seaglass/target/dx/seaglass-web/debug/web/public/index.html")
    builder.succeed("test -f /tmp/seaglass/target/dx/seaglass-web/debug/web/public/wasm/seaglass-web_bg.wasm")
    builder.succeed("test -f /tmp/seaglass/target/dx/seaglass-web/debug/web/public/wasm/seaglass-web.js")

    # Verify index.html references the WASM module
    builder.succeed("grep -q 'wasm' /tmp/seaglass/target/dx/seaglass-web/debug/web/public/index.html")

    # Verify WASM file is non-trivial (> 100KB)
    builder.succeed(
        "wasm_size=$(stat -c%s /tmp/seaglass/target/dx/seaglass-web/debug/web/public/wasm/seaglass-web_bg.wasm) && "
        "test $wasm_size -gt 102400"
    )
  '';
}
