# Generated Artifact Policy

Tracked generated artifacts are source-controlled only when review needs a stable snapshot. Any generator-owned snapshot must have a deterministic drift gate that reruns the generator and fails when the worktree changes.

| Artifact | Source of truth | Generator / gate | Classification |
| --- | --- | --- | --- |
| Unit2nix build plan | `Cargo.toml`, `Cargo.lock`, unit graph metadata | `unit2nix.lib.buildFromUnitGraphAuto` during Nix evaluation | untracked generated evaluation artifact |
| `seaglass-constants/src/generated/*` | Nickel configs and `seaglass-nickel-codegen` | `./scripts/generate_constants.sh` via `scripts/check-generated-artifacts.sh` | generated |
| `seaglass-nickel/tests/golden/*` and `seaglass-nickel-codegen/tests/golden/*` | Nickel codegen output | `./scripts/generate_constants.sh` and golden tests | generated fixtures |
| `seaglass-web/src/theme.ncl` and `seaglass-web/src/generated_vars.css` | Nickel theme/CSS variable configs | `./scripts/generate_constants.sh` via `scripts/check-generated-artifacts.sh` | generated web assets |
| Root public/ | n/a | The repo currently tracks no root `public/` artifacts. If files are intentionally reintroduced there, this table must classify them as source-like or add a regeneration command before they land. | absent |

Root validation runs `scripts/check-generated-artifacts.sh`; CI also runs it before deployment.

The generation gate retains constants, contracts, theme/CSS assets, golden fixtures, and mutation-oracle policy checks. Example fixture manifests, proof packets, and demo replay gates are not distributed or invoked by the public tooling. `scripts/serve-app.sh` builds and serves the ordinary app without forcing sample-data environment settings; a new launch starts with the blank application workspace.
