mod connections;
mod nodes;
mod roles;

use super::*;
use alloc::string::ToString;
use alloc::vec;

const CREATED_AT: &str = "";
const SOURCE_NODE_ID: &str = "node_1";
const TARGET_NODE_ID: &str = "node_2";
const ADDED_NODE_ID: &str = "node_3";
const MISSING_NODE_ID: &str = "missing";
const SOURCE_LABEL: &str = "Source";
const TARGET_LABEL: &str = "Target";
const ADDED_LABEL: &str = "Third";
const DUPLICATE_LABEL: &str = "Duplicate";
const SOURCE_X: f32 = 10.0;
const SOURCE_Y: f32 = 20.0;
const MOVED_X: f32 = 120.0;
const MOVED_Y: f32 = 240.0;
const FINITE_Y: f32 = 1.0;

fn sample_pipeline() -> crate::pipeline::PipelineSpec {
    let mut pipeline = crate::pipeline::PipelineSpec::new(CREATED_AT.to_string());
    let mut source = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"),
        SOURCE_LABEL,
    );
    source.position = Some(crate::editor::Position::new(SOURCE_X, SOURCE_Y));
    let mut target = crate::pipeline::NodeSpec::new(
        crate::pipeline::NodeId::try_from(TARGET_NODE_ID).expect("valid fixture ID"),
        TARGET_LABEL,
    );
    target.role = Some(crate::pipeline::NodeRoleKind::Transform);
    pipeline.pipeline = vec![source, target];
    pipeline
}
