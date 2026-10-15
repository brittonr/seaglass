let C = import "../../../contracts/readiness_profile.ncl" in
{
  profiles = [
    {
      name = "release",
      purpose = "Malformed release profile missing failure handoff.",
      environment = "release",
      default_local = false,
      required_rails = ["dogfood-release-readiness"],
      optional_rails = [],
      gate_classes = ["release"],
      evidence_roots = ["evidence/final"],
      exclusions = ["public-production"],
      live_connector_scope = [],
      release_handoff = true,
    },
  ],
} | C.ReadinessProfileSet
