# Shared contract for typed Seaglass readiness profiles.

{
  _NonEmptyString = fun label value =>
    if std.is_string value then
      if std.string.length (std.string.trim value) > 0 then
        value
      else
        std.contract.blame_with_message "expected a non-empty string" label
    else
      std.contract.blame_with_message "expected a string" label,

  ReadinessProfile = {
    name | _NonEmptyString,
    purpose | _NonEmptyString,
    environment | _NonEmptyString,
    default_local | Bool,
    required_rails | Array _NonEmptyString,
    optional_rails | Array _NonEmptyString,
    gate_classes | Array _NonEmptyString,
    evidence_roots | Array _NonEmptyString,
    exclusions | Array _NonEmptyString,
    failure_handoff | _NonEmptyString,
    live_connector_scope | Array _NonEmptyString | default = [],
    release_handoff | Bool | default = false,
  },

  ReadinessProfileSet = {
    profiles | Array ReadinessProfile,
  },
}
