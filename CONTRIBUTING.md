# Contributing to Seaglass

## Repository and review route

The canonical repository is **private Radicle**, RID
`rad:z3xXXCQXCTquvAawh41YYs8yC8xmk`. GitHub is a mirror, not an active CI or
deployment route. See [hosting policy](docs/radicle-hosting.md) for the
collaboration boundary; this preparation does not change repository visibility.

For a bug or proposed change, provide a minimal reproduction, expected and
observed behavior, and the relevant revision. Use the canonical issue/patch
route if you already have authorized access. If you do not, contact the existing
package author at **b@robitzs.ch** to ask about contribution access or routing.
Do not assume a mirror pull request triggers review or CI. No response time or
acceptance guarantee is implied. For sensitive findings, follow
[SECURITY.md](SECURITY.md), not a public issue.

## Set up and verify a change

Start with the [README prerequisites and quick start](README.md#prerequisites).
Anonymous fetch probes currently fail for pinned Rats, Kamacite and transitive
`onix-artifact` sources; see the evidence linked in those prerequisites. The
commands are usable only after source access is satisfied, and a working
developer cache is not an onboarding guarantee. Preserve lockfiles unless
deliberately updating a dependency; do not substitute unreviewed revisions.

Inside the development shell, select checks for the affected surface using the
[full test harness owner map](docs/full-test-harness.md). For example:

```bash
# Headless run/report/receipt changes
cargo test --locked -p seaglass-cli --test audit_receipt_acceptance

# Cheap workspace/harness inventory consistency (not a build or test run)
./scripts/check-full-test-harness-matrix.sh --metadata-only
```

Exercise the actual changed behavior, including a relevant failure case. UI
changes need actual browser evidence, not component tests alone. Live connectors,
browser/visual, networking and VM rails have separate prerequisites and scopes;
ordinary workspace tests do not substitute for them. See [CI gates](docs/ci-gates.md).

Before requesting review:

- Keep changes focused; preserve unrelated local work, Onix Research attribution,
  retained earlier grants and third-party notices.
- Add behavior-focused regression coverage where appropriate, and update affected
  documentation and [CHANGELOG.md](CHANGELOG.md).
- Report commands, exit statuses, revision and known exclusions. Remove secrets,
  credentials, customer data and private operational material from attachments.
- Install/run the [checked-in pre-commit rail](README.md#octettiger-style-pre-commit-rail)
  when its prerequisites are available; do not mistake it for hosted CI evidence.

Internal release handoff follows [dogfood readiness](docs/dogfood-release-readiness.md).
Public-production promotion remains governed by the existing
[fail-closed production boundary](docs/dogfood-public-production-readiness.md).
A contribution or passing local check does not publish a release or expand support.

## License of contributions

First-party contributions are under **AGPL-3.0-or-later**, the current Seaglass
license; see [`LICENSE`](LICENSE), [`NOTICE`](NOTICE) and the
[license scope and obligations](README.md#license). This includes SDK and
`tiered-cache` changes. Preserve separately licensed vendor/patch code and dataset
terms rather than applying the first-party license to them. Earlier MIT grants
and `tiered-cache`'s earlier `MIT OR Apache-2.0` option remain valid for earlier
copies; they are not a current whole-application dual-license option.
