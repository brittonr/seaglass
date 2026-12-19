# Security

## Report a vulnerability privately

Contact **b@robitzs.ch**, the existing package-author contact recorded in
`seaglass-cli/Cargo.toml`, for private vulnerability reports. This is a maintainer
contact, **not a dedicated or guaranteed-monitored security inbox**. No response,
patch timeline, support hours or SLA is promised. A GitHub private-advisory route
has not been established for the private canonical repository.

Do not publish exploit details, credentials, customer data or private operational
material in public issues or mirror pull requests. Send the affected revision,
a concise impact description and a minimal redacted reproduction. Arrange any
sensitive additional transfer with the maintainer; email is not a promise of
secure storage or encrypted transport.

## Support and deployment boundary

Repository preparation and internal dogfood checks do not establish a maintained
security-release support matrix. Public-production support remains
**unsupported-fail-closed** under the existing
[production readiness boundary](docs/dogfood-public-production-readiness.md).
Its security/privacy family still requires reviewed production ownership,
vulnerability-response ownership and dependency/advisory sign-off; this contact
page does not satisfy that promotion evidence.

Use non-sensitive test data when evaluating the application. Authored pipeline
execution, plugins, native file access and host-approved connector access should
be evaluated within the relevant documented trust boundaries; no untrusted-code
sandbox or production isolation guarantee follows from this page.
