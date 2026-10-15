# Contributing to Seaglass

## Repository and review route

The public source repository is
[brittonr/seaglass](https://github.com/brittonr/seaglass). Use its issues and pull
requests for non-sensitive reports and proposed changes. Include the affected
revision, expected and observed behavior, and redacted reproduction code or steps.
Do not attach sample, customer or training datasets, credentials, or private
operational material. Synthetic test inputs generated at runtime are acceptable
only after their actual content is classified against the publication policy.

For contribution-routing questions, contact the existing package author at
**b@robitzs.ch**. No response time or acceptance guarantee is implied. For
sensitive findings, follow [SECURITY.md](SECURITY.md), not a public issue or pull
request. Do not assume that opening a pull request runs hosted CI.

## Set up and verify a change

Start with the [README prerequisites](README.md#prerequisites). Anonymous access
to all pinned dependencies is not established; commands require satisfied source
access, and a populated local cache is not an onboarding guarantee. Preserve
lockfiles unless deliberately updating a dependency; do not substitute
unreviewed revisions.

Select checks for the affected crate and surface. Exercise the actual changed
behavior, including a relevant failure case, and report commands, exit statuses,
revision and known exclusions. A metadata check or successful compilation is not
runtime proof. UI changes need actual browser evidence; component tests alone
do not prove browser interaction or visual behavior. Live connectors and
networking need their own authorized environment and bounded evidence.

Before requesting review:

- Keep changes focused; preserve unrelated local work, Onix Research attribution,
  retained earlier grants and third-party notices.
- Add behavior-focused regression coverage where appropriate, and update affected
  documentation and [CHANGELOG.md](CHANGELOG.md).
- Keep evidence free of secrets, credentials, customer data and private operational
  material; report unavailable prerequisites rather than claiming unrun checks.
- Install/run the [checked-in pre-commit rail](README.md#octettiger-style-pre-commit-rail)
  when its prerequisites are available; do not mistake it for hosted CI evidence.

Public-production support remains **unsupported-fail-closed**. This repository is
a source distribution; a contribution or passing local check does not establish
a production SLA, deployment approval, security support matrix or broader release.

## Public content boundary

Do not contribute or distribute examples or training data, including copies
embedded in documentation, assets, generated output, packages, binaries or Git
history. The exclusion applies regardless of license, sensitivity or synthetic
origin. Review actual content rather than relying on extensions or directory
names; ordinary production code and isolated behavioral test fixtures are not
automatically example content. Do not import legacy private history into this
public repository. See the [publication boundary](README.md#repository-hosting).
This publication restriction does not ban private processing or runtime data
generation by users.

## License of contributions

First-party contributions are under **AGPL-3.0-or-later**, the current Seaglass
license; see [`LICENSE`](LICENSE), [`NOTICE`](NOTICE) and the
[license scope and obligations](README.md#license). This includes SDK and
`tiered-cache` changes. Preserve separately licensed vendor/patch code and dataset
terms rather than applying the first-party license to them. Earlier MIT grants
and `tiered-cache`'s earlier `MIT OR Apache-2.0` option remain valid for earlier
copies; they are not a current whole-application dual-license option.
