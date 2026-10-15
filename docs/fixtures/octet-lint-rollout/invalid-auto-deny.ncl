let C = import "../../contracts/octet_lint_rollout.ncl" in
let valid = import "../../octet-lint-rollout.ncl" in
let auto_denied = {
  name = "ignored_join_handle",
  promotion_state = "deny-without-review",
  owner = "fixture owner",
  disposition = "invalid fixture",
  evidence_command = "cargo octet check",
  promotion_criteria = "invalid fixture",
} in
(valid & {
  newly_reviewed = valid.newly_reviewed @ [auto_denied],
}) | C.Rollout
