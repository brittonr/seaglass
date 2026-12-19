# Generated Artifact Policy

Tracked generated artifacts are source-controlled only when review needs a stable snapshot. Any generator-owned snapshot must have a deterministic drift gate that reruns the generator and fails when the worktree changes.

| Artifact | Source of truth | Generator / gate | Classification |
| --- | --- | --- | --- |
| Unit2nix build plan | `Cargo.toml`, `Cargo.lock`, unit graph metadata | `unit2nix.lib.buildFromUnitGraphAuto` during Nix evaluation | untracked generated evaluation artifact |
| `seaglass-constants/src/generated/*` | Nickel configs and `seaglass-nickel-codegen` | `./scripts/generate_constants.sh` via `scripts/check-generated-artifacts.sh`; Nix check `generated-constants` | generated |
| `seaglass-nickel-codegen/tests/golden/*` | Nickel codegen output | `./scripts/generate_constants.sh` and canonical golden tests | generated fixtures |
| `seaglass-web/src/theme.ncl` and `seaglass-web/src/generated_vars.css` | Nickel theme/CSS variable configs | `./scripts/generate_constants.sh` via `scripts/check-generated-artifacts.sh`; Nix check `generated-constants` | generated web assets |
| Root public/ (`public/index.html`, `public/favicon.ico`, `public/logo_192.png`, `public/logo_512.png`) | None. `public/index.html` is a committed Dioxus 0.6 build output that still loads `/wasm/seaglass.js` from before the crate became `seaglass-web`; the icons were added by hand. | None. No `Dioxus.toml`, `flake.nix` rule, or script reads root `public/`: the web build runs `dx build --package seaglass-web`, takes assets from `seaglass-web/assets`, and serves the `public` directory dx writes under `$CARGO_TARGET_DIR/dx/seaglass-web/`. Editing these files changes nothing that ships. | unconsumed legacy snapshot; move needed assets into `seaglass-web/assets` or delete |

`scripts/check-generated-artifacts.sh` reruns the constants generator, fails on drift in the paths above, and fails when root `public/` is tracked but this table has no `Root public/` row. It also checks the proof-fixture manifest and the mutation-oracle policy. Only the `generated-constants` drift rail runs in `nix flake check`; the rest of the script is a local gate (see `docs/ci-gates.md`).
