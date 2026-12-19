//! Unified cell/column lineage graph across native transformations and process-port provenance.

const MAX_GRAPH_EDGES: usize = 65_536;
const MAX_TRAVERSAL_STEPS: usize = 65_536;

/// Directed column/cell provenance edge across a native stage or out-of-process port.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineageEdge {
    pub stage_id: String,
    pub source_column: String,
    pub target_column: String,
    pub operation: String,
    pub rule_id: Option<String>,
}

/// Deterministic, cycle-safe lineage graph unifying native pipeline stages and `AbiProvenanceEdge`s.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineageGraph {
    edges: Vec<LineageEdge>,
}

impl LineageGraph {
    /// Construct an empty lineage graph.
    pub const fn new() -> Self {
        Self { edges: Vec::new() }
    }

    /// Construct a lineage graph from pre-collected edges, deduplicating deterministically.
    pub fn from_edges(edges: Vec<LineageEdge>) -> Self {
        let mut graph = Self::new();
        for edge in edges {
            graph.add_edge(edge);
        }
        graph
    }

    /// Return all recorded provenance edges in insertion order.
    pub fn edges(&self) -> &[LineageEdge] {
        &self.edges
    }

    /// Append one edge if within the hard edge ceiling and not already recorded.
    pub fn add_edge(&mut self, edge: LineageEdge) {
        if self.edges.len() >= MAX_GRAPH_EDGES {
            return;
        }
        if edge.source_column.trim().is_empty() || edge.target_column.trim().is_empty() {
            return;
        }
        if !self.edges.contains(&edge) {
            self.edges.push(edge);
        }
    }

    /// Ingest column provenance edges from native `TransformationSpec` definitions.
    pub fn ingest_transformation_specs(
        &mut self,
        stage_id: &str,
        specs: &[crate::TransformationSpec],
    ) {
        for spec in specs {
            if !spec.enabled {
                continue;
            }
            for edge in extract_transformation_edges(stage_id, spec) {
                self.add_edge(edge);
            }
        }
    }

    /// Ingest column provenance edges for every node in a `PipelineSpec`.
    pub fn ingest_pipeline_spec(&mut self, spec: &crate::PipelineSpec) {
        for (node_idx, node) in spec.pipeline.iter().enumerate() {
            let stage_id = if node.name.trim().is_empty() {
                format!("node_{node_idx}")
            } else {
                node.name.clone()
            };
            self.ingest_transformation_specs(&stage_id, &node.transformations);
        }
    }

    /// Ingest cross-boundary provenance edges emitted by an out-of-process provider port.
    pub fn ingest_abi_provenance_edges(
        &mut self,
        stage_id: &str,
        edges: &[seaglass_registry_model::AbiProvenanceEdge],
    ) {
        for edge in edges {
            self.add_edge(LineageEdge {
                stage_id: stage_id.to_string(),
                source_column: edge.source_column.clone(),
                target_column: edge.target_column.clone(),
                operation: edge.derivation_op.clone(),
                rule_id: edge.rule_id.clone(),
            });
        }
    }

    /// Ingest cross-boundary provenance edges recorded on a completed `ExecutionReceipt`.
    pub fn ingest_receipt_provenance(
        &mut self,
        stage_id: &str,
        receipt: &crate::executor_compat::ExecutionReceipt,
    ) {
        for edge in &receipt.provenance_edges {
            self.add_edge(LineageEdge {
                stage_id: stage_id.to_string(),
                source_column: edge.source_column.clone(),
                target_column: edge.target_column.clone(),
                operation: edge.derivation_op.clone(),
                rule_id: edge.rule_id.clone(),
            });
        }
    }

    /// Iteratively trace all upstream provenance edges feeding `target_column` (cycle-safe).
    pub fn trace_column_origins(&self, target_column: &str) -> Vec<LineageEdge> {
        let mut queue = std::collections::VecDeque::new();
        let mut visited_cols = std::collections::BTreeSet::new();
        let mut collected = std::collections::BTreeSet::new();
        queue.push_back(target_column.to_string());
        visited_cols.insert(target_column.to_string());

        let mut steps = 0_usize;
        while let Some(current) = queue.pop_front() {
            if steps >= MAX_TRAVERSAL_STEPS {
                break;
            }
            steps = steps.saturating_add(1);
            for edge in &self.edges {
                if edge.target_column == current {
                    collected.insert(edge.clone());
                    if visited_cols.insert(edge.source_column.clone()) {
                        queue.push_back(edge.source_column.clone());
                    }
                }
            }
        }
        debug_assert!(steps <= MAX_TRAVERSAL_STEPS);
        debug_assert!(collected.len() <= self.edges.len());
        collected.into_iter().collect()
    }

