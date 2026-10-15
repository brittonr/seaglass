# Contract for selected Nickel export artifact jobs.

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

  _SafeGeneratedPath = fun label value =>
    let path = _RepoPath label value in
    if std.string.is_match "^seaglass-config-nickel/src/contracts/generated/[A-Za-z0-9._-]+\\.ncl$" path then
      path
    else
      std.contract.blame_with_message "expected generated Nickel contract output path" label,

  _ExportFormat = fun label value =>
    if std.is_string value then
      if std.array.elem value ["nickel"] then
        value
      else
        std.contract.blame_with_message "expected supported export format" label
    else
      std.contract.blame_with_message "expected a string" label,

  _ContractMode = fun label value =>
    if std.is_string value then
      if std.array.elem value ["none", "schema-catalog"] then
        value
      else
        std.contract.blame_with_message "expected supported contract mode" label
    else
      std.contract.blame_with_message "expected a string" label,

  _FreshnessPolicy = fun label value =>
    if std.is_string value then
      if std.array.elem value ["check-only", "update"] then
        value
      else
        std.contract.blame_with_message "expected supported freshness policy" label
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

  ExportJob = {
    name | _NonEmptyString,
    source | _RepoPath,
    deps | Array _RepoPath,
    contract_mode | _ContractMode,
    format | _ExportFormat,
    output | _SafeGeneratedPath,
    freshness | _FreshnessPolicy,
    owner | _NonEmptyString,
    failure_handoff | _NonEmptyString,
  },

  ExportManifest = {
    purpose | _NonEmptyString,
    selected_slice | _NonEmptyString,
    shell | _RepoPath,
    jobs | _NonEmptyArray ExportJob,
  },
}
