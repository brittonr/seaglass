let C = import "../../../contracts/dev_rail_control_plane.ncl" in
{
  purpose = "bad rail catalog",
  selected_slice = "full-test-harness-matrix",
  shell_effects_owned_by = "scripts/check-dev-rail-control-plane.sh",
  unsupported_profiles = ["browser"],
  rails = [
    {
      id = "bad-rail",
      owner = "docs/testing",
      command_alias = "bad",
      source_manifest = "docs/full-test-harness.ncl",
      adapter = "scripts/check-full-test-harness-matrix.sh",
      effect_boundary_shell = true,
      profiles = ["default-local", "live-production"],
      required_evidence = ["docs/full-test-harness.ncl"],
      positive_coverage = ["positive case"],
      negative_coverage = ["negative case"],
      failure_handoff = "Attach failure.",
      service_prerequisites = [],
      support_boundary = "No promotion.",
    },
  ],
} | C.DevRailControlPlane
