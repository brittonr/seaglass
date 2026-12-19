# Seaglass Radicle hosting and CI

Seaglass uses a private Radicle repository as its canonical source and
collaboration boundary. CI runs through a managed Radicle/Kiln route on
`britton-desktop` that executes Seaglass's Nix flake checks. GitHub is not a
CI, deployment, or governance path.

## Why private Radicle

Seaglass consumes OnixResearch components from Radicle seeds as exact immutable sources. Hosting Seaglass the same way applies one source-control model to collaboration and CI events.

A private Radicle repository limits normal discovery and replication to admitted peers. It does not encrypt the object store.

## Repository hosting facts

<!-- r[impl repository-hosting.private-radicle-authority] -->
<!-- r[verify repository-hosting.private-radicle-authority.scenario.accepted] -->
<!-- r[verify repository-hosting.private-radicle-authority.scenario.rejected] -->

| Fact | Value |
|---|---|
| RID | `rad:z3xXXCQXCTquvAawh41YYs8yC8xmk` |
| Visibility | `private` |
| Seeding policy on the authoring node | scope `all` |
| Radicle default branch | `master` |
| Authoring node alias | `brittonr` |
| Authoring node key | `did:key:z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx` |
| Allowed managed CI node | `did:key:z6MkkQCj5EczNiVzDzCkX9ewHNJ7NDEXSKbuRiS1x7o72yeG` |
| Personal node home | `~/.radicle` |
| Managed node home | `/var/lib/radicle` |
| Git remote | `rad` for canonical collaboration and CI events |

The checkout uses these Radicle remote forms:

```text
rad   rad://z3xXXCQXCTquvAawh41YYs8yC8xmk (fetch)
rad   rad://z3xXXCQXCTquvAawh41YYs8yC8xmk/z6MksnXbFoE8zkCkGWhHc8zuxpnEUhrJHv2KECRV4GSv9gkx (push)
```

Push canonical collaboration updates with `git push rad HEAD:master` only after
reviewing the merged tree and verifying the remote tip. Pushes to GitHub do not
trigger CI or CD.

## CI architecture

<!-- r[impl repository-hosting.kiln-ci-route] -->
<!-- r[verify repository-hosting.kiln-ci-route.scenario.accepted] -->
<!-- r[verify repository-hosting.kiln-ci-route.scenario.rejected] -->

The route consists of the Radicle node, CI broker, Kiln host, Lattice workflow
shell, source-admission shell, bounded Nix provider, and report service.
Whether they are running is checked with the operator checks below.

Component ownership follows the Onix architecture boundary:

- **Radicle node** owns repository replication and event observation.
- **Radicle CI broker** filters events and sends one admitted event to the Kiln adapter.
- **Kiln host** owns durable operation meaning and the terminal CI result.
- **Lattice shell** executes the fixed workflow and bounded provider request.
- **Source-admission shell** exposes only the reviewed Seaglass repository view to the provider.
- **Nix provider** runs one fixed `nix flake check --no-update-lock-file` command with finite output, time, polling, and teardown.
- **Report service** serves bounded published results from a read-only directory.
- **Seaglass** owns its flake checks and release decisions.

The host and Lattice services use separate users, state roots, and sockets. The broker cannot connect to the Lattice socket. The provider cannot read Radicle keys, node sockets, policy state, home directories, or unrelated repositories.

### Broker trigger filter

The broker admits only default-branch events for the Seaglass RID when `flake.nix` is present:

```nix
services.radicle.ci.broker.settings.triggers = [
  {
    adapter = "kiln";
    filters = [
      {
        And = [
          { Repository = "rad:z3xXXCQXCTquvAawh41YYs8yC8xmk"; }
          { HasFile = "flake.nix"; }
          "DefaultBranch"
        ];
      }
    ];
  }
];
```

### Bounded execution and reports

The broker admits one adapter at a time. The route has a two-hour broker limit, an eight-core CPU quota, a 24 GiB memory limit, and bounded retained output. Local options such as `--option timeout 0` do not change broker policy, so a local pass does not show that a hosted run fits the limit.

