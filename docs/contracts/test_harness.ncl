# Shared contracts for full test harness and repeated docs rail metadata.

{
  _NonEmptyString = fun label value =>
    if std.is_string value then
      if std.string.length (std.string.trim value) > 0 then
        value
      else
        std.contract.blame_with_message "expected a non-empty string" label
    else
      std.contract.blame_with_message "expected a string" label,

  _CoverageKind = fun label value =>
    if std.is_string value then
      let valid = ["unit", "integration", "negative", "browser", "visual", "live", "property-stress", "release-readiness"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected a full-test-harness coverage kind" label
    else
      std.contract.blame_with_message "expected a string" label,

  _EvidencePath = fun label value =>
    if std.is_string value then
      let trimmed = std.string.trim value in
      let segment = "([A-Za-z0-9_-][A-Za-z0-9._-]*|\\.[A-Za-z0-9_-][A-Za-z0-9._-]*)" in
      let path_pattern = "^%{segment}(/%{segment})*$" in
      if std.string.length trimmed > 0 && std.string.is_match path_pattern trimmed then
        trimmed
      else
        std.contract.blame_with_message "expected repository-relative evidence path" label
    else
      std.contract.blame_with_message "expected a string" label,

  _NonEmptyArray = fun item label value =>
    if std.is_array value then
      if std.array.length value > 0 then
        value | Array item
      else
        std.contract.blame_with_message "expected a non-empty array" label
    else
      std.contract.blame_with_message "expected an array" label,

  Rail = {
    name | _NonEmptyString,
    command | _NonEmptyString,
    kind | _CoverageKind,
    default_local | Bool,
    evidence | _NonEmptyArray _EvidencePath,
  },

  WorkspaceArea = {
    area | _NonEmptyString,
    members | _NonEmptyArray _NonEmptyString,
    rails | _NonEmptyArray Rail,
    positive_cases | _NonEmptyArray _NonEmptyString,
    negative_cases | _NonEmptyArray _NonEmptyString,
    failure_handoff | _NonEmptyString,
  },

  FullTestHarnessMatrix = {
    purpose | _NonEmptyString,
    required_coverage_kinds | _NonEmptyArray _CoverageKind,
    workspace_areas | _NonEmptyArray WorkspaceArea,
    cross_cutting_rails | _NonEmptyArray Rail,
  },
}
