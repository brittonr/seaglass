let C = import "../../../contracts/test_harness.ncl" in
{
  purpose = "bad matrix with non-bool default-local",
  required_coverage_kinds = ["unit", "negative"],
  workspace_areas = [
    {
      area = "fixture-area",
      members = ["fixture-crate"],
      rails = [{ name = "fixture", command = "scripts/check-fixture.sh", kind = "unit", default_local = "yes", evidence = ["target/fixture.log"] }],
      positive_cases = ["happy path"],
      negative_cases = ["bad input"],
      failure_handoff = "attach logs",
    },
  ],
  cross_cutting_rails = [{ name = "cross", command = "scripts/check-cross.sh", kind = "negative", default_local = false, evidence = ["target/cross.log"] }],
} | C.FullTestHarnessMatrix
