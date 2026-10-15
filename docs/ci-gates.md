# CI Gates

The canonical public source is [github.com/brittonr/seaglass](https://github.com/brittonr/seaglass). This checkout defines local verification rails; it does not establish a hosted CI run or deployment approval. Private collaboration infrastructure and historical mirrors are not the public workflow.

## Local verification scope

Run `nix flake check --no-update-lock-file` to evaluate the flake's checks on the exact checkout and pinned inputs. The check set covers source routing, architecture, script-tools tests, generated Rust/CSS/theme drift, and declared Nix build/VM checks. Inspect `flake.nix` for the current platform-specific set.

The native check set does not substitute for the interactive browser rail or broad workspace nextest suite. Run `scripts/run-browser-e2e-default-rail.sh` in an active operator browser session and `cargo nextest run --workspace -P ci` separately. A green flake check is not evidence that either runtime rail ran.

`architecture-dependency-guard` executes the strict zero-unallowlisted-edge check and selected-edge ratchet. `output-path-authority` scans source in an executable check. `generated-constants` executes the Nickel generator and compares Rust, CSS, and theme outputs in the sandbox. `scripts/check-generated-artifacts.sh` covers the retained local generated-artifact rails; see [Generated artifacts](generated-artifacts.md).

Pinned Git dependencies require both the correct source trees and exact revision objects. Clean-tree hashes and Git-object hashes have different roles; changing mutable Git metadata or bypassing Cargo revision verification is not a fix. Some pinned dependencies are not publicly reachable, and the dependency advisory backlog remains unresolved. No all-green or production-ready claim is made for this public checkout.

Internal dogfood verification uses `scripts/dogfood-release-readiness.sh`, with generated operator artifacts under `target/dogfood-release-readiness/`.

## Production deployment: unavailable

This checkout does not establish an approved continuous-deployment path or an application service on any operator host. CI success, a moved branch, or a copied report must not trigger deployment.

Before implementing deployment, establish and review all of these boundaries:

- Select the product surface (CLI, daemon, or web), service owner, topology, runtime dependencies, and persistent-data policy.
- Bind the candidate to an exact commit from the canonical public source and authenticate the release artifact independently of untrusted command arguments.
- Collect successful verification results for that exact candidate, including run identity and check scope. Historical or copied reports do not establish a current run.
- Obtain independent, auditable production approval; implementer or operator approval and CI success are not substitutes.
- Review host access and trust anchors, service definitions, exact Nix input/lock semantics, resource and secret boundaries, and activation/rollback authority. No host key or service layout is supplied here.
- Define checks of the running revision and service health, durable deployment/recovery state, failed-activation rollback, and interruption reconciliation before production mutation.

Until those authorities and facts exist, use the documented local verification rails only. Do not invent approval receipts, services, health probes, or fallback deployment commands. See [Public production readiness boundary](dogfood-public-production-readiness.md).
