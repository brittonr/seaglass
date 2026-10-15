use super::*;

pub fn assemble_production_evidence(input: &serde_json::Value) -> Result<serde_json::Value> {
    crate::connector_production_evidence_assembler::assemble(input)
}

pub fn check_production_evidence_assembler(args: &[String]) -> Result<()> {
    crate::connector_production_evidence_assembler::check(&repo_root(), args)
}

#[cfg(test)]
pub fn validate_output(connector_id: &str, output: &serde_json::Value) -> Result<()> {
    crate::connector_production_evidence_assembler::validate_output(connector_id, output)
}
