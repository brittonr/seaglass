# Shared helpers for opt-in Nix-owned kache wrapping of Seaglass unit2nix builds.
# Default flake packages stay unwrapped; callers opt in through nix/kache-unit2nix.nix.
{
  onixCoreSource ? null,
  sourceMode ? "release",
}:
let
  sourceContract = import ./onix-core-source.nix;
  validatedSource = sourceContract.requireAllowed {
    source = onixCoreSource;
    mode = sourceMode;
  };
  onixCore = builtins.getFlake validatedSource.ref;
  defaultCacheDir = "/var/cache/kache-nix";
  defaultKeySalt = "seaglass-unit2nix-v1";

  mkKacheLib =
    {
      lib,
      pkgs,
      kachePackage,
    }:
    import (onixCore.outPath + "/lib/kache-nix-rust.nix") {
      inherit lib pkgs kachePackage;
    };

  mkWrappedRust =
    {
      cratePkgs,
      kachePackage,
      cacheDir,
      keySalt,
    }:
    let
      kacheLib = mkKacheLib {
        lib = cratePkgs.lib;
        pkgs = cratePkgs;
        inherit kachePackage;
      };
    in
    kacheLib.mkWrappedRustPackage {
      name = "seaglass-${cratePkgs.stdenv.hostPlatform.system}-unit2nix-kache-rust";
      rust = cratePkgs.rustc;
      inherit cacheDir keySalt;
    };

  mkBuildRustCrateForPkgs =
    {
      system,
      enableKache ? false,
      cacheDir ? defaultCacheDir,
      keySalt ? defaultKeySalt,
      kachePackage ? null,
    }:
    cratePkgs:
    if enableKache then
      let
        resolvedKachePackage =
          if kachePackage == null then onixCore.packages.${system}.kache else kachePackage;
        wrappedRust = mkWrappedRust {
          inherit cratePkgs cacheDir keySalt;
          kachePackage = resolvedKachePackage;
        };
      in
      cratePkgs.buildRustCrate.override { rustc = wrappedRust; }
    else
      cratePkgs.buildRustCrate;

  mkWorkspace =
    {
      system,
      root,
      pkgs,
      unit2nix,
      unitGraphRust,
      enableKache ? false,
      cacheDir ? defaultCacheDir,
      keySalt ? defaultKeySalt,
      kachePackage ? null,
      extraCrateOverrides ? { },
      package ? null,
      bin ? null,
      workspace ? true,
    }:
    unit2nix.lib.${system}.buildFromUnitGraphAuto (
      {
        inherit
          pkgs
          extraCrateOverrides
          workspace
          ;
        src = root;
        rustToolchain = unitGraphRust;
        buildRustCrateForPkgs = mkBuildRustCrateForPkgs {
          inherit
            system
            enableKache
            cacheDir
            keySalt
            kachePackage
            ;
        };
      }
      // pkgs.lib.optionalAttrs (package != null) { inherit package; }
      // pkgs.lib.optionalAttrs (bin != null) { inherit bin; }
    );
in
{
  inherit
    defaultCacheDir
    defaultKeySalt
    mkBuildRustCrateForPkgs
    sourceContract
    validatedSource
    mkWorkspace
    ;
}
