{
  description = "Seaglass — data transformation pipelines";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    unit2nix.url = "github:brittonr/unit2nix";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    octet = {
      url = "github:OnixResearch/octet/d87153a1bbfe4c3469b2dee6fb5512eafa812d88";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.rust-overlay.follows = "rust-overlay";
      inputs.flake-utils.follows = "flake-utils";
    };
    # r[impl lifecycle-authoring.cairn-source-identity]
    # r[verify lifecycle-authoring.cairn-source-identity.scenario.reviewed-update]
    # r[verify lifecycle-authoring.cairn-source-identity.scenario.manual-lock-edit]
    cairn = {
      url = "github:OnixResearch/cairn";
      # Keep Cairn's reviewed Nickel evaluator cohort instead of substituting Seaglass's Nixpkgs input.
      inputs.nixpkgs.url = "github:NixOS/nixpkgs/9cf7092bdd603554bd8b63c216e8943cf9b12512";
    };
    execution-graph = {
      url = "git+https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git?rev=03736f1ec46c377ff86b451260ad68aa70ff3b0b";
      flake = false;
    };
    nickel-eval = {
      url = "git+https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git?ref=refs/namespaces/z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx/refs/tags/seaglass-literal-strings-20261028&rev=d718bb544dfea9fdccf2d2844b55fd045df61bbf";
      flake = false;
    };
    content-identity-core = {
      url = "git+https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git?rev=f4712fb23acfc8333d205f43c9086e8b9d5f2601";
      flake = false;
    };
    durable-file-publication = {
      url = "git+https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git?rev=c57f01d9d80f27d4893961d75a31bf9c95d1f6c8";
      flake = false;
    };
    docking-layout = {
      url = "git+https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git?rev=8b60a86589081bfa28de137e9223922fd2715c19";
      flake = false;
    };
    kamacite = {
      url = "git+ssh://git@github.com/OnixResearch/kamacite.git?rev=b21732a7458b660367f7281c717a5acc3f8c8190";
      flake = false;
    };
    rats-src = {
      url = "github:brittonr/rats/76e915ae47947f24eef79045055c8f0b03102df6";
      flake = false;
    };
  };

  outputs =
    {
      nixpkgs,
      unit2nix,
      flake-utils,
      rust-overlay,
      octet,
      cairn,
      execution-graph,
      nickel-eval,
      content-identity-core,
      durable-file-publication,
      docking-layout,
      kamacite,
      rats-src,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ rust-overlay.overlays.default ];
        pkgs = import nixpkgs { inherit system overlays; };
        cairnArtifactGitUrl = "ssh://git@github.com/OnixResearch/onix-artifact.git";
        cairnArtifactInput = cairn.inputs.artifact;
        cairnArtifactRevision = "e41340bec587b6d049b5cc518ec7db925dde84be";
        cairnArtifactNarHash = "sha256-2cM912L2YXVnVX9LquwhAPKyjPP/z/oFQRe7Qq9bHHE=";
        cairnFlakeLock = builtins.fromJSON (builtins.readFile "${cairn}/flake.lock");
        cairnLockedArtifact = cairnFlakeLock.nodes.artifact.locked;
        mismatchedCairnArtifactRevision = "0000000000000000000000000000000000000000";
        cairnArtifactRequestMatches =
          args: args.url == cairnArtifactGitUrl && args.rev == cairnArtifactRevision;
        cairnFetchGit =
          args: if cairnArtifactRequestMatches args then cairnArtifactInput else pkgs.fetchgit args;
        importCairnCargoLock =
          pkgs.callPackage "${pkgs.path}/pkgs/build-support/rust/import-cargo-lock.nix"
            {
              fetchgit = cairnFetchGit;
            };
        cairnCargoDeps = importCairnCargoLock {
          lockFile = "${cairn}/Cargo.lock";
          outputHashes = {
            "artifact-auth-core-0.1.0" = "sha256-2cM912L2YXVnVX9LquwhAPKyjPP/z/oFQRe7Qq9bHHE=";
            "artifact-auth-ed25519-0.1.0" = "sha256-2cM912L2YXVnVX9LquwhAPKyjPP/z/oFQRe7Qq9bHHE=";
            "nickel-export-core-0.1.0" = "sha256-dV4+/jghpJ89F5DHprdjxyru8kllMAurS2DsBGn/ibA=";
            "rat-canvas-0.1.0" = "sha256-WHMtm38pQirmjZ/5Ua0unGhj4pIDaEixXG1pBUYWmTQ=";
            "rat-nodegraph-0.1.0" = "sha256-WHMtm38pQirmjZ/5Ua0unGhj4pIDaEixXG1pBUYWmTQ=";
          };
        };
        cairnPackage = cairn.packages.${system}.cairn.overrideAttrs (old: {
          cargoDeps = cairnCargoDeps;
          passthru = (old.passthru or { }) // {
            usesReviewedArtifactInput = true;
          };
        });
        cairnArtifactSourceRoutingCheck =
          assert cairnLockedArtifact.rev == cairnArtifactRevision;
          assert cairnLockedArtifact.narHash == cairnArtifactNarHash;
          assert cairnArtifactInput.narHash == cairnArtifactNarHash;
          assert cairnArtifactRequestMatches {
            url = cairnArtifactGitUrl;
            rev = cairnArtifactRevision;
          };
          assert
            !(cairnArtifactRequestMatches {
              url = cairnArtifactGitUrl;
              rev = mismatchedCairnArtifactRevision;
            });
          assert cairnPackage.passthru.usesReviewedArtifactInput;
          pkgs.runCommand "seaglass-cairn-artifact-source-routing" { } ''
            test -d ${cairnArtifactInput}
            touch "$out"
          '';
        rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        # `cargo build --unit-graph` is still unstable, so unit2nix auto mode
        # needs nightly only for generating the plan. The actual crate builds
        # continue to use the normal Nix Rust toolchain plumbing.
        unitGraphRust = pkgs.rust-bin.nightly.latest.default;
        unit2nixRatsSrc = pkgs.runCommand "seaglass-unit2nix-rats-source" { } ''
          cp -r ${rats-src} "$out"
          chmod -R u+w "$out"
          substituteInPlace "$out/Cargo.toml" "$out/meteorite/Cargo.toml" \
            --replace-fail 'ssh://git@github.com/DioxusLabs/components.git' 'https://github.com/DioxusLabs/components.git'
        '';
        unit2nixSrc = pkgs.runCommand "seaglass-unit2nix-source" { } ''
          cp -r ${./.} "$out"
          chmod -R u+w "$out"
          workspace_manifest="$out/Cargo.toml"
          substituteInPlace "$workspace_manifest" \
            --replace-fail 'docking-layout = { git = "https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git", rev = "8b60a86589081bfa28de137e9223922fd2715c19" }' 'docking-layout = { path = "../docking-layout" }'
          manifest="$out/seaglass-ui/Cargo.toml"
          substituteInPlace "$manifest" \
            --replace-fail 'met-core = { git = "ssh://git@github.com/brittonr/rats.git", rev = "76e915ae47947f24eef79045055c8f0b03102df6" }' 'met-core = { path = "../../rats-src/meteorite/crates/met-core" }' \
            --replace-fail 'met-layout = { git = "ssh://git@github.com/brittonr/rats.git", rev = "76e915ae47947f24eef79045055c8f0b03102df6" }' 'met-layout = { path = "../../rats-src/meteorite/crates/met-layout" }' \
            --replace-fail 'met-overlay = { git = "ssh://git@github.com/brittonr/rats.git", rev = "76e915ae47947f24eef79045055c8f0b03102df6", default-features = false }' 'met-overlay = { path = "../../rats-src/meteorite/crates/met-overlay", default-features = false }' \
            --replace-fail 'met-widgets = { git = "ssh://git@github.com/brittonr/rats.git", rev = "76e915ae47947f24eef79045055c8f0b03102df6", default-features = false }' 'met-widgets = { path = "../../rats-src/meteorite/crates/met-widgets", default-features = false }'
          graph_manifest="$out/seaglass-types/Cargo.toml"
          substituteInPlace "$graph_manifest" \
            --replace-fail 'seaglass-execution-graph = { package = "execution-graph-core", git = "https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git", rev = "03736f1ec46c377ff86b451260ad68aa70ff3b0b" }' 'seaglass-execution-graph = { package = "execution-graph-core", path = "../../execution-graph" }'
          nickel_manifest="$out/seaglass-nickel-eval/Cargo.toml"
          substituteInPlace "$nickel_manifest" \
            --replace-fail 'radicle-nickel-eval = { package = "nickel-eval", git = "https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git", rev = "refs/namespaces/z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx/refs/tags/seaglass-literal-strings-20261028" }' 'radicle-nickel-eval = { package = "nickel-eval", path = "../../nickel-eval" }'
          identity_manifest="$out/seaglass-content-identity/Cargo.toml"
          substituteInPlace "$identity_manifest" \
            --replace-fail 'content-identity-core = { git = "https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git", rev = "f4712fb23acfc8333d205f43c9086e8b9d5f2601" }' 'content-identity-core = { path = "../../content-identity-core" }'
          publication_manifest="$out/seaglass-platform/Cargo.toml"
          substituteInPlace "$publication_manifest" \
            --replace-fail 'durable-file-publication = { git = "https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git", rev = "c57f01d9d80f27d4893961d75a31bf9c95d1f6c8" }' 'durable-file-publication = { path = "../../durable-file-publication" }'
          preserves_manifest="$out/seaglass-preserves/Cargo.toml"
          substituteInPlace "$preserves_manifest" \
            --replace-fail 'kamacite-core = { git = "ssh://git@github.com/OnixResearch/kamacite.git", rev = "b21732a7458b660367f7281c717a5acc3f8c8190" }' 'kamacite-core = { path = "../../kamacite/crates/kamacite-core" }'
          substituteInPlace "$out/Cargo.lock" \
            --replace-fail 'source = "git+ssh://git@github.com/DioxusLabs/components.git?rev=ccdb07f69383de008a0afadda0e5ab7ec14c1a9c#ccdb07f69383de008a0afadda0e5ab7ec14c1a9c"' 'source = "git+https://github.com/DioxusLabs/components.git?rev=ccdb07f69383de008a0afadda0e5ab7ec14c1a9c#ccdb07f69383de008a0afadda0e5ab7ec14c1a9c"' \
            --replace-fail 'source = "git+ssh://git@github.com/brittonr/rats.git?rev=76e915ae47947f24eef79045055c8f0b03102df6#76e915ae47947f24eef79045055c8f0b03102df6"' "" \
            --replace-fail 'source = "git+https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git?rev=03736f1ec46c377ff86b451260ad68aa70ff3b0b#03736f1ec46c377ff86b451260ad68aa70ff3b0b"' "" \
            --replace-fail 'source = "git+https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git?rev=refs%2Fnamespaces%2Fz6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx%2Frefs%2Ftags%2Fseaglass-literal-strings-20261028#d718bb544dfea9fdccf2d2844b55fd045df61bbf"' "" \
            --replace-fail 'source = "git+https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git?rev=f4712fb23acfc8333d205f43c9086e8b9d5f2601#f4712fb23acfc8333d205f43c9086e8b9d5f2601"' "" \
            --replace-fail 'source = "git+https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git?rev=c57f01d9d80f27d4893961d75a31bf9c95d1f6c8#c57f01d9d80f27d4893961d75a31bf9c95d1f6c8"' "" \
            --replace-fail 'source = "git+https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git?rev=8b60a86589081bfa28de137e9223922fd2715c19#8b60a86589081bfa28de137e9223922fd2715c19"' "" \
            --replace-fail 'source = "git+ssh://git@github.com/OnixResearch/kamacite.git?rev=b21732a7458b660367f7281c717a5acc3f8c8190#b21732a7458b660367f7281c717a5acc3f8c8190"' ""
        '';
        withPreservesSchemas = attrs: {
          preBuild = (attrs.preBuild or "") + ''
            mkdir -p ../schemas
            ln -s ${./schemas/preserves} ../schemas/preserves
          '';
        };
        withKamaciteProfile = attrs: {
          preBuild = (attrs.preBuild or "") + ''
            mkdir -p generated
            cp ${kamacite}/adapters/spacewasm-mvp/generated/profile.json \
              generated/profile.json
            substituteInPlace src/spacewasm.rs \
              --replace-fail \
              '../../../adapters/spacewasm-mvp/generated/profile.json' \
              '../generated/profile.json'
          '';
        };
        withRatsThemeArtifacts = attrs: {
          preBuild = (attrs.preBuild or "") + ''
            mkdir -p ../themes ../meteorite/crates/met-core/generated
            cp ${unit2nixRatsSrc}/themes/rats-theme-tokens.ncl \
              ../themes/rats-theme-tokens.ncl
            cp ${unit2nixRatsSrc}/meteorite/crates/met-core/generated/adaptive-theme-tokens.css \
              ../meteorite/crates/met-core/generated/adaptive-theme-tokens.css
          '';
        };
        # unit2nix applies crate overrides before its test-only buildTests override.
        withScriptToolsTestFixtures = attrs: {
          preBuild = (attrs.preBuild or "") + ''
            mkdir -p ../docs ../advisory-review
            ln -s ${unit2nixSrc}/docs/fixtures ../docs/fixtures
            ln -s ${unit2nixSrc}/nix ../nix
            ln -s ${unit2nixSrc}/advisory-review/generated ../advisory-review/generated
          '';
        };
        unit2nixCrateOverrides = {
          kamacite-core = withKamaciteProfile;
          ratcore = withRatsThemeArtifacts;
          nickel-lang-core = attrs: {
            nativeBuildInputs = (attrs.nativeBuildInputs or [ ]) ++ [ pkgs.pkg-config ];
          };
          seaglass-mapping = withPreservesSchemas;
          seaglass-registry-model = withPreservesSchemas;
          seaglass-types = withPreservesSchemas;
          seaglass-validation-io = withPreservesSchemas;
          seaglass-script-tools = withScriptToolsTestFixtures;
        };
        unit2nixCommon = {
          inherit pkgs;
          src = unit2nixSrc;
          rustToolchain = unitGraphRust;
          externalSources = {
            "../execution-graph" = execution-graph;
            "../nickel-eval" = nickel-eval;
            "../content-identity-core" = content-identity-core;
            "../durable-file-publication" = durable-file-publication;
            "../docking-layout" = docking-layout;
            "../kamacite" = kamacite;
            "../rats-src" = unit2nixRatsSrc;
          };
          noLocked = true;
          extraCrateOverrides = unit2nixCrateOverrides;
        };
        ws = unit2nix.lib.${system}.buildFromUnitGraphAuto (
          unit2nixCommon
          // {
            workspace = true;
          }
        );

        scriptTool =
          bin:
          unit2nix.lib.${system}.buildFromUnitGraphAuto (
            unit2nixCommon
            // {
              inherit bin;
              package = "seaglass-script-tools";
            }
          );
        componentPurityTool = scriptTool "check-component-purity";
        wasmTimeTool = scriptTool "check-wasm-time";
        h3ProxyTool = unit2nix.lib.${system}.buildFromUnitGraphAuto (
          unit2nixCommon
          // {
            package = "seaglass-h3-proxy";
            bin = "seaglass-h3-proxy";
          }
        );
        unit2nixSourceRoutingCheck = pkgs.runCommand "seaglass-unit2nix-source-routing-check" { } ''
          workspace_manifest="${unit2nixSrc}/Cargo.toml"
          manifest="${unit2nixSrc}/seaglass-ui/Cargo.toml"
          lock="${unit2nixSrc}/Cargo.lock"
          graph_manifest="${unit2nixSrc}/seaglass-types/Cargo.toml"
          nickel_manifest="${unit2nixSrc}/seaglass-nickel-eval/Cargo.toml"
          identity_manifest="${unit2nixSrc}/seaglass-content-identity/Cargo.toml"
          publication_manifest="${unit2nixSrc}/seaglass-platform/Cargo.toml"
          preserves_manifest="${unit2nixSrc}/seaglass-preserves/Cargo.toml"
          rats_workspace_manifest="${unit2nixRatsSrc}/meteorite/Cargo.toml"
          test -f "${unit2nixRatsSrc}/themes/rats-theme-tokens.ncl"
          test -f "${unit2nixRatsSrc}/meteorite/crates/met-core/generated/adaptive-theme-tokens.css"
          grep -Fqx 'docking-layout = { path = "../docking-layout" }' "$workspace_manifest"
          grep -Fqx 'met-core = { path = "../../rats-src/meteorite/crates/met-core" }' "$manifest"
          grep -Fqx 'met-layout = { path = "../../rats-src/meteorite/crates/met-layout" }' "$manifest"
          grep -Fqx 'met-overlay = { path = "../../rats-src/meteorite/crates/met-overlay", default-features = false }' "$manifest"
          grep -Fqx 'met-widgets = { path = "../../rats-src/meteorite/crates/met-widgets", default-features = false }' "$manifest"
          grep -Fqx 'seaglass-execution-graph = { package = "execution-graph-core", path = "../../execution-graph" }' "$graph_manifest"
          grep -Fqx 'radicle-nickel-eval = { package = "nickel-eval", path = "../../nickel-eval" }' "$nickel_manifest"
          grep -Fqx 'content-identity-core = { path = "../../content-identity-core" }' "$identity_manifest"
          grep -Fqx 'durable-file-publication = { path = "../../durable-file-publication" }' "$publication_manifest"
          grep -Fqx 'kamacite-core = { path = "../../kamacite/crates/kamacite-core" }' "$preserves_manifest"
          if grep -Fq 'git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a' "$graph_manifest" "$lock"; then
            echo "generated unit2nix source retained the execution-graph Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F' "$nickel_manifest" "$lock"; then
            echo "generated unit2nix source retained the nickel-eval Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq' "$identity_manifest" "$lock"; then
            echo "generated unit2nix source retained the content-identity-core Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM' "$publication_manifest" "$lock"; then
            echo "generated unit2nix source retained the durable-file-publication Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq' "$workspace_manifest" "$lock"; then
            echo "generated unit2nix source retained the docking-layout Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'github.com/OnixResearch/kamacite' "$preserves_manifest" "$lock"; then
            echo "generated unit2nix source retained the Kamacite Git dependency" >&2
            exit 1
          fi
          if grep -Fq 'ssh://git@github.com/brittonr/rats.git' "$manifest" "$lock"; then
            echo "generated unit2nix source retained the Rats SSH dependency" >&2
            exit 1
          fi
          if grep -Fq 'ssh://git@github.com/DioxusLabs/components.git' "$lock"; then
            echo "generated unit2nix lock retained the sandbox-incompatible Dioxus SSH dependency" >&2
            exit 1
          fi
          grep -Fqx 'dioxus-primitives = { git = "https://github.com/DioxusLabs/components.git", rev = "ccdb07f69383de008a0afadda0e5ab7ec14c1a9c", package = "dioxus-primitives" }' "$rats_workspace_manifest"
          if grep -Fq 'ssh://git@github.com/DioxusLabs/components.git' "$rats_workspace_manifest"; then
            echo "generated unit2nix Rats source retained the sandbox-incompatible Dioxus SSH dependency" >&2
            exit 1
          fi
          touch "$out"
        '';
        unit2nixGitSourceCheck =
          let
            cargoLock = unit2nixSrc + "/Cargo.lock";
            packages = (pkgs.lib.importTOML cargoLock).package;
            hashes = builtins.fromJSON (builtins.readFile (unit2nixSrc + "/crate-hashes.json"));
            vendor = import (unit2nix + "/lib/vendor.nix") {
              inherit pkgs cargoLock;
              gitObjectHashesJson = unit2nixSrc + "/git-object-hashes.json";
            };
            fetchSource = import (unit2nix + "/lib/fetch-source.nix") {
              inherit pkgs;
              src = unit2nixSrc;
            };
            verifyGitPackage =
              name:
              let
                package = pkgs.lib.findFirst (p: p.name == name) (throw "Missing Git package ${name}") packages;
                sourceBase = builtins.head (pkgs.lib.splitString "#" (pkgs.lib.removePrefix "git+" package.source));
                url = builtins.head (pkgs.lib.splitString "?" sourceBase);
                rev = builtins.elemAt (pkgs.lib.splitString "#" package.source) 1;
                hashKey = "${sourceBase}#${name}@${package.version}";
                repo = pkgs.lib.findFirst (
                  entry: entry.url == url && entry.rev == rev
                ) (throw "Missing Git object repository for ${name}") vendor.gitCheckouts;
                tree = fetchSource {
                  crateName = name;
                  version = package.version;
                  source = {
                    type = "git";
                    inherit url rev;
                    sha256 = hashes.${hashKey};
                  };
                };
              in
              ''
                if [ -e ${tree}/.git ]; then
                  echo "${name}: source-tree fetch unexpectedly retained .git" >&2
                  exit 1
                fi
                git init -q "$TMPDIR/reindex-${name}"
                git --git-dir="$TMPDIR/reindex-${name}/.git" --work-tree=${tree} add -A -f
                echo "${name}: comparing source tree with exact Git revision"
                actual="$(git --git-dir="$TMPDIR/reindex-${name}/.git" write-tree)"
                expected="$(git --git-dir=${repo.src}/.git rev-parse '${rev}^{tree}')"
                if [ "$actual" != "$expected" ]; then
                  echo "${name}: source tree $actual differs from pinned revision tree $expected" >&2
                  exit 1
                fi
              '';
          in
          pkgs.runCommand "seaglass-unit2nix-git-source-check" { nativeBuildInputs = [ pkgs.git ]; } ''
            ${verifyGitPackage "dioxus-primitives"}
            ${verifyGitPackage "differential-execution-core"}
            touch "$out"
          '';
        unit2nixPreservesSchemaCheck = pkgs.runCommand "seaglass-unit2nix-preserves-schema-check" { } ''
          test -e ${ws.workspaceMembers."seaglass-mapping".build}
          test -e ${ws.workspaceMembers."seaglass-registry-model".build}
          test -e ${ws.workspaceMembers."seaglass-types".build}
          test -e ${ws.workspaceMembers."seaglass-validation-io".build}

          test -f ${unit2nixSrc}/schemas/preserves/mapping-document.prs
          test -f ${unit2nixSrc}/schemas/preserves/plugin-abi.prs
          test -f ${unit2nixSrc}/schemas/preserves/schema-discovery-catalog.prs
          test -f ${unit2nixSrc}/schemas/preserves/validation-rules.prs

          for crate in seaglass-mapping seaglass-registry-model seaglass-types seaglass-validation-io; do
            if test -e "${unit2nixSrc}/$crate/schemas/preserves"; then
              echo "unit2nix schema routing duplicated the canonical Preserves schemas into $crate" >&2
              exit 1
            fi
          done
          touch "$out"
        '';
        cairnTraceabilityCheck =
          let
            generatedPolicy = builtins.fromJSON (builtins.readFile ./cairn-policy/generated/cairn-policy.json);
            selectedProfile = pkgs.lib.findFirst (
              profile: profile.id == "seaglass-workspace"
            ) null generatedPolicy.traceability_policy.profiles;
            workspaceRoots = builtins.filter (
              member: !(pkgs.lib.hasPrefix "vendor/" member)
            ) (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.members;
            supplementalRoots = [
              "advisory-review"
              "cairn-policy"
              "flake.nix"
              "scripts"
              "test-support"
              "tests"
            ];
            expectedRoots = builtins.sort builtins.lessThan (
              pkgs.lib.unique (workspaceRoots ++ supplementalRoots)
            );
            rootsMatch = roots: expectedRoots == builtins.sort builtins.lessThan (pkgs.lib.unique roots);
            actualRoots = map (source: source.root) selectedProfile.evidence_sources;
            missingRootFixture = builtins.tail expectedRoots;
            profileRootsMatch = rootsMatch actualRoots;
            missingRootFixtureRejected = !(rootsMatch missingRootFixture);
          in
          assert selectedProfile != null;
          assert profileRootsMatch;
          assert missingRootFixtureRejected;
          # r[verify lifecycle-authoring.repository-traceability-profile.scenario.profile-drift]
          # r[verify lifecycle-authoring.repository-traceability-profile.scenario.marker-compatibility]
          # r[verify lifecycle-authoring.repository-traceability-profile.scenario.coverage-gate]
          # r[verify lifecycle-authoring.cairn-policy-compatibility.scenario.current-policy]
          # r[verify lifecycle-authoring.cairn-policy-compatibility.scenario.missing-output-path]
          # r[verify lifecycle-authoring.cairn-policy-compatibility.scenario.stale-generated-policy]
          pkgs.runCommand "seaglass-cairn-traceability-check"
            {
              nativeBuildInputs = [
                pkgs.nickel
                cairnPackage
              ];
            }
            ''
              cp -r ${./cairn-policy} cairn-policy
              chmod -R u+w cairn-policy
              nickel export --format json cairn-policy/default.ncl > rendered-policy.json
              cmp rendered-policy.json cairn-policy/generated/cairn-policy.json
              nickel export --format json \
                cairn-policy/fixtures/valid-workflow-profiles.ncl \
                > valid-workflow-profiles.json
              for fixture in \
                invalid-traceability-profile \
                invalid-workflow-missing-output-path \
                invalid-workflow-output-path-type \
                invalid-workflow-unsafe-output-path; do
                if nickel export --format json "cairn-policy/fixtures/$fixture.ncl" \
                  > "$fixture.json" 2> "$fixture.log"; then
                  echo "$fixture unexpectedly passed its Nickel contract" >&2
                  exit 1
                fi
              done
              nickel export --format json \
                cairn-policy/fixtures/invalid-workflow-unsupported-profile.ncl \
                > invalid-workflow-unsupported-profile.json
              if cairn validate \
                --root ${./.} \
                --policy invalid-workflow-unsupported-profile.json; then
                echo "unsupported workflow profile unexpectedly passed Cairn validation" >&2
                exit 1
              fi
              cairn validate \
                --root ${./.} \
                --policy ${./cairn-policy/generated/cairn-policy.json}
              cairn traceability coverage \
                --root ${./.} \
                --policy ${./cairn-policy/generated/cairn-policy.json} \
                --json
              touch "$out"
            '';

        # r[verify pipeline-execution.generic-execution-graph-core.scenario.vendor-boundary]
        # r[verify pipeline-execution.radicle-execution-graph-source.admission]
        # r[verify pipeline-execution.radicle-execution-graph-source.admission.scenario.accepted]
        # r[verify pipeline-execution.radicle-execution-graph-source.admission.scenario.rejected]
        # r[verify pipeline-execution.radicle-execution-graph-source.authority]
        # r[verify pipeline-execution.radicle-execution-graph-source.authority.scenario.denied]
        # r[verify pipeline-execution.radicle-execution-graph-source.cutover]
        # r[verify pipeline-execution.radicle-execution-graph-source.cutover.scenario.accepted]
        # r[verify pipeline-execution.radicle-execution-graph-source.cutover.scenario.non-claim]
        executionGraphSourceCheck =
          let
            revision = "03736f1ec46c377ff86b451260ad68aa70ff3b0b";
            rid = "rad:z2oYsb9jGTyp68BKYhzpivY1eK58a";
            sourceUrl = "https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git";
            archiveBlake3 = "4b5aa3756369236fc82fbbf501d35993cfa208f142694cdd30ca370d6241192c";
            receiptBlake3 = "8d4d3762bc0a8eddffb9a234ac4ff052450a5ca45837687174da57fabbfa6787";
            cutoverBlake3 = "028fd55e06d8d225c57963f6af8fd00619cd2a8755bdefa0d69975a57d54cb7f";
            narHash = "sha256-SzdJGsS631Hk3CbPLThz+2YPgvdoB1cXb3BPusJTX8I=";
          in
          pkgs.runCommand "seaglass-execution-graph-source"
            {
              nativeBuildInputs = with pkgs; [
                b3sum
                coreutils
                diffutils
                gnugrep
                jq
                nickel
              ];
            }
            ''
              source_root=${execution-graph}
              test -f "$source_root/Cargo.toml"
              test -f "$source_root/src/lib.rs"
              grep -Fqx 'name = "execution-graph-core"' "$source_root/Cargo.toml"
              grep -Fqx 'license = "AGPL-3.0-or-later"' "$source_root/Cargo.toml"
              test "$(b3sum "$source_root/src/lib.rs" | cut -d ' ' -f 1)" = '91450b94f6256c71057507b6ae97f63e505dc57377198be38087530bedefccb4'

              test ! -e ${./.}/seaglass-execution-graph
              grep -Fqx 'seaglass-execution-graph = { package = "execution-graph-core", git = "${sourceUrl}", rev = "${revision}" }' ${./seaglass-types/Cargo.toml}
              grep -Fq 'git+${sourceUrl}?rev=${revision}#${revision}' ${./Cargo.lock}
              grep -Fq 'url = "git+${sourceUrl}?rev=${revision}";' ${./flake.nix}

              jq -e \
                --arg revision '${revision}' \
                --arg source_url '${sourceUrl}' \
                --arg nar_hash '${narHash}' \
                '.nodes["execution-graph"].locked.rev == $revision and .nodes["execution-graph"].locked.url == $source_url and .nodes["execution-graph"].locked.narHash == $nar_hash and .nodes["execution-graph"].original.rev == $revision' \
                ${./flake.lock} > /dev/null

              receipt=${./evidence/radicle/execution-graph-source-admission-v1.json}
              actual_receipt_hash="$(b3sum "$receipt" | cut -d ' ' -f 1)"
              test "$actual_receipt_hash" = '${receiptBlake3}'
              test "$actual_receipt_hash" = "$(cat ${./evidence/radicle/execution-graph-source-admission-v1.blake3})"
              nickel export --format json ${./evidence/radicle/execution-graph-source-admission-v1.ncl} \
                | jq -S . > "$TMPDIR/admission.json"
              cmp "$receipt" "$TMPDIR/admission.json"
              jq -e \
                --arg rid '${rid}' \
                --arg revision '${revision}' \
                --arg source_hash '${archiveBlake3}' \
                '.status == "accepted" and .repository.rid == $rid and .repository.reviewed_commit == $revision and .repository.source_archive_blake3 == $source_hash and .availability.github_fallback_configured == false' \
                "$receipt" > /dev/null

              cutover=${./evidence/radicle/execution-graph-cutover-v1.json}
              test "$(b3sum "$cutover" | cut -d ' ' -f 1)" = '${cutoverBlake3}'
              test "$(cat ${./evidence/radicle/execution-graph-cutover-v1.blake3})" = '${cutoverBlake3}'
              nickel export --format json ${./evidence/radicle/execution-graph-cutover-v1.ncl} \
                | jq -S . > "$TMPDIR/cutover.json"
              cmp "$cutover" "$TMPDIR/cutover.json"
              jq -e \
                --arg rid '${rid}' \
                --arg revision '${revision}' \
                '.status == "accepted" and .repository.rid == $rid and .repository.reviewed_commit == $revision and .cargo.embedded_source_present == false and .cargo.fallback_configured == false' \
                "$cutover" > /dev/null

              if grep -R -F 'github.com/OnixResearch/execution-graph' ${./Cargo.toml} ${./Cargo.lock} ${./flake.lock} ${./seaglass-types/Cargo.toml}; then
                echo "forbidden execution-graph GitHub fallback" >&2
                exit 1
              fi

              touch "$out"
            '';
        nickelEvalSourceCheck =
          let
            revision = "d718bb544dfea9fdccf2d2844b55fd045df61bbf";
            sourceUrl = "https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git";
            reference = "refs/namespaces/z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx/refs/tags/seaglass-literal-strings-20261028";
            encodedReference = builtins.replaceStrings [ "/" ] [ "%2F" ] reference;
          in
          pkgs.runCommand "seaglass-nickel-eval-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
            test -f ${nickel-eval}/Cargo.toml
            test -f ${nickel-eval}/LICENSE
            grep -Fqx 'name = "nickel-eval"' ${nickel-eval}/Cargo.toml
            grep -Fqx 'license = "MIT"' ${nickel-eval}/Cargo.toml
            grep -Fqx 'radicle-nickel-eval = { package = "nickel-eval", git = "${sourceUrl}", rev = "${reference}" }' ${./seaglass-nickel-eval/Cargo.toml}
            grep -Fq 'git+${sourceUrl}?rev=${encodedReference}#${revision}' ${./Cargo.lock}
            jq -e \
              --arg revision '${revision}' \
              --arg source_url '${sourceUrl}' \
              '.nodes["nickel-eval"].locked.rev == $revision and .nodes["nickel-eval"].locked.url == $source_url and .nodes["nickel-eval"].original.rev == $revision' \
              ${./flake.lock} > /dev/null
            if grep -R -F 'github.com/OnixResearch/nickel-eval' ${./Cargo.toml} ${./Cargo.lock} ${./flake.lock} ${./seaglass-nickel-eval/Cargo.toml}; then
              echo "forbidden nickel-eval GitHub fallback" >&2
              exit 1
            fi
            touch "$out"
          '';
        kamaciteSourceCheck =
          let
            revision = "b21732a7458b660367f7281c717a5acc3f8c8190";
            sourceUrl = "ssh://git@github.com/OnixResearch/kamacite.git";
          in
          pkgs.runCommand "seaglass-kamacite-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
            test -f ${kamacite}/Cargo.toml
            test -f ${kamacite}/crates/kamacite-core/LICENSE-MIT
            test -f ${kamacite}/crates/kamacite-core/LICENSE-APACHE
            test -f ${kamacite}/crates/kamacite-core/Cargo.toml
            grep -Fqx 'name = "kamacite-core"' ${kamacite}/crates/kamacite-core/Cargo.toml
            grep -Fqx $'package\tcrates/kamacite-core/Cargo.toml\tMIT OR Apache-2.0' ${kamacite}/license-policy.tsv
            grep -Fqx 'kamacite-core = { git = "${sourceUrl}", rev = "${revision}" }' ${./seaglass-preserves/Cargo.toml}
            grep -Fq 'git+${sourceUrl}?rev=${revision}#${revision}' ${./Cargo.lock}
            jq -e \
              --arg revision '${revision}' \
              --arg source_url '${sourceUrl}' \
              '.nodes.kamacite.locked.rev == $revision and .nodes.kamacite.locked.url == $source_url and .nodes.kamacite.original.rev == $revision' \
              ${./flake.lock} > /dev/null
            if grep -R -F 'kamacite-core = { path =' ${./Cargo.toml} ${./seaglass-preserves/Cargo.toml}; then
              echo "forbidden Kamacite sibling-path dependency" >&2
              exit 1
            fi
            if grep -E 'PackedReader|TextReader|PackedWriter|NextToken|struct Frame' ${./seaglass-preserves/src}/*.rs; then
              echo "Seaglass retained duplicate Preserves codec mechanics" >&2
              exit 1
            fi
            touch "$out"
          '';
        durableFilePublicationSourceCheck =
          let
            revision = "c57f01d9d80f27d4893961d75a31bf9c95d1f6c8";
            sourceUrl = "https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git";
          in
          pkgs.runCommand "seaglass-durable-file-publication-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
            test -f ${durable-file-publication}/Cargo.toml
            test -f ${durable-file-publication}/LICENSE
            grep -Fqx 'name = "durable-file-publication"' ${durable-file-publication}/Cargo.toml
            grep -Fqx 'license = "MIT OR Apache-2.0"' ${durable-file-publication}/Cargo.toml
            grep -Fqx 'durable-file-publication = { git = "${sourceUrl}", rev = "${revision}" }' ${./seaglass-platform/Cargo.toml}
            grep -Fq 'git+${sourceUrl}?rev=${revision}#${revision}' ${./Cargo.lock}
            jq -e \
              --arg revision '${revision}' \
              --arg source_url '${sourceUrl}' \
              '.nodes["durable-file-publication"].locked.rev == $revision and .nodes["durable-file-publication"].locked.url == $source_url and .nodes["durable-file-publication"].original.rev == $revision' \
              ${./flake.lock} > /dev/null
            if grep -R -F 'github.com/OnixResearch/durable-file-publication' ${./Cargo.toml} ${./Cargo.lock} ${./flake.lock} ${./seaglass-platform/Cargo.toml}; then
              echo "forbidden durable-file-publication GitHub fallback" >&2
              exit 1
            fi
            touch "$out"
          '';
        dockingLayoutSourceCheck =
          let
            revision = "8b60a86589081bfa28de137e9223922fd2715c19";
            rid = "rad:z347fpCB9McpQfpThvw5fjndcYbjq";
            sourceUrl = "https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git";
          in
          pkgs.runCommand "seaglass-docking-layout-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
            test -f ${docking-layout}/Cargo.toml
            test -f ${docking-layout}/SOURCE.md
            test -f ${docking-layout}/LICENSE-APACHE
            test -f ${docking-layout}/LICENSE-MIT
            grep -Fqx 'name = "docking-layout"' ${docking-layout}/Cargo.toml
            grep -Fqx 'license = "MIT OR Apache-2.0"' ${docking-layout}/Cargo.toml
            grep -Fqx 'repository = "rad://z347fpCB9McpQfpThvw5fjndcYbjq"' ${docking-layout}/Cargo.toml
            grep -Fqx -- '- RID: `${rid}`' ${docking-layout}/SOURCE.md
            grep -Fqx 'docking-layout = { git = "${sourceUrl}", rev = "${revision}" }' ${./Cargo.toml}
            grep -Fq 'git+${sourceUrl}?rev=${revision}#${revision}' ${./Cargo.lock}
            jq -e \
              --arg revision '${revision}' \
              --arg source_url '${sourceUrl}' \
              '.nodes["docking-layout"].locked.rev == $revision and .nodes["docking-layout"].locked.url == $source_url and .nodes["docking-layout"].original.rev == $revision' \
              ${./flake.lock} > /dev/null
            test ! -d ${./.}/docking-layout
            if grep -R -E 'docking-layout = .*path|github.com/.*/docking-layout|branch = .*docking' ${./Cargo.toml} ${./Cargo.lock} ${./flake.lock} ${./seaglass-ui-model/Cargo.toml} ${./seaglass-ui/Cargo.toml} ${./seaglass-viewmodel/Cargo.toml} ${./seaglass-web/Cargo.toml}; then
              echo "forbidden docking-layout fallback or floating source" >&2
              exit 1
            fi
            touch "$out"
          '';
        contentIdentityCoreSourceCheck =
          let
            revision = "f4712fb23acfc8333d205f43c9086e8b9d5f2601";
            sourceUrl = "https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git";
          in
          pkgs.runCommand "seaglass-content-identity-core-source" { nativeBuildInputs = [ pkgs.jq ]; } ''
            test -f ${content-identity-core}/Cargo.toml
            test -f ${content-identity-core}/LICENSE
            grep -Fqx 'name = "content-identity-core"' ${content-identity-core}/Cargo.toml
            grep -Fqx 'license = "MIT"' ${content-identity-core}/Cargo.toml
            grep -Fqx 'content-identity-core = { git = "${sourceUrl}", rev = "${revision}" }' ${./seaglass-content-identity/Cargo.toml}
            grep -Fq 'git+${sourceUrl}?rev=${revision}#${revision}' ${./Cargo.lock}
            jq -e \
              --arg revision '${revision}' \
              --arg source_url '${sourceUrl}' \
              '.nodes["content-identity-core"].locked.rev == $revision and .nodes["content-identity-core"].locked.url == $source_url and .nodes["content-identity-core"].original.rev == $revision' \
              ${./flake.lock} > /dev/null
            if grep -R -F 'github.com/OnixResearch/content-identity-core' ${./Cargo.toml} ${./Cargo.lock} ${./flake.lock} ${./seaglass-content-identity/Cargo.toml}; then
              echo "forbidden content-identity-core GitHub fallback" >&2
              exit 1
            fi
            touch "$out"
          '';

        # Source for VM tests — use flake self directly
        src = ./.;

        # Vendored cargo deps for offline builds inside VMs
        cargoDeps =
          (pkgs.rustPlatform.importCargoLock.override {
            fetchgit =
              args:
              if
                args.url == "ssh://git@github.com/DioxusLabs/components.git"
                && args.rev == "ccdb07f69383de008a0afadda0e5ab7ec14c1a9c"
              then
                pkgs.fetchgit (
                  args
                  // {
                    url = "https://github.com/DioxusLabs/components.git";
                  }
                )
              else if
                args.url == "ssh://git@github.com/brittonr/rats.git"
                && args.rev == "76e915ae47947f24eef79045055c8f0b03102df6"
              then
                rats-src
              else if
                args.url == "https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git"
                && args.rev == "03736f1ec46c377ff86b451260ad68aa70ff3b0b"
              then
                execution-graph
              else if
                args.url == "https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git"
                && args.rev == "d718bb544dfea9fdccf2d2844b55fd045df61bbf"
              then
                nickel-eval
              else if
                args.url == "https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git"
                && args.rev == "f4712fb23acfc8333d205f43c9086e8b9d5f2601"
              then
                content-identity-core
              else if
                args.url == "https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git"
                && args.rev == "c57f01d9d80f27d4893961d75a31bf9c95d1f6c8"
              then
                durable-file-publication
              else if
                args.url == "https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git"
                && args.rev == "8b60a86589081bfa28de137e9223922fd2715c19"
              then
                docking-layout
              else if
                args.url == "ssh://git@github.com/OnixResearch/kamacite.git"
                && args.rev == "b21732a7458b660367f7281c717a5acc3f8c8190"
              then
                kamacite
              else
                pkgs.fetchgit args;
          })
            {
              lockFile = ./Cargo.lock;
              outputHashes = {
                "dioxus-attributes-0.1.0" = "sha256-tI26vv7fvNR18KsUJvBTXZ0c7Wc/63Qq88NAWuWMoHs=";
                "dioxus-primitives-0.0.1" = "sha256-tI26vv7fvNR18KsUJvBTXZ0c7Wc/63Qq88NAWuWMoHs=";
                "differential-execution-core-0.1.0" = "sha256-QyWWfWnQFmqLvcUWRIsva/F1TwqWU0QdwzKl3AafHF0=";
                "content-identity-core-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "durable-file-publication-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "docking-layout-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "execution-graph-core-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "kamacite-core-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "nickel-eval-0.1.0" = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                "met-core-0.1.0" = "sha256-KB0dTQ2srVYEZR2Qd82KxCArOPY9pD5sZFIoG//s1eI=";
                "met-layout-0.1.0" = "sha256-KB0dTQ2srVYEZR2Qd82KxCArOPY9pD5sZFIoG//s1eI=";
                "met-overlay-0.1.0" = "sha256-KB0dTQ2srVYEZR2Qd82KxCArOPY9pD5sZFIoG//s1eI=";
                "met-widgets-0.1.0" = "sha256-KB0dTQ2srVYEZR2Qd82KxCArOPY9pD5sZFIoG//s1eI=";
              };
            };
        octetCargoDeps = pkgs.runCommand "seaglass-octet-cargo-vendor-dir" { } ''
          cp -r ${cargoDeps} "$out"
          chmod -R u+w "$out"
          kamacite_core="$(find "$out" -maxdepth 1 -name 'kamacite-core-*' -print -quit)"
          if [ -z "$kamacite_core" ]; then
            echo "Kamacite core is missing from the Octet vendor directory" >&2
            exit 1
          fi
          kamacite_source="$(readlink -f "$kamacite_core")"
          rm "$kamacite_core"
          cp -r "$kamacite_source" "$kamacite_core"
          chmod -R u+w "$kamacite_core"
          mkdir -p "$kamacite_core/generated"
          cp ${kamacite}/adapters/spacewasm-mvp/generated/profile.json \
            "$kamacite_core/generated/profile.json"
          substituteInPlace "$kamacite_core/src/spacewasm.rs" \
            --replace-fail \
            '../../../adapters/spacewasm-mvp/generated/profile.json' \
            '../generated/profile.json'

          ratcore="$(find "$out" -maxdepth 1 -name 'ratcore-*' -print -quit)"
          if [ -z "$ratcore" ]; then
            echo "Ratcore is missing from the Octet vendor directory" >&2
            exit 1
          fi
          ratcore_source="$(readlink -f "$ratcore")"
          rm "$ratcore"
          cp -r "$ratcore_source" "$ratcore"
          chmod -R u+w "$ratcore"

          mkdir -p "$out/themes" "$out/meteorite/crates/met-core/generated"
          cp ${unit2nixRatsSrc}/themes/rats-theme-tokens.ncl \
            "$out/themes/rats-theme-tokens.ncl"
          cp ${unit2nixRatsSrc}/meteorite/crates/met-core/generated/adaptive-theme-tokens.css \
            "$out/meteorite/crates/met-core/generated/adaptive-theme-tokens.css"
          test -f "$out/themes/rats-theme-tokens.ncl"
          test -f "$out/meteorite/crates/met-core/generated/adaptive-theme-tokens.css"
        '';
        cargoVendorConfig = pkgs.writeText "seaglass-cargo-vendor-config.toml" ''
          [source.crates-io]
          replace-with = "vendored-sources"

          [source."git+ssh://git@github.com/DioxusLabs/components.git?rev=ccdb07f69383de008a0afadda0e5ab7ec14c1a9c"]
          git = "ssh://git@github.com/DioxusLabs/components.git"
          rev = "ccdb07f69383de008a0afadda0e5ab7ec14c1a9c"
          replace-with = "vendored-sources"

          [source."git+https://github.com/ealmloff/dioxus-std?branch=0.7"]
          git = "https://github.com/ealmloff/dioxus-std"
          branch = "0.7"
          replace-with = "vendored-sources"

          [source."git+ssh://git@github.com/brittonr/rats.git?rev=76e915ae47947f24eef79045055c8f0b03102df6"]
          git = "ssh://git@github.com/brittonr/rats.git"
          rev = "76e915ae47947f24eef79045055c8f0b03102df6"
          replace-with = "vendored-sources"

          [source."git+https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git?rev=03736f1ec46c377ff86b451260ad68aa70ff3b0b"]
          git = "https://git.onix.computer/z2oYsb9jGTyp68BKYhzpivY1eK58a.git"
          rev = "03736f1ec46c377ff86b451260ad68aa70ff3b0b"
          replace-with = "vendored-sources"

          [source."git+https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git?rev=refs%2Fnamespaces%2Fz6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx%2Frefs%2Ftags%2Fseaglass-literal-strings-20261028"]
          git = "https://seed.radicle.garden/z21miuQLqLwe1HkaMu2mEZy5fdG9F.git"
          rev = "refs/namespaces/z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx/refs/tags/seaglass-literal-strings-20261028"
          replace-with = "vendored-sources"

          [source."git+https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git?rev=f4712fb23acfc8333d205f43c9086e8b9d5f2601"]
          git = "https://seed.radicle.garden/zA14jhTdwST4PxPBdsryc4zS7Kpq.git"
          rev = "f4712fb23acfc8333d205f43c9086e8b9d5f2601"
          replace-with = "vendored-sources"

          [source."git+https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git?rev=c57f01d9d80f27d4893961d75a31bf9c95d1f6c8"]
          git = "https://seed.radicle.garden/z3tAR4For7qw8ZirkJzoDw1VNDDLM.git"
          rev = "c57f01d9d80f27d4893961d75a31bf9c95d1f6c8"
          replace-with = "vendored-sources"

          [source."git+https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git?rev=8b60a86589081bfa28de137e9223922fd2715c19"]
          git = "https://seed.radicle.garden/z347fpCB9McpQfpThvw5fjndcYbjq.git"
          rev = "8b60a86589081bfa28de137e9223922fd2715c19"
          replace-with = "vendored-sources"

          [source."git+https://seed.radicle.garden/z2pbwQ4Zd52M4oC1W9bLT3nQem9ay.git?rev=cad5a7cb6c6502b0ec5dc76c51e03352260d8efd"]
          git = "https://seed.radicle.garden/z2pbwQ4Zd52M4oC1W9bLT3nQem9ay.git"
          rev = "cad5a7cb6c6502b0ec5dc76c51e03352260d8efd"
          replace-with = "vendored-sources"

          [source."git+ssh://git@github.com/OnixResearch/kamacite.git?rev=b21732a7458b660367f7281c717a5acc3f8c8190"]
          git = "ssh://git@github.com/OnixResearch/kamacite.git"
          rev = "b21732a7458b660367f7281c717a5acc3f8c8190"
          replace-with = "vendored-sources"

          [source.vendored-sources]
          directory = "${octetCargoDeps}"
        '';
        mkOctetConsumerCheck =
          args:
          (octet.lib.mkConsumerCheck (
            args
            // {
              cargoLock = null;
            }
          )).overrideAttrs
            (old: {
              buildCommand = ''
                export CARGO_HOME="$PWD/.cargo-home"
                export RUSTFLAGS='--cfg=dylint'
                export CARGO_ENCODED_RUSTFLAGS='--cfg=dylint'
                export CARGO_BUILD_JOBS="''${NIX_BUILD_CORES:-1}"
                mkdir -p "$CARGO_HOME"
                cp ${cargoVendorConfig} "$CARGO_HOME/config.toml"
              ''
              + old.buildCommand;
            });

        # Transitive Dioxus primitive backend retained behind the pinned Rats contracts.
        dioxusPrimitivesSrc = pkgs.fetchFromGitHub {
          owner = "DioxusLabs";
          repo = "components";
          rev = "562ade5eee405911e1da28a6ca70dc72b0e82550";
          hash = "sha256-+uvIe+tMOdMBonj9uamKuwq+UN052y6eHQQ2uvwrV80=";
        };

        patchedDioxusPrimitivesSrc =
          name:
          pkgs.runCommand name { } ''
            cp -r ${./.} "$out"
            chmod -R u+w "$out"
            for manifest in "$out/seaglass-web/Cargo.toml" "$out/seaglass-ui/Cargo.toml"; do
              if grep -q '/home/brittonr/git/components/primitives' "$manifest"; then
                substituteInPlace "$manifest" \
                  --replace-fail "/home/brittonr/git/components/primitives" "${dioxusPrimitivesSrc}/primitives"
              fi
            done
          '';

        octetCheckSrc = patchedDioxusPrimitivesSrc "seaglass-octet-check-src";
        mkOctetWorkspaceProductCheck =
          featurePlans:
          let
            firstPlan = builtins.head featurePlans;
            cargoExtraArgs = pkgs.lib.concatStringsSep " " firstPlan.args;
            # mkConsumerCheck renders an empty package argument as one extra space.
            octetCommand = "${
              octet.packages.${system}.cargo-octet
            }/bin/cargo-octet check  -- ${cargoExtraArgs}";
            planCalls = pkgs.lib.concatMapStringsSep "\n" (
              plan: "run_octet_plan ${pkgs.lib.escapeShellArg plan.name} ${pkgs.lib.escapeShellArgs plan.args}"
            ) featurePlans;
            productGateCommand = ''
              run_octet_plan() {
                plan_name="$1"
                shift
                results_file="octet-results-$plan_name.jsonl"
                summary_file="octet-summary-$plan_name.txt"
                set +e
                ${
                  octet.packages.${system}.cargo-octet
                }/bin/cargo-octet check --output-format json -- "$@" > "$results_file" 2> "$summary_file"
                octet_status=$?
                set -e
                cat "$results_file"
                cat "$summary_file" >&2

                product_stderr_diagnostics="$(grep -Ec '^[[:space:]]*--> ([^ ]*/)?(seaglass-[^/]+|docking-layout|tiered-cache|test-support|scripts|generated|cairn-policy)/' "$summary_file" || true)"
                external_findings="$(jq --slurp '
                  def external_source:
                    (.file // "") as $file |
                    ($file | startswith("patches/")) or
                    ($file | startswith("vendor/")) or
                    ($file | contains("/.cargo/git/checkouts/")) or
                    ($file | contains("/.cargo/registry/src/")) or
                    ($file | contains("/.cargo-home/registry/src/")) or
                    (($file | startswith("/nix/store/")) and ($file | contains("/lib/rustlib/src/rust/library/")));
                  [.[] | select(external_source)] | length
                ' "$results_file")"
                product_findings="$(jq --slurp '
                  def external_source:
                    (.file // "") as $file |
                    ($file | startswith("patches/")) or
                    ($file | startswith("vendor/")) or
                    ($file | contains("/.cargo/git/checkouts/")) or
                    ($file | contains("/.cargo/registry/src/")) or
                    ($file | contains("/.cargo-home/registry/src/")) or
                    (($file | startswith("/nix/store/")) and ($file | contains("/lib/rustlib/src/rust/library/")));
                  [.[] | select(external_source | not)] | length
                ' "$results_file")"
                if [ "$product_findings" -ne 0 ]; then
                  echo "Octet workspace gate $plan_name found $product_findings product findings" >&2
                  exit 1
                fi
                if [ "$octet_status" -ne 0 ] && [ "$product_stderr_diagnostics" -ne 0 ]; then
                  echo "Octet workspace gate $plan_name found $product_stderr_diagnostics product compile diagnostics" >&2
                  exit 1
                fi
                if [ "$octet_status" -ne 0 ] && [ "$external_findings" -eq 0 ]; then
                  echo "Octet plan $plan_name failed without attributable external findings" >&2
                  exit "$octet_status"
                fi
                echo "Octet workspace product gate $plan_name: PASS ($external_findings external findings excluded)"
              }

              ${planCalls}
            '';
            check = mkOctetConsumerCheck {
              inherit system cargoExtraArgs;
              src = octetCheckSrc;
              nativeBuildInputs = [
                pkgs.jq
                pkgs.stdenv.cc
                pkgs.openssl.dev
                pkgs.llvmPackages.libclang.lib
              ];
              buildInputs = [ pkgs.openssl ];
            };
          in
          check.overrideAttrs (old: {
            buildCommand =
              let
                updatedBuildCommand =
                  builtins.replaceStrings [ octetCommand ] [ productGateCommand ]
                    old.buildCommand;
              in
              assert updatedBuildCommand != old.buildCommand;
              updatedBuildCommand;
          });
        octetWorkspaceCombinedCheck = mkOctetWorkspaceProductCheck [
          {
            name = "native-default";
            args = [ "--all-targets" ];
          }
          {
            name = "native-all-features";
            args = [
              "--all-targets"
              "--all-features"
            ];
          }
        ];
        octetWorkspaceDenyAllCheck = pkgs.runCommand "seaglass-octet-workspace-deny-all" { } ''
          test -d ${octetWorkspaceCombinedCheck}
          mkdir -p "$out"
        '';
        octetCatalogCount = 72;
        octetEnforcedCount = 72;
        octetReviewRequiredCount = 0;
        octetConsumerContractCheck =
          pkgs.runCommand "seaglass-octet-consumer-contract"
            {
              nativeBuildInputs = with pkgs; [
                gnugrep
                jq
                nickel
              ];
            }
            ''
              cp -r ${./docs} docs
              chmod -R u+w docs
              nickel export --format json docs/fixtures/octet-lint-rollout/valid.ncl > rollout.json
              jq -e '
                (.source.reviewed_revision == "d87153a1bbfe4c3469b2dee6fb5512eafa812d88") and
                (.source.catalog_count == ${toString octetCatalogCount}) and
                (.existing_enforced | length == ${toString octetEnforcedCount}) and
                (.newly_reviewed | length == ${toString octetReviewRequiredCount}) and
                ([.existing_enforced[].promotion_state] | all(. == "enforced")) and
                ([.newly_reviewed[].promotion_state] | all(. == "review-required")) and
                (([.existing_enforced[].name] + [.newly_reviewed[].name]) as $names |
                  ($names | length == ${toString octetCatalogCount}) and
                  ($names | unique | length == ${toString octetCatalogCount}))
              ' rollout.json > /dev/null

              for fixture in invalid-stale-revision invalid-unknown-lint invalid-auto-deny; do
                if nickel export --format json docs/fixtures/octet-lint-rollout/$fixture.ncl \
                  > "$fixture.json" 2> "$fixture.log"; then
                  echo "$fixture unexpectedly passed the Octet rollout contract" >&2
                  exit 1
                fi
              done

              if grep -E 'tigerstyle-check|cargo tigerstyle|cargo-tigerstyle|TIGERSTYLE_PATH|metadata\.tigerstyle' \
                ${./Cargo.toml} \
                ${./scripts/octet-check.sh} \
                ${./scripts/hooks/octet-deny-all}; then
                echo "active Octet consumer surface retained a legacy tool name" >&2
                exit 1
              fi
              legacy_prefix=tiger
              if grep -F "$legacy_prefix""style = {" ${./flake.nix} || \
                grep -F "$legacy_prefix""style-smoke" ${./flake.nix}; then
                echo "flake retained a legacy Octet input or check name" >&2
                exit 1
              fi

              grep -Fq '[workspace.metadata.octet]' ${./Cargo.toml}
              grep -Fq 'cargo-octet' ${./seaglass-script-tools/src/repo/script/wrappers/octet.rs}
              touch "$out"
            '';
        supportedWasmCheckSrc = patchedDioxusPrimitivesSrc "seaglass-supported-wasm-check-src";

        # dx calls `rustup target add` but nix toolchain already has targets.
        rustupShim = pkgs.writeShellScriptBin "rustup" ''
          case "$*" in
            *"target list"*) echo "wasm32-unknown-unknown (installed)"; echo "x86_64-unknown-linux-gnu (installed)";;
          esac
          exit 0
        '';

        # Cargo's global rustc-wrapper can wrap dx's rustc proxy and break rustc -vV probing.
        # Cargo's global target-dir may also point at an unwritable shared cache.
        dxShim = pkgs.writeShellScriptBin "dx" ''
          export RUSTC_WRAPPER=
          export CARGO_BUILD_RUSTC_WRAPPER=
          if [ -z "''${CARGO_TARGET_DIR+x}" ]; then
            export CARGO_TARGET_DIR="$PWD/target"
          fi
          exec ${pkgs.dioxus-cli}/bin/dx "$@"
        '';

        octetCli = pkgs.writeShellApplication {
          name = "octet";
          runtimeInputs = [
            pkgs.nix
            pkgs.python3
          ];
          text = ''
            exec ${./scripts/octet-check.sh} "$@"
          '';
        };

        devShellPackages = [
          rust
          pkgs.wasm-bindgen-cli_0_2_121
          pkgs.pkg-config
          pkgs.openssl.dev
          pkgs.binaryen
          dxShim
          rustupShim
          pkgs.rust-analyzer
          pkgs.nodejs_22
          pkgs.tailwindcss
          pkgs.cargo-nextest
          pkgs.cargo-mutants
          pkgs.cargo-insta
          pkgs.pre-commit
          pkgs.nickel
          pkgs.mold
          pkgs.uv
          pkgs.steel
          pkgs.llvmPackages.libclang.lib
          octet.packages.${system}.cargo-octet
          cairnPackage
        ];
        devShellInputs = [
          (unit2nix.devShells.${system}.default.overrideAttrs (_: {
            shellHook = "";
          }))
        ];
        devShellHook = ''
          export PATH="${unit2nix.packages.${system}.unit2nix}/bin:$PATH"
          export RUST_LOG=info,seaglass=debug,dioxus=debug,dioxus_cli=debug,tower_http=debug

          # Bootstrap hegel-core venv once, then set HEGEL_SERVER_COMMAND
          # so parallel nextest workers don't race to create per-crate venvs
          # hypothesis is pinned because hegel-core 0.2.3's server breaks on
          # hypothesis >= 6.16x ('ConjectureRunner has no attribute
          # interesting_examples'), which hangs property tests at 0% CPU.
          HEGEL_VENV="$PWD/.hegel/venv"
          # Reinstall when the venv is missing or predates the hypothesis pin.
          if [ ! -x "$HEGEL_VENV/bin/hegel" ] || ! "$HEGEL_VENV/bin/python" -c 'import sys, hypothesis; sys.exit(hypothesis.__version__ != "6.151.9")' 2>/dev/null; then
            echo "Installing hegel-core..."
            [ -x "$HEGEL_VENV/bin/python" ] || uv venv "$HEGEL_VENV" --quiet
            uv pip install --python "$HEGEL_VENV/bin/python" hegel-core==0.2.3 hypothesis==6.151.9 --quiet
          fi
          export HEGEL_SERVER_COMMAND="$HEGEL_VENV/bin/hegel"

          echo "Seaglass dev shell"
          echo "  dx serve        — start web dev server"
          echo "  nix build       — build CLI via unit2nix"
          echo "  unit2nix        — inspect/regenerate a build plan manually"
        '';
        mkDevShell =
          {
            extraPackages ? [ ],
            extraHelp ? "",
          }:
          pkgs.mkShell {
            packages = devShellPackages ++ extraPackages;
            inputsFrom = devShellInputs;
            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
            shellHook = devShellHook + extraHelp;
          };
        dxWebBuild =
          pkgs.runCommand "dx-web-build"
            {
              nativeBuildInputs = [
                rust
                pkgs.wasm-bindgen-cli_0_2_121
                pkgs.pkg-config
                pkgs.openssl.dev
                pkgs.binaryen
                dxShim
                rustupShim
                pkgs.llvmPackages.libclang.lib
                pkgs.cacert
                pkgs.stdenv.cc
              ];
              LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
              BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
              SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
              CARGO_NET_OFFLINE = "true";
              SEAGLASS_SAMPLE_DATA = "false";
            }
            ''
              cp -r ${patchedDioxusPrimitivesSrc "seaglass-dx-web-build-src"} source
              chmod -R u+w source
              cd source

              mkdir -p .cargo "$TMPDIR/home"
              cp ${cargoVendorConfig} .cargo/config.toml
              cat >> .cargo/config.toml <<CARGO_CFG

              [target.wasm32-unknown-unknown]
              rustflags = ["-C", "target-feature=+simd128", "--cfg", "getrandom_backend=\"wasm_js\""]
              CARGO_CFG

              export HOME="$TMPDIR/home"
              export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
              export RUSTC_WRAPPER=
              export CARGO_BUILD_RUSTC_WRAPPER=
              dx build --package seaglass-web

              public="$CARGO_TARGET_DIR/dx/seaglass-web/debug/web/public"
              test -f "$public/index.html"
              test -f "$public/wasm/seaglass-web_bg.wasm"
              test -f "$public/wasm/seaglass-web.js"
              grep -q 'wasm' "$public/index.html"
              wasm_size=$(stat -c%s "$public/wasm/seaglass-web_bg.wasm")
              test "$wasm_size" -gt 102400

              mkdir -p "$out"
              cp -r "$public" "$out/public"
            '';
        hegelPython = pkgs.python3.withPackages (
          ps:
          let
            pinnedHypothesis = ps.buildPythonPackage {
              pname = "hypothesis";
              version = "6.151.9";
              format = "wheel";
              src = pkgs.fetchurl {
                url = "https://files.pythonhosted.org/packages/c4/f7/5cc291d701094754a1d327b44d80a44971e13962881d9a400235726171da/hypothesis-6.151.9-py3-none-any.whl";
                hash = "sha256-e3IgWFxndZsbHvg5sebp49gu1GjPwezkPGcYSEjX7dk=";
              };
              propagatedBuildInputs = [ ps.sortedcontainers ];
              doCheck = false;
            };
            pinnedHegel = ps.buildPythonPackage {
              pname = "hegel-core";
              version = "0.2.3";
              format = "wheel";
              src = pkgs.fetchurl {
                url = "https://files.pythonhosted.org/packages/e4/db/e4f2263083fa3c05069035e2b4f5c452c8e5157c85f945508385b9096479/hegel_core-0.2.3-py3-none-any.whl";
                hash = "sha256-lFwlJPXLFTU0cV7SslLWO6KadQRC/M4zeMtMcGMimT0=";
              };
              propagatedBuildInputs = [
                pinnedHypothesis
                ps.cbor2
                ps.click
              ];
              doCheck = false;
            };
          in
          [ pinnedHegel ]
        );

        tpchFetchPins = builtins.fromJSON (
          builtins.readFile ./docs/fixtures/tpch-scale1/hf-fetch-sha256.json
        );
        tpchManifest = builtins.fromJSON (builtins.readFile ./docs/fixtures/tpch-scale1/manifest.json);
        tpchHfOriginals = builtins.filter (entry: entry.role != "table") tpchManifest.files;
        tpchConvertedTables = builtins.filter (entry: entry.role == "table") tpchManifest.files;
        tpchPinnedPolarsPython = pkgs.python3.withPackages (
          ps:
          [
            (ps.buildPythonPackage {
              pname = "polars";
              version = "1.32.0";
              format = "wheel";
              src = pkgs.fetchurl {
                url = "https://files.pythonhosted.org/packages/61/97/fe3797e8e1d4f9eadab32ffe218a841b8874585b6c9bd0f1a26469fb2992/polars-1.32.0-cp39-abi3-manylinux_2_17_x86_64.manylinux2014_x86_64.whl";
                sha256 = "f4c15adb97d44766d30c759f5cebbdb64d361e8349ef10b5afc7413f71bf4b72";
              };
              doCheck = false;
            })
          ]
        );
        tpchHfSourcePath =
          entry:
          let
            name = builtins.baseNameOf entry.path;
          in
          if entry.role == "upstream-table" then
            "tables_scale_1/${name}"
          else if entry.role == "query" then
            "tpch-dbgen/queries/${name}"
          else if entry.role == "answer" then
            "tpch-dbgen/answers/${name}"
          else
            throw "Unsupported TPC-H fixture role: ${entry.role}";
        tpchFixture =
          assert tpchFetchPins.schema == "seaglass.tpch-hf-fod-pins.v1";
          assert tpchFetchPins.source == "kunishou/tpch_tables_scale_1";
          assert tpchFetchPins.revision == tpchManifest.revision;
          assert builtins.hashFile "sha256" ./docs/fixtures/tpch-scale1/manifest.json == tpchFetchPins.manifest_sha256;
          assert builtins.length tpchHfOriginals == 52;
          assert builtins.length tpchConvertedTables == 8;
          assert builtins.length (builtins.attrNames tpchFetchPins.files) == 52;
          assert builtins.all (entry: builtins.hasAttr entry.path tpchFetchPins.files) tpchHfOriginals;
          pkgs.runCommand "seaglass-tpch-scale1-sealed"
            {
              nativeBuildInputs = [ tpchPinnedPolarsPython ];
              outputHashAlgo = "sha256";
              outputHashMode = "recursive";
              outputHash = tpchFetchPins.fixture_tree_sha256;
            }
            ''
              set -euo pipefail
              mkdir -p "$out/upstream" "$out/tables" "$out/queries" "$out/answers"
              ${pkgs.lib.concatMapStringsSep "\n" (
                entry:
                let
                  fetched = pkgs.fetchurl {
                    url = "https://huggingface.co/datasets/${tpchFetchPins.source}/resolve/${tpchFetchPins.revision}/${tpchHfSourcePath entry}";
                    sha256 = builtins.getAttr entry.path tpchFetchPins.files;
                  };
                in
                ''
                  cp ${fetched} "$out/${entry.path}"
                ''
              ) tpchHfOriginals}
              ${pkgs.lib.concatMapStringsSep "\n" (
                entry: ''
                  python -c 'import sys, polars as pl; assert pl.__version__ == "1.32.0"; pl.read_parquet(sys.argv[1]).write_parquet(sys.argv[2], compression="snappy")' \
                    "$out/${entry.converted_from}" "$out/${entry.path}"
                ''
              ) tpchConvertedTables}
            '';

        workspaceNextestRail = pkgs.runCommand "seaglass-workspace-nextest"
          {
            nativeBuildInputs = [
              rust
              pkgs.cargo-nextest
              pkgs.pkg-config
              pkgs.openssl.dev
              pkgs.llvmPackages.libclang.lib
              pkgs.stdenv.cc
              pkgs.python3
              hegelPython
              pkgs.git
              pkgs.nickel
            ];
            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
            CARGO_NET_OFFLINE = "true";
            SEAGLASS_TPCH_REQUIRE = "1";
            SEAGLASS_TPCH_FIXTURE_DIR = tpchFixture;
          }
          ''
            set -euo pipefail
            cp -r ${patchedDioxusPrimitivesSrc "seaglass-workspace-nextest-src"} source
            chmod -R u+w source
            cd source
            mkdir -p .cargo "$TMPDIR/home"
            cp ${cargoVendorConfig} .cargo/config.toml
            export HOME="$TMPDIR/home"
            export HEGEL_SERVER_COMMAND="${hegelPython}/bin/hegel"
            export CARGO_TARGET_DIR="$PWD/target"
            export RUSTC_WRAPPER=
            export CARGO_BUILD_RUSTC_WRAPPER=
            cargo run --offline -p seaglass-script-tools --bin fetch-tpch-scale1 -- \
              --verify-only --cache "$SEAGLASS_TPCH_FIXTURE_DIR"
            cargo nextest run --workspace -P ci --offline --build-jobs 4 --no-fail-fast --success-output immediate
            touch "$out"
          '';
        browserE2eDefaultCheck = pkgs.runCommand "seaglass-browser-e2e-default"
          {
            nativeBuildInputs = [
              rust
              pkgs.cargo-nextest
              pkgs.pkg-config
              pkgs.openssl.dev
              pkgs.llvmPackages.libclang.lib
              pkgs.stdenv.cc
              pkgs.git
              pkgs.nickel
              pkgs.curl
              pkgs.firefox
              pkgs.geckodriver
              (pkgs.python3.withPackages (ps: [ ps.selenium ]))
              (scriptTool "check-retry-flake-budget").rootCrate.build
            ];
            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
            CARGO_NET_OFFLINE = "true";
          }
          ''
            set -euo pipefail
            artifacts="$TMPDIR/browser-e2e-default"
            mkdir -p "$artifacts" "$TMPDIR/home"
            export HOME="$TMPDIR/home"

            python3 -m http.server 8090 --bind 127.0.0.1 --directory ${dxWebBuild}/public \
              >"$artifacts/app-server.log" 2>&1 &
            app_pid=$!
            python3 -u ${./scripts/nix-browser-bridge.py} \
              --geckodriver ${pkgs.geckodriver}/bin/geckodriver \
              --firefox ${pkgs.firefox}/bin/firefox \
              --errors "$artifacts/bridge-errors.log" \
              >"$artifacts/bridge.log" 2>&1 &
            bridge_pid=$!
            cleanup() {
              status=$?
              trap - EXIT
              kill "$bridge_pid" "$app_pid" 2>/dev/null || true
              wait "$bridge_pid" "$app_pid" 2>/dev/null || true
              if [ "$status" -ne 0 ]; then
                cat "$artifacts/bridge.log" "$artifacts/app-server.log" >&2
                if [ -f "$artifacts/nextest.log" ]; then cat "$artifacts/nextest.log" >&2; fi
              fi
              exit "$status"
            }
            trap cleanup EXIT

            for attempt in $(seq 1 90); do
              if curl --fail --silent http://127.0.0.1:8090/ >/dev/null \
                && curl --fail --silent http://127.0.0.1:8234/v1/tabs >/dev/null; then
                break
              fi
              kill -0 "$app_pid" "$bridge_pid"
              sleep 1
            done
            curl --fail --silent --show-error http://127.0.0.1:8090/ >/dev/null
            curl --fail --silent --show-error http://127.0.0.1:8234/v1/tabs >/dev/null

            cp -r ${patchedDioxusPrimitivesSrc "seaglass-browser-e2e-default-src"} source
            chmod -R u+w source
            cd source
            mkdir -p .cargo
            cp ${cargoVendorConfig} .cargo/config.toml
            test ! -e tests/e2e_config.ncl
            printf '{ app_url = "http://127.0.0.1:8090" }\n' > tests/e2e_config.ncl
            export CARGO_TARGET_DIR="$PWD/target"
            export RUSTC_WRAPPER=
            export CARGO_BUILD_RUSTC_WRAPPER=
            export SEAGLASS_RETRY_JSONL="$artifacts/retries.jsonl"
            export SEAGLASS_TIMING_JSONL="$artifacts/timings.jsonl"

            cargo nextest run --offline -p seaglass-test-harness -P browser-e2e-default \
              --run-ignored only --build-jobs 1 --success-output immediate \
              >"$artifacts/nextest.log" 2>&1 || {
                cat "$artifacts/nextest.log" >&2
                exit 1
              }
            check-retry-flake-budget \
              --input "$SEAGLASS_RETRY_JSONL" \
              --out "$artifacts/retry-flake-report.txt" \
              --mode enforcing \
              --retry-pass-budget 0 --retry-failure-budget 0 \
              --timeout-budget 0 --panic-budget 0
            python3 - "$SEAGLASS_RETRY_JSONL" <<'PY'
            import json
            import sys

            expected = {
                "interaction_file_import",
                "interaction_file_import_rejects_unavailable_parquet",
                "interaction_pipeline_add_node",
                "interaction_pipeline_connect_nodes",
                "interaction_apply_transformation_changes_data",
                "interaction_validation_panel_after_apply",
            }
            with open(sys.argv[1], encoding="utf-8") as stream:
                records = [json.loads(line) for line in stream]
            names = [record["test_name"] for record in records]
            assert len(records) == len(expected) and set(names) == expected, names
            assert all(
                record["attempt"] == record["max_attempts"] == 1
                and record["outcome"] == "success"
                and record["final_status"] == "first_pass"
                for record in records
            ), records
            print("Unattended browser check: six real interaction journeys passed first attempt")
            PY
            test ! -s "$artifacts/bridge-errors.log"
            kill -0 "$app_pid" "$bridge_pid"
            mkdir -p "$out"
            cp -r "$artifacts"/. "$out"/
          '';


        # Native source and policy checks; Kiln executes the flake check set at the exact Radicle revision.
        harnessMatrixRail = pkgs.runCommand "check-full-test-harness-matrix"
          { nativeBuildInputs = [ (scriptTool "check-full-test-harness-matrix").rootCrate.build ]; }
          ''
            cd ${./.}
            check-full-test-harness-matrix
            touch $out
          '';
        outputPathAuthorityRail = pkgs.runCommand "check-output-path-authority"
          { nativeBuildInputs = [ (scriptTool "check-output-path-authority").rootCrate.build ]; }
          ''
            cd ${./.}
            check-output-path-authority
            touch "$out"
          '';
        generatedConstantsRail = pkgs.runCommand "check-generated-constants"
          {
            nativeBuildInputs = [
              ws.workspaceMembers."seaglass-nickel-codegen".build
              pkgs.diffutils
              rust
            ];
          }
          ''
            mkdir -p generated
            export SEAGLASS_CODEGEN_OUTPUT_DIR="$PWD/generated"
            export SEAGLASS_CODEGEN_THEME_OUT="$PWD/theme.ncl"
            export SEAGLASS_CODEGEN_CSS_OUT="$PWD/generated_vars.css"
            cd ${./.}
            seaglass-codegen
            rustfmt --edition 2021 "$SEAGLASS_CODEGEN_OUTPUT_DIR/"*.rs
            diff -ru ${./seaglass-constants/src/generated} "$SEAGLASS_CODEGEN_OUTPUT_DIR"
            cmp ${./seaglass-web/src/theme.ncl} "$SEAGLASS_CODEGEN_THEME_OUT"
            cmp ${./seaglass-web/src/generated_vars.css} "$SEAGLASS_CODEGEN_CSS_OUT"
            touch "$out"
          '';

      in
      {
        packages = {
          default = ws.workspaceMembers."seaglass-cli".build;
          cli = ws.workspaceMembers."seaglass-cli".build;
          seaglass-run = ws.workspaceMembers."seaglass-cli".build;
          daemon = ws.workspaceMembers."seaglass-daemon".build;
          h3-proxy = h3ProxyTool.rootCrate.build;
          octet = octetCli;
          cairn = cairnPackage;
          all = ws.allWorkspaceMembers;
        };

        apps = {
          seaglass-run = {
            type = "app";
            program = "${ws.workspaceMembers."seaglass-cli".build}/bin/seaglass-run";
          };
          octet = {
            type = "app";
            program = "${octetCli}/bin/octet";
          };
          cairn = {
            type = "app";
            program = "${cairnPackage}/bin/cairn";
          };
        };

        checks = {
          cairn-artifact-source-routing = cairnArtifactSourceRoutingCheck;
          clippy = ws.clippy.allWorkspaceMembers;
          execution-graph-source = executionGraphSourceCheck;
          nickel-eval-source = nickelEvalSourceCheck;
          content-identity-core-source = contentIdentityCoreSourceCheck;
          durable-file-publication-source = durableFilePublicationSourceCheck;
          docking-layout-source = dockingLayoutSourceCheck;
          kamacite-source = kamaciteSourceCheck;
          unit2nix-source-routing = unit2nixSourceRoutingCheck;
          unit2nix-git-source = unit2nixGitSourceCheck;
          unit2nix-preserves-schemas = unit2nixPreservesSchemaCheck;
          cairn-traceability = cairnTraceabilityCheck;
          harness-matrix = harnessMatrixRail;
          output-path-authority = outputPathAuthorityRail;
          workspace-nextest = workspaceNextestRail;
          browser-e2e-default = browserE2eDefaultCheck;
          script-tools-tests = ws.test.check."seaglass-script-tools".overrideAttrs (attrs: {
            nativeBuildInputs = (attrs.nativeBuildInputs or [ ]) ++ [ pkgs.git ];
            buildCommand = ''
              ln -s ${unit2nixSrc}/docs docs
            '' + attrs.buildCommand;
          });
          generated-constants = generatedConstantsRail;
          octet-consumer-contract = octetConsumerContractCheck;
          octet = octetWorkspaceDenyAllCheck;
          octet-validation-polars =
            let
              octetCommand = "${
                octet.packages.${system}.cargo-octet
              }/bin/cargo-octet check -p seaglass-validation-polars -- --all-targets --all-features";
              productGateCommand = ''
                cat > octet-source-ownership-fixture.jsonl <<'EOF'
                {"file":"patches/polars-core/src/lib.rs"}
                {"file":"seaglass-validation-polars/src/lib.rs"}
                EOF
                test "$(jq --slurp '[.[] | select((.file // "") | startswith("patches/"))] | length' octet-source-ownership-fixture.jsonl)" -eq 1
                test "$(jq --slurp '[.[] | select(((.file // "") | startswith("patches/")) | not)] | length' octet-source-ownership-fixture.jsonl)" -eq 1

                set +e
                ${
                  octet.packages.${system}.cargo-octet
                }/bin/cargo-octet check --output-format json -p seaglass-validation-polars -- --all-targets --all-features > octet-results.jsonl 2> octet-summary.txt
                octet_status=$?
                set -e
                cat octet-results.jsonl
                cat octet-summary.txt >&2

                patched_vendor_findings="$(jq --slurp '[.[] | select((.file // "") | startswith("patches/"))] | length' octet-results.jsonl)"
                product_findings="$(jq --slurp '[.[] | select(((.file // "") | startswith("patches/")) | not)] | length' octet-results.jsonl)"
                if [ "$product_findings" -ne 0 ]; then
                  echo "Octet Nix product gate found $product_findings product findings" >&2
                  exit 1
                fi
                if [ "$octet_status" -ne 0 ] && [ "$patched_vendor_findings" -eq 0 ]; then
                  echo "Octet failed without attributable patched-vendor findings" >&2
                  exit "$octet_status"
                fi
                echo "Octet Nix product gate: PASS ($patched_vendor_findings patched-vendor findings excluded)"
              '';
              check = mkOctetConsumerCheck {
                inherit system;
                src = octetCheckSrc;
                packages = [ "seaglass-validation-polars" ];
                cargoExtraArgs = "--all-targets --all-features";
                nativeBuildInputs = [ pkgs.jq ];
              };
            in
            check.overrideAttrs (old: {
              buildCommand = builtins.replaceStrings [ octetCommand ] [ productGateCommand ] old.buildCommand;
            });
          # r[impl testing.architecture-dependency-enforcement-completion.scenario.default-rails]
          architecture-dependency-guard =
            pkgs.runCommand "architecture-dependency-guard"
              {
                nativeBuildInputs = [ rust ];
              }
              ''
                mkdir -p "$TMPDIR/architecture-guard-source/bin" "$TMPDIR/architecture-guard-source/architecture"
                cp ${./seaglass-script-tools/src/bin/check-architecture-dependency-guard.rs} "$TMPDIR/architecture-guard-source/bin/check-architecture-dependency-guard.rs"
                cp ${./seaglass-script-tools/src/architecture/dependency_guard.rs} "$TMPDIR/architecture-guard-source/architecture/dependency_guard.rs"
                rustc --edition 2024 -o "$TMPDIR/architecture-dependency-guard" "$TMPDIR/architecture-guard-source/bin/check-architecture-dependency-guard.rs"
                cd ${./.}
                "$TMPDIR/architecture-dependency-guard" --check --check-selected
                touch $out
              '';
          component-purity =
            pkgs.runCommand "component-purity"
              {
                nativeBuildInputs = [ pkgs.ripgrep ];
              }
              ''
                cd ${./.}
                ROOT=$PWD ${componentPurityTool.rootCrate.build}/bin/check-component-purity
                touch $out
              '';
          wasm-time-safety =
            pkgs.runCommand "wasm-time-safety"
              {
                nativeBuildInputs = [
                  pkgs.ripgrep
                  pkgs.gawk
                ];
              }
              ''
                cd ${./.}
                ROOT=$PWD ${wasmTimeTool.rootCrate.build}/bin/check-wasm-time
                touch $out
              '';
          supported-wasm =
            pkgs.runCommand "supported-wasm"
              {
                nativeBuildInputs = [
                  rust
                  pkgs.pkg-config
                  pkgs.openssl.dev
                  pkgs.llvmPackages.libclang.lib
                ];
                LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
                BINDGEN_EXTRA_CLANG_ARGS = "-isystem ${pkgs.llvmPackages.libclang.lib}/lib/clang/${pkgs.lib.versions.major (pkgs.lib.getVersion pkgs.llvmPackages.libclang)}/include";
                CARGO_NET_OFFLINE = "true";
              }
              ''
                cp -r ${supportedWasmCheckSrc} source
                chmod -R u+w source
                cd source

                mkdir -p .cargo
                cp ${cargoVendorConfig} .cargo/config.toml
                cat >> .cargo/config.toml <<CARGO_CFG

                [target.wasm32-unknown-unknown]
                rustflags = ["-C", "target-feature=+simd128", "--cfg", "getrandom_backend=\"wasm_js\""]
                CARGO_CFG

                export CARGO_TARGET_DIR="$TMPDIR/cargo-target"
                export RUSTC_WRAPPER=
                export ROOT="$PWD"
                bash scripts/check-supported-wasm.sh
                touch $out
              '';
          dx-web-build = dxWebBuild;
        }
        // pkgs.lib.optionalAttrs pkgs.stdenv.isLinux {
          # NixOS VM tests — Linux only (need QEMU/KVM)
          dx-build = import ./nix/tests/dx-build.nix {
            inherit
              pkgs
              src
              cargoVendorConfig
              rust
              dioxusPrimitivesSrc
              ;
          };
          dx-serve = import ./nix/tests/dx-serve.nix {
            inherit
              pkgs
              src
              cargoVendorConfig
              rust
              dioxusPrimitivesSrc
              ;
          };
          vm-app-smoke = import ./nix/tests/vm-app-smoke.nix {
            inherit pkgs;
            webBuild = dxWebBuild;
          };
          daemon = import ./nix/tests/daemon.nix {
            inherit pkgs;
            daemonPackage = ws.workspaceMembers."seaglass-daemon".build;
            h3ProxyPackage = h3ProxyTool.rootCrate.build;
          };
        };

        devShells.default = mkDevShell { };
      }
    );
}
