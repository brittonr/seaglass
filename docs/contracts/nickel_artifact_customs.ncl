# Contract for selected Nickel artifact customs intake policy.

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

  _ArtifactClass = fun label value =>
    if std.is_string value then
      if std.array.elem value ["generated-contract", "rail-manifest"] then
        value
      else
        std.contract.blame_with_message "expected supported artifact class" label
    else
      std.contract.blame_with_message "expected a string" label,

  _SupportLabel = fun label value =>
    if std.is_string value then
      if std.array.elem value ["metadata-only", "default-local", "experimental"] then
        value
      else
        std.contract.blame_with_message "expected supported customs label" label
    else
      std.contract.blame_with_message "expected a string" label,

  _AllowedImportScope = fun label value =>
    if std.is_string value then
      if std.array.elem value ["none", "repo-relative"] then
        value
      else
        std.contract.blame_with_message "expected supported import scope" label
    else
      std.contract.blame_with_message "expected a string" label,

  Candidate = {
    id | _NonEmptyString,
    class | _ArtifactClass,
    artifact_path | _RepoPath,
    owner | _NonEmptyString,
    support_label | _SupportLabel,
    contract_family | _NonEmptyString,
    allowed_import_scope | _AllowedImportScope,
    positive_examples | _NonEmptyArray _RepoPath,
    negative_examples | _NonEmptyArray _RepoPath,
    evidence | _NonEmptyArray _RepoPath,
    runtime_support_boundary | _NonEmptyString,
    failure_handoff | _NonEmptyString,
  },

  CustomsPolicy = {
    purpose | _NonEmptyString,
    selected_slice | _NonEmptyString,
    checker | _RepoPath,
    candidates | _NonEmptyArray Candidate,
  },
}
