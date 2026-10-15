let C = import "../../contracts/octet_lint_rollout.ncl" in
let valid = import "../../octet-lint-rollout.ncl" in
(valid & {
  source.reviewed_revision = "0000000000000000000000000000000000000000",
}) | C.Rollout
