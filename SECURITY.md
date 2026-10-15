# Security

## Report a vulnerability privately

Contact **b@robitzs.ch**, the existing package-author contact recorded in
`seaglass-cli/Cargo.toml`, for private vulnerability reports. This is a maintainer
contact, **not a dedicated or guaranteed-monitored security inbox**. No response,
patch timeline, support hours or SLA is promised. No GitHub private-advisory
reporting route is claimed here; use the maintainer contact above.

Do not publish exploit details, credentials, customer data or private operational
material in public issues or pull requests. Send the affected revision,
a concise impact description and a minimal redacted reproduction. Arrange any
sensitive additional transfer with the maintainer; email is not a promise of
secure storage or encrypted transport.

## Support and deployment boundary

This public repository distributes source. It does not establish a maintained
security-release support matrix or production deployment approval.
Public-production support remains **unsupported-fail-closed**. Source publication
does not clear outstanding dependency advisories or replace reviewed production,
vulnerability-response and security/privacy ownership. No blanket security
clearance follows from the repository being public.
Pinned dependency access also remains limited; see [source prerequisites](README.md#prerequisites).
Neither this review nor a populated local cache proves anonymous clean-clone
builds, resolved dependency advisories or production-security readiness.

Use non-sensitive test data when evaluating the application. Authored pipeline
execution, plugins, native file access and host-approved connector access should
be evaluated within the relevant documented trust boundaries; no untrusted-code
sandbox or production isolation guarantee follows from this page.