    /// Iteratively compute every downstream column impacted by `source_column` (cycle-safe, sorted).
    pub fn impacted_columns(&self, source_column: &str) -> Vec<String> {
        let mut queue = std::collections::VecDeque::new();
        let mut visited = std::collections::BTreeSet::new();
        let mut impacted = std::collections::BTreeSet::new();
        queue.push_back(source_column.to_string());
        visited.insert(source_column.to_string());

        let mut steps = 0_usize;
        while let Some(current) = queue.pop_front() {
            if steps >= MAX_TRAVERSAL_STEPS {
                break;
            }
            steps = steps.saturating_add(1);
            for edge in &self.edges {
                if edge.source_column == current {
                    impacted.insert(edge.target_column.clone());
                    if visited.insert(edge.target_column.clone()) {
                        queue.push_back(edge.target_column.clone());
                    }
                }
            }
        }
        debug_assert!(steps <= MAX_TRAVERSAL_STEPS);
        debug_assert!(impacted.len() <= MAX_GRAPH_EDGES);
        impacted.into_iter().collect()
    }
}

fn extract_transformation_edges(
    stage_id: &str,
    spec: &crate::TransformationSpec,
) -> Vec<LineageEdge> {
    debug_assert_ne!(stage_id, "");
    debug_assert!(spec.enabled);
    let params = spec.params.as_ref();
    let target = resolve_target_column(spec, params);
    let mut sources = resolve_source_columns(spec, params, &target);
    if sources.is_empty() && !spec.column.trim().is_empty() {
        sources.push(spec.column.clone());
    }
    let rule_id = params
        .and_then(|map| map.get("rule_id"))
        .filter(|val| !val.trim().is_empty())
        .cloned();
    sources
        .into_iter()
        .map(|source_column| LineageEdge {
            stage_id: stage_id.to_string(),
            source_column,
            target_column: target.clone(),
            operation: spec.type_name.clone(),
            rule_id: rule_id.clone(),
        })
        .collect()
}

fn resolve_target_column(
    spec: &crate::TransformationSpec,
    params: Option<&std::collections::BTreeMap<String, String>>,
) -> String {
    if let crate::OutputMode::CustomColumn(custom) = &spec.output_mode {
        if !custom.trim().is_empty() {
            return custom.clone();
        }
    }
    for key in ["new_name", "target_column", "output_column", "alias"] {
        if let Some(val) = params
            .and_then(|map| map.get(key))
            .filter(|v| !v.trim().is_empty())
        {
            return val.clone();
        }
    }
    if matches!(spec.output_mode, crate::OutputMode::NewColumn) && !spec.column.trim().is_empty() {
        return format!("{}_transformed", spec.column);
    }
    spec.column.clone()
}

fn resolve_source_columns(
    spec: &crate::TransformationSpec,
    params: Option<&std::collections::BTreeMap<String, String>>,
    target: &str,
) -> Vec<String> {
    debug_assert!(MAX_GRAPH_EDGES > 0);
    debug_assert!(spec.enabled);
    let mut sources = std::collections::BTreeSet::new();
    if let Some(map) = params {
        for key in ["source_column", "from_column"] {
            if let Some(val) = map.get(key).filter(|val| !val.trim().is_empty()) {
                sources.insert(val.clone());
            }
        }
        if let Some(list) = map.get("columns") {
            for item in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                sources.insert(item.to_string());
            }
        }
        for key in ["expression", "sql", "formula"] {
            if let Some(expr) = map.get(key) {
                for ident in super::sqlidents::extract_sql_identifiers(expr) {
                    if ident != target {
                        sources.insert(ident);
                    }
                }
            }
        }
    }
    if sources.is_empty() && !spec.column.trim().is_empty() {
        sources.insert(spec.column.clone());
    }
    sources.into_iter().collect()
}
