# Contract for default-off benchmark scale profiles.

{
  _NonEmptyString = fun label value =>
    if std.is_string value && std.string.length (std.string.trim value) > 0 then
      value
    else
      std.contract.blame_with_message "expected a non-empty string" label,

  _Positive = fun label value =>
    if std.is_number value && value > 0 then
      value
    else
      std.contract.blame_with_message "expected a positive number" label,

  _IdentityMode = fun label value =>
    if value == "pinned" || value == "sidecar" then value
    else std.contract.blame_with_message "expected pinned or sidecar identity mode" label,

  _Format = fun label value =>
    if value == "1brc-semicolon" || value == "parquet" || value == "csv" then value
    else std.contract.blame_with_message "expected a supported scale dataset format" label,

  Caps = {
    max_rows | _Positive,
    max_bytes | _Positive,
    max_seconds | _Positive,
    memory_mb | _Positive,
  },

  Executor = {
    streaming | Bool,
    memory_tracking | Bool,
    caching | Bool,
    chunk_rows | _Positive,
  },

  Identity = {
    mode | _IdentityMode,
    digest | String,
  },

  Profile = {
    id | _NonEmptyString,
    dataset | _NonEmptyString,
    source | _NonEmptyString,
    revision | _NonEmptyString,
    cache_path | _NonEmptyString,
    format | _Format,
    identity | Identity,
    caps | Caps,
    executor | Executor,
  },

  Catalog = {
    schema | _NonEmptyString,
    profiles | Array Profile,
  },
}