The report service binds to loopback and reads `/var/lib/radicle-ci/reports`
through a read-only service boundary. Traefik owns the Tailnet-only HTTPS
route; a reachable loopback report index does not show that every external
network path reaches it.

### Source refresh and status propagation

A root source-admission service applies read-only access to the exact managed Seaglass repository. A path unit reapplies that access after pack or `master` reference changes.

The broker writes job status objects into managed Radicle storage. A status-sync path watches the bot signed-reference namespace and runs a bounded sync after updates.

A terminal check failure can be a valid CI result. It proves that the route completed and published its observed verdict. It does not convert a failed check into success.

## Seaglass check scope

<!-- r[impl repository-hosting.ci-parity-gate] -->
<!-- r[verify repository-hosting.ci-parity-gate.scenario.partial] -->
<!-- r[verify repository-hosting.ci-parity-gate.scenario.rejected] -->

Kiln runs `nix flake check --no-update-lock-file` on the admitted Radicle
revision, so the hosted scope is exactly the `checks.x86_64-linux` set in
`flake.nix` (browser E2E, workspace Nextest, harness matrix, script-tools
tests, output-path authority, generated constants, unit2nix source routing,
architecture, Octet, Clippy, WASM, and Nix builds). A check definition is not
evidence that a given revision passed a hosted run.

`browser-e2e-default` serves the debug `dx-web-build` WASM artifact in the Nix
sandbox and uses pinned Firefox/geckodriver and `scripts/nix-browser-bridge.py`
to run six existing ignored Nextest interactions through their unchanged HTTP
driver. Its enforcing budget requires all six distinct tests to pass on the
first attempt without retries, failures, timeouts, or panics; the Nix output
retains browser, app, test, and retry logs. It does not execute OMP JavaScript
Eval or cover the larger ignored browser suite, visual/device matrix, live
connectors, VM browser, or production deployment. Those suites, Steel runtime
examples, proof-carrying fixture execution, and generated-artifact regeneration
remain local operator rails; see `docs/ci-gates.md` and
`scripts/check-generated-artifacts.sh` for scope.

The unit2nix input pinned in `flake.lock` separates clean source-tree hashes
(`crate-hashes.json`) from canonical Git-object hashes for exact Cargo
revisions (`git-object-hashes.json`); it does not repin mutable `.git`
metadata. A fresh offline Nix store needs the pinned inputs acquired online or
from a trusted signed binary cache before the check can run.

## Private seeding procedure

1. Add the reviewed managed node DID to `visibility.private.allow`.
2. Add the RID to the managed node with seed scope `all`.
3. Fetch from the connected authoring node.
4. Verify `refs/rad/id` and the required source commit in managed storage.
5. Do not seed the RID from a public node unless publication policy changes.

## Operator checks

Use read-only checks before a route drill:

```text
systemctl is-active radicle-node.service
systemctl is-active radicle-ci-broker.service
systemctl is-active radicle-ci-reports.service
systemctl is-active kiln-aspen-ci-host.service
systemctl is-active kiln-aspen-ci-lattice.service
systemctl is-active kiln-aspen-ci-source-admission.service
```

After a push, verify these facts separately:

1. Radicle `master` names the pushed commit.
2. The report index names the same commit.
3. The run has a terminal status.
4. The event queue is empty.
5. Source refresh and status sync did not fail.

## Non-claims

<!-- r[impl repository-hosting.evidence-boundary] -->
<!-- r[verify repository-hosting.evidence-boundary.scenario.accepted] -->
<!-- r[verify repository-hosting.evidence-boundary.scenario.rejected] -->

- Private hosting does not encrypt repository objects.
- A digest does not prove source authenticity by itself.
- Service health does not prove arbitrary host isolation.
- A terminal CI result does not prove product correctness.
- A successful CI result does not prove deployment success or release eligibility.
- GitHub mirror agreement does not transfer Radicle governance.
