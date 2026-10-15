# Opt-in Seaglass unit2nix build with the Onix Nix-owned kache rustc wrapper.
#
# Example:
#   cache_dir=/tmp/kache-nix-$USER-seaglass
#   cache_mode=1777
#   mkdir -p "$cache_dir"
#   chmod "$cache_mode" "$cache_dir"
#   nix build --impure --option extra-sandbox-paths "$cache_dir" \
#     --expr "import ./nix/kache-unit2nix.nix { cacheDir = \"$cache_dir\"; }" \
#     --no-link -L
{
  root ? ../.,
  system ? builtins.currentSystem,
  enableKache ? true,
  cacheDir ? "/var/cache/kache-nix",
  keySalt ? "seaglass-unit2nix-v1",
  package ? "seaglass-cli",
  unit2nixPackage ? null,
  bin ? null,
  buildAll ? false,
}:
let
  onixCoreSource = import ./onix-core-release-source.nix;
  kacheUnit2nix = import ./kache-unit2nix-lib.nix { inherit onixCoreSource; };
  seaglass = builtins.getFlake ("path:" + toString root);
  inherit (seaglass.inputs) nixpkgs rust-overlay unit2nix;

  pkgs = import nixpkgs {
    inherit system;
    overlays = [ rust-overlay.overlays.default ];
  };

  unitGraphRust = pkgs.rust-bin.nightly.latest.default;

  workspace = kacheUnit2nix.mkWorkspace {
    inherit
      system
      root
      pkgs
      unit2nix
      unitGraphRust
      enableKache
      cacheDir
      keySalt
      bin
      ;
    package = unit2nixPackage;
    extraCrateOverrides = {
      nickel-lang-core = attrs: {
        nativeBuildInputs = (attrs.nativeBuildInputs or [ ]) ++ [ pkgs.pkg-config ];
      };
    };
  };
in
if buildAll then workspace.allWorkspaceMembers else workspace.workspaceMembers.${package}.build
