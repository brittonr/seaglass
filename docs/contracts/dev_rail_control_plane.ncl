# Contract for selected development/readiness rail control-plane metadata.

{
  _NonEmptyString = fun label value =>
    if std.is_string value then
      if std.string.length (std.string.trim value) > 0 then
        value
      else
        std.contract.blame_with_message "expected a non-empty string" label
    else
      std.contract.blame_with_message "expected a string" label,

  _RepoPath = fun label value =>
    if std.is_string value then
      let trimmed = std.string.trim value in
      let segment = "([A-Za-z0-9_-][A-Za-z0-9._-]*|\\.[A-Za-z0-9_-][A-Za-z0-9._-]*)" in
      let path_pattern = "^%{segment}(/%{segment})*$" in
      if std.string.length trimmed > 0 && std.string.is_match path_pattern trimmed then
        trimmed
      else
        std.contract.blame_with_message "expected repository-relative path" label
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

  _ProfileKind = fun label value =>
    if std.is_string value then
      let valid = ["default-local", "optional-expensive", "browser", "visual", "vm", "p2p", "connector", "public-production", "release-readiness"] in
      if std.array.elem value valid then
        value
      else
        std.contract.blame_with_message "expected a supported readiness profile" label
    else
      std.contract.blame_with_message "expected a string" label,

  _ServicePrerequisite = {
    name | _NonEmptyString,
    required | Bool,
    boundary | _NonEmptyString,
  },

  RailEntry = {
    id | _NonEmptyString,
    owner | _NonEmptyString,
    command_alias | _NonEmptyString,
    source_manifest | _RepoPath,
    adapter | _RepoPath,
    effect_boundary_shell | Bool,
    profiles | _NonEmptyArray _ProfileKind,
    required_evidence | _NonEmptyArray _RepoPath,
    positive_coverage | _NonEmptyArray _NonEmptyString,
    negative_coverage | _NonEmptyArray _NonEmptyString,
    failure_handoff | _NonEmptyString,
    service_prerequisites | Array _ServicePrerequisite,
    support_boundary | _NonEmptyString,
  },

  DevRailControlPlane = {
    purpose | _NonEmptyString,
    selected_slice | _NonEmptyString,
    shell_effects_owned_by | _NonEmptyString,
    unsupported_profiles | _NonEmptyArray _ProfileKind,
    rails | _NonEmptyArray RailEntry,
  },
}
