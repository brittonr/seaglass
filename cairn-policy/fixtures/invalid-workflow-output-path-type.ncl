# A workflow output path with the wrong type must fail.
let Contracts = import "../contracts.ncl" in

{
  id = "wrong-output-path-type",
  artifacts = [
    {
      output_path = 1,
      path_kind = "file",
    },
  ],
} | Contracts.WorkflowSchema
