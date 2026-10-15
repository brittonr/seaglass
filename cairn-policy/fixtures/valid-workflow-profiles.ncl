# Positive workflow-schema fixture.
let Base = import "../generated/cairn-policy.base.json" in
let Contracts = import "../contracts.ncl" in

Base.schemas | Array Contracts.WorkflowSchema
