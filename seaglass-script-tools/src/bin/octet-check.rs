#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
// The canonical Octet wrapper verifies source identity and fail-closed catalog use.
// r[verify tigerstyle.legacy.zero-tiger-style-findings-at-deny-level]
// r[verify tigerstyle.legacy.zero-tiger-style-findings-at-deny-level.scenario.canonical-octet-command]
// r[verify tigerstyle.legacy.zero-tiger-style-findings-at-deny-level.scenario.compatibility-alias]
// r[verify tigerstyle.legacy.zero-tiger-style-findings-at-deny-level.scenario.unreviewed-lint]
// r[verify tigerstyle.octet-catalog-rollout]
// r[verify tigerstyle.octet-catalog-rollout.scenario.blocked]
// r[verify tigerstyle.octet-catalog-rollout.scenario.promoted]
// r[verify tigerstyle.octet-source-identity]
// r[verify tigerstyle.octet-source-identity.scenario.divergent-update]
// r[verify tigerstyle.octet-source-identity.scenario.source-mismatch]

fn main() {
    seaglass_script_tools::repo_script_wrappers::run_and_exit(
        seaglass_script_tools::repo_script_wrappers::octet_check_main(),
    );
}
