# A default workflow profile must be in the allowed profile set.
let Base = import "../generated/cairn-policy.base.json" in

Base & {
  workflow_profile_policy | force = Base.workflow_profile_policy & {
    default_profile | force = "unsupported-profile",
  },
}
