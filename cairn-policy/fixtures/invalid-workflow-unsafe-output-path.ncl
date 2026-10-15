# A workflow output path cannot traverse outside its change package.
let Contracts = import "../contracts.ncl" in

{
  id = "unsafe-output-path",
  artifacts = [
    {
      output_path = "../proposal.md",
      path_kind = "file",
    },
  ],
} | Contracts.WorkflowSchema
