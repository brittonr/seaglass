let C = import "../../../contracts/readiness_profile.ncl" in
{
  profiles = [
    {
      name = "ci",
      purpose = "Malformed CI profile that incorrectly claims default-local behavior.",
      environment = "ci",
      default_local = true,
      required_rails = ["ci-metadata"],
      optional_rails = [],
      gate_classes = ["metadata"],
      evidence_roots = ["target/ci"],
      exclusions = ["live-external"],
      failure_handoff = "Attach profile failure.",
      live_connector_scope = [],
      release_handoff = false,
    },
  ],
} | C.ReadinessProfileSet
