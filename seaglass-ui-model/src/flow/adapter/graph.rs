//! Compatibility adapter between stable port facts and petgraph node indices.
//!
//! Stable UI-model APIs expose `NodeOrdinal` and `PortRef`. Legacy callers can
//! continue to use `GraphNodeIndex` through these explicit conversions.

pub fn node_to_fact(
    index: crate::flow::types::GraphNodeIndex,
) -> Option<crate::flow::types::NodeOrdinal> {
    u32::try_from(index.index())
        .ok()
        .map(crate::flow::types::NodeOrdinal::new)
}

pub fn fact_to_node(
    index: crate::flow::types::NodeOrdinal,
) -> Option<crate::flow::types::GraphNodeIndex> {
    index
        .as_usize()
        .map(crate::flow::types::GraphNodeIndex::new)
}

pub fn port_to_fact(
    index: crate::flow::types::GraphNodeIndex,
    is_output: bool,
) -> Option<crate::flow::types::PortRef> {
    node_to_fact(index).map(|node| crate::flow::types::PortRef::from_output_flag(node, is_output))
}

pub fn fact_to_port(
    port: crate::flow::types::PortRef,
) -> Option<(crate::flow::types::GraphNodeIndex, bool)> {
    fact_to_node(port.node()).map(|index| (index, port.is_output()))
}

pub fn pending_to_fact(
    connecting_from: Option<(crate::flow::types::GraphNodeIndex, bool)>,
) -> crate::flow::types::PendingPort {
    connecting_from.and_then(|(index, is_output)| port_to_fact(index, is_output))
}

pub fn fact_to_pending(
    connecting_from: crate::flow::types::PendingPort,
) -> Option<(crate::flow::types::GraphNodeIndex, bool)> {
    connecting_from.and_then(fact_to_port)
}
