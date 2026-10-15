let DirtyPath = {
  path | String,
  reason | String,
} in
let CommandResult = {
  command | String,
  result | String,
} in
let CleanHeadVerificationCheckpoint = {
  target_commit | String,
  question | String,
  inspected_evidence | Array String,
  successor_checkpoint | String,
  verification_tree | String,
  git_status | Array String,
  dirty_review_scope_paths | Array DirtyPath,
  excluded_dirty_paths | Array DirtyPath,
  commands | Array CommandResult,
  oracle_decision | String,
  owner | String,
  next_action | String,
} in
{
  target_commit = "<git rev-parse --short=9 HEAD for the verified code revision>",
  question = "<oracle/checkpoint question being answered>",
  inspected_evidence = ["<pueue task id, run id, evidence path, or log inspected>"],
  successor_checkpoint = "<newer checkpoint path when target_commit is not current HEAD, otherwise none>",
  verification_tree = "clean-head | dirty-working-tree | isolated-worktree",
  git_status = ["<git status --short --untracked-files=all line>"],
  dirty_review_scope_paths = [],
  excluded_dirty_paths = [
    {
      path = "<dirty path outside reviewed scope>",
      reason = "<why this cannot affect cited verification>",
    },
  ],
  commands = [
    {
      command = "<exact command>",
      result = "pass | fail | blocked",
    },
  ],
  oracle_decision = "<decision when dirty review-scope paths exist, otherwise none>",
  owner = "<decision owner>",
  next_action = "<follow-up or none>",
} | CleanHeadVerificationCheckpoint
