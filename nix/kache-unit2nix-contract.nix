# Focused positive/negative contract for the Seaglass unit2nix kache seam.
{
  root ? ../.,
  system ? builtins.currentSystem,
}:
let
  releaseSource = import ./onix-core-release-source.nix;
  sourceContract = import ./onix-core-source.nix;
  kacheUnit2nix = import ./kache-unit2nix-lib.nix { onixCoreSource = releaseSource; };
  seaglass = builtins.getFlake ("path:" + toString root);
  pkgs = import seaglass.inputs.nixpkgs { inherit system; };

  fakeKache = pkgs.writeShellApplication {
    name = "kache";
    text = ''
      if [ -n "''${KACHE_NIX_TRACE:-}" ]; then
        {
          printf 'fake_kache_invoked=true\n'
          printf 'argv=%s\n' "$*"
          printf 'KACHE_KEY_SALT=%s\n' "''${KACHE_KEY_SALT:-}"
          printf 'KACHE_CACHE_DIR=%s\n' "''${KACHE_CACHE_DIR:-}"
        } >> "$KACHE_NIX_TRACE"
      fi
      exec "$@"
    '';
  };

  fakeRustc = pkgs.writeShellScriptBin "rustc" ''
    exec ${pkgs.rustc}/bin/rustc "$@"
  '';

  disabledMarker = pkgs.writeText "seaglass-unwrapped-build-rust-crate" "disabled\n";
  fakeBuildRustCrate = disabledMarker // {
    override =
      attrs:
      pkgs.writeText "seaglass-wrapped-build-rust-crate" ''
        rustc=${attrs.rustc}
      '';
  };

  fakeCratePkgs = pkgs // {
    rustc = fakeRustc;
    buildRustCrate = fakeBuildRustCrate;
  };

  enabledBuildRustCrate = kacheUnit2nix.mkBuildRustCrateForPkgs {
    inherit system;
    enableKache = true;
    kachePackage = fakeKache;
  } fakeCratePkgs;

  disabledBuildRustCrate = kacheUnit2nix.mkBuildRustCrateForPkgs {
    inherit system;
    enableKache = false;
  } fakeCratePkgs;
  sourceFreeKacheUnit2nix = import ./kache-unit2nix-lib.nix { };
  sourceFreeDisabledBuildRustCrate = sourceFreeKacheUnit2nix.mkBuildRustCrateForPkgs {
    inherit system;
    enableKache = false;
  } fakeCratePkgs;

  missingSource = builtins.tryEval sourceFreeKacheUnit2nix.validatedSource;
  floatingSource = sourceContract.classify {
    source = releaseSource // {
      revision = "main";
      ref = "git+${releaseSource.remote}?rev=main&shallow=1";
    };
  };
  releasePathSource = sourceContract.classify {
    source = {
      kind = "path";
      ref = "path:/tmp/onix-core";
    };
  };
  developmentPathSource = sourceContract.classify {
    mode = sourceContract.developmentMode;
    source = {
      kind = "path";
      ref = "path:/tmp/onix-core";
    };
  };
  mismatchedSource = sourceContract.classify {
    source = releaseSource // {
      revision = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    };
  };
in
assert kacheUnit2nix.validatedSource.releaseAllowed;
assert !missingSource.success;
assert !floatingSource.allowed;
assert !releasePathSource.allowed;
assert developmentPathSource.developmentAllowed;
assert !developmentPathSource.releaseAllowed;
assert !mismatchedSource.allowed;
pkgs.runCommand "seaglass-kache-unit2nix-contract" { } ''
  set -eu

  enabled_rust=$(sed -n 's/^rustc=//p' ${enabledBuildRustCrate})
  if [ -z "$enabled_rust" ]; then
    echo "positive: enabled path did not pass a wrapped rust package to buildRustCrate" >&2
    cat ${enabledBuildRustCrate} >&2
    exit 1
  fi

  if ! printf '%s\n' "$enabled_rust" | grep -Fq 'unit2nix-kache-rust'; then
    echo "positive: enabled rust package name does not show the kache wrapper seam" >&2
    printf '%s\n' "$enabled_rust" >&2
    exit 1
  fi

  if ! grep -Fxq 'disabled' ${disabledBuildRustCrate}; then
    echo "negative: disabled path should return the unwrapped buildRustCrate marker" >&2
    cat ${disabledBuildRustCrate} >&2
    exit 1
  fi
  if ! grep -Fxq 'disabled' ${sourceFreeDisabledBuildRustCrate}; then
    echo "positive: source-free disabled path should remain unwrapped" >&2
    cat ${sourceFreeDisabledBuildRustCrate} >&2
    exit 1
  fi

  if KACHE_NIX_CACHE_DIR="$PWD/missing-cache" "$enabled_rust/bin/rustc" -vV > missing-cache.stdout 2> missing-cache.stderr; then
    echo "negative: wrapped rustc unexpectedly succeeded without cache access" >&2
    exit 1
  fi
  if ! grep -Fq 'cache directory is not writable' missing-cache.stderr; then
    echo "negative: missing cache path did not report the expected diagnostic" >&2
    cat missing-cache.stderr >&2
    exit 1
  fi

  KACHE_NIX_DISABLED=1 KACHE_NIX_TRACE="$PWD/disabled.trace" "$enabled_rust/bin/rustc" -vV > disabled-rustc-version.txt
  if [ -s "$PWD/disabled.trace" ]; then
    echo "negative: KACHE_NIX_DISABLED=1 should bypass kache explicitly" >&2
    cat "$PWD/disabled.trace" >&2
    exit 1
  fi

  cache_dir="$PWD/cache"
  trace="$PWD/kache.trace"
  mkdir -p "$cache_dir"
  KACHE_NIX_CACHE_DIR="$cache_dir" KACHE_NIX_TRACE="$trace" "$enabled_rust/bin/rustc" -vV > wrapped-rustc-version.txt
  if ! grep -Fq 'fake_kache_invoked=true' "$trace"; then
    echo "positive: wrapped rustc did not invoke kache" >&2
    cat "$trace" >&2
    exit 1
  fi
  if ! grep -Fq "KACHE_CACHE_DIR=$cache_dir" "$trace"; then
    echo "positive: wrapped rustc did not export the configured cache dir" >&2
    cat "$trace" >&2
    exit 1
  fi
  if ! grep -Fq 'operator=${kacheUnit2nix.defaultKeySalt}' "$trace"; then
    echo "positive: wrapped rustc did not include the Seaglass key salt" >&2
    cat "$trace" >&2
    exit 1
  fi
  if grep -Fq '/home/brittonr/.cache/kache' "$trace"; then
    echo "negative: wrapper must not use the interactive user kache cache" >&2
    cat "$trace" >&2
    exit 1
  fi

  touch "$out"
''
