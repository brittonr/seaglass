//! Browser preflight doctor functional core.
//!
//! Pure classification and report rendering live here. Browser, filesystem, and
//! environment probing stay in command/wrapper shells and pass bounded facts in.
//!
//! Preflight classification also carries the deferred external-failure harness boundary.
// r[verify testing.chaoscontrol-external-failure-harness]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.campaign]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.dependency]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.dry-run]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.kvm-blocked]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.non-claim]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.replay]
// r[verify testing.chaoscontrol-external-failure-harness.scenario.replay-negative]

include!("readiness/part01.rs");
include!("readiness/part02.rs");
