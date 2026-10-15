let C = import "../../../contracts/readiness_profile.ncl" in
{
  profiles = [
    {
      name = "local",
      purpose = "Malformed profile with no required rails.",
      environment = "local",
      default_local = true,
      required_rails = [],
      optional_rails = [],
      gate_classes = ["metadata"],
      evidence_roots = ["docs"],
      exclusions = ["public-production"],
      failure_handoff = "Attach profile failure.",
      live_connector_scope = [],
      release_handoff = false,
    },
  ],
} | C.ReadinessProfileSet
