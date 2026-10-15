# A workflow artifact without output authority must fail.
let Contracts = import "../contracts.ncl" in

{
  id = "missing-output-path",
  artifacts = [
    {
      path_kind = "file",
    },
  ],
} | Contracts.WorkflowSchema
