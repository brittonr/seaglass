let C = import "../../../contracts/readiness_profile.ncl" in
{
  profiles = [
    {
      name = "live-external",
      purpose = "Malformed live profile that substitutes dogfood evidence for live connector evidence.",
      environment = "live-external",
      default_local = false,
      required_rails = ["live-external-integration-gates"],
      optional_rails = [],
      gate_classes = ["live", "credentialed"],
      evidence_roots = ["evidence/dogfood-live"],
      exclusions = ["public-production"],
      failure_handoff = "Attach profile failure.",
      live_connector_scope = ["postgres", "postgres-rust-adapter", "s3", "http-webhook"],
      release_handoff = false,
    },
  ],
} | C.ReadinessProfileSet
