# Contract for the pinned real-world validation corpus manifest.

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

  _Digest = fun label value =>
    if std.is_string value && std.string.is_match "^[0-9a-f]{64}$" value then
      value
    else
      std.contract.blame_with_message "expected a 64-character lowercase hexadecimal digest" label,

  Source = {
    id | _NonEmptyString,
    revision | _NonEmptyString,
    url | _NonEmptyString,
    license | _NonEmptyString,
  },

  Slice = {
    id | _NonEmptyString,
    source_id | _NonEmptyString,
    path | _NonEmptyString,
    role | _NonEmptyString,
    materializer | _NonEmptyString,
    rows | _Positive,
    columns | Array _NonEmptyString,
    selection | _NonEmptyString,
    bytes | _Positive,
    algorithm | _NonEmptyString,
    canonicalization | _NonEmptyString,
    digest | _Digest,
  },

  Manifest = {
    schema | _NonEmptyString,
    converter | _NonEmptyString,
    sources | Array Source,
    slices | Array Slice,
  },
}
