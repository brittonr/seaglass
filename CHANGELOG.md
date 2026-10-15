# Changelog

## Unreleased

### Public source cutover

- Prepare an independent, history-safe public source checkout for [brittonr/seaglass](https://github.com/brittonr/seaglass), without importing legacy private Git history or unrelated local work.
- Regenerate the README and align contribution and private security-report guidance with the public source-only route.
- Exclude examples, training material and private historical reports; remove bundled demo content while retaining production runtime data generation.
- Preserve AGPL-3.0-or-later for first-party code, including the SDK and tiered-cache, earlier grants, Onix Research attribution and outside-owned terms.
- Keep pinned-source access failures, known dependency advisories and production-security limitations explicit. This cutover does not approve binary/crate/app distribution or establish production support, hosted CI, a broad build/test pass or an SLA.
