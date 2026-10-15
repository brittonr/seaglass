let C = import "../../contracts/octet_lint_rollout.ncl" in
let valid = import "../../octet-lint-rollout.ncl" in
let unknown = {
  name = "unknown_future_lint",
  promotion_state = "review-required",
  owner = "fixture owner",
  disposition = "invalid fixture",
  evidence_command = "cargo octet check",
  promotion_criteria = "invalid fixture",
} in
(valid & {
  newly_reviewed = valid.newly_reviewed @ [unknown],
}) | C.Rollout
