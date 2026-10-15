let Contracts = import "../contracts.ncl" in
{
  id = "unsafe-seaglass-workspace",
  requirement_sources = [
    { root = "../.cairn/specs", source_kind = "accepted_specs", extensions = ["md"] },
  ],
  evidence_sources = [
    { root = "vendor", source_kind = "ambient_source", extensions = ["rs"] },
  ],
  marker_verbs = ["claims"],
} | Contracts.TraceabilityProfile
