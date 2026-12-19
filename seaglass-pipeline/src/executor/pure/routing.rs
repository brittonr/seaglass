//! Pure scheduler, streaming-mode, and materialization policy selection for execution planning.

type ExecOptions = super::super::ExecutionOptions;
type ExecFacts = super::super::planner::ExecutionFacts;
type Features = super::super::planner::PipelineFeatures;
type SchedPolicy = super::super::planner::SchedulerPolicy;
type SinkPol = super::super::planner::SinkPolicy;
type RequestPolicy = super::super::planner::StreamingRequestPolicy;
type RequestFacts = super::super::planner::StreamingRequestFacts;
type ModeSelection = super::super::planner::StreamingModeSelection;
type StreamMode = super::super::planner::StreamingExecutionMode;
type MatPolicy = super::super::materialization::MaterializationPolicy;

pub(in crate::executor) const STREAMING_NOT_REQUESTED_REASON: &str =
    "streaming was not requested or selected";
const MIN_PARALLEL_GROUP_NODES: usize = 2;

/// `enable_parallel` forces a parallel request; otherwise an enabled `ParallelConfig`
/// requests it only when some DAG group reaches `min_nodes_for_parallel`.
pub fn requested_scheduler(options: &ExecOptions, groups: &[crate::dag::NodeGroup]) -> SchedPolicy {
    let config = options.parallel_config.as_ref();
    let min_group_nodes = config
        .and_then(|cfg| usize::try_from(cfg.min_nodes_for_parallel).ok())
        .map_or(MIN_PARALLEL_GROUP_NODES, |min_nodes| {
            min_nodes.max(MIN_PARALLEL_GROUP_NODES)
        });
    debug_assert!(min_group_nodes >= MIN_PARALLEL_GROUP_NODES);
    let has_eligible_group = groups
        .iter()
        .any(|group| group.can_parallelize && group.node_ids.len() >= min_group_nodes);
    let is_requested =
        options.enable_parallel || config.is_some_and(|cfg| cfg.enabled && has_eligible_group);
    if !is_requested {
        return SchedPolicy::Sequential;
    }

    let max_threads = config
        .and_then(|cfg| cfg.max_threads)
        .and_then(|threads| usize::try_from(threads).ok())
        .and_then(std::num::NonZeroUsize::new);
    debug_assert!(max_threads.is_none_or(|threads| threads.get() > 0));
    SchedPolicy::Parallel {
        max_threads,
        min_group_nodes,
    }
}

pub(in crate::executor) fn requested_streaming(
    options: &ExecOptions,
    facts: &ExecFacts,
    is_input_data_provided: bool,
) -> RequestPolicy {
    let file_size_bytes = if is_input_data_provided {
        None
    } else {
        facts.first_input_file_size_bytes
    };
    super::super::planner::decide_streaming_request_policy(
        RequestFacts::new(options.enable_streaming, file_size_bytes),
        options.streaming_config.as_ref(),
    )
}

pub(in crate::executor) fn select_streaming_mode(
    pipeline: &crate::schema::Pipeline,
    options: &ExecOptions,
    request: RequestPolicy,
    features: &Features,
    is_input_data_provided: bool,
) -> ModeSelection {
    if request == RequestPolicy::None {
        return ModeSelection {
            mode: StreamMode::Memory,
            reason: STREAMING_NOT_REQUESTED_REASON.to_string(),
        };
    }
    if !is_input_data_provided && pipeline.io.input_format.as_str() == "excel" {
        return ModeSelection {
            mode: StreamMode::Memory,
            reason: "streaming execution is not supported for Excel source files".to_string(),
        };
    }
    if let Some(reason) = unsupported_streaming_reason(features) {
        return ModeSelection {
            mode: StreamMode::Memory,
            reason,
        };
    }
    if let Some(reason) = super::streamguard::source_bounded_streaming_rejection(
        pipeline,
        options,
        request,
        features,
        is_input_data_provided,
    ) {
        return ModeSelection {
            mode: StreamMode::ChunkedOutputCompatibility,
            reason: format!(
                "{reason}; chunked-output compatibility materializes the complete input and result in memory"
            ),
        };
    }
    let supported_reason = super::streamguard::source_bounded_supported_reason(&pipeline.io);
    debug_assert_ne!(supported_reason.len(), 0);
    debug_assert_ne!(request, RequestPolicy::None);
    ModeSelection {
        mode: StreamMode::SourceBounded,
        reason: supported_reason.to_string(),
    }
}

pub(in crate::executor) fn capability_gap_reason(context: &str, features: &Features) -> String {
    debug_assert_ne!(
        context.trim().len(),
        0,
        "capability gap context is required"
    );
    debug_assert_ne!(
        features.capability_gaps.len(),
        0,
        "capability gap reason requires at least one gap"
    );
    format!(
        "{context} requires planner capability metadata: {}",
        features.capability_gaps.join("; ")
    )
}

pub(in crate::executor) fn unsupported_streaming_reason(features: &Features) -> Option<String> {
    debug_assert!(
        features
            .streaming_incompatible_transforms
            .iter()
            .all(|name| !name.is_empty()),
        "streaming-incompatible transform names must be non-empty"
    );
    debug_assert!(
        features
            .barrier_node_ids
            .iter()
            .all(|node_id| !node_id.is_empty()),
        "streaming barrier node ids must be non-empty"
    );
    if features.has_join_source {
        return Some("streaming execution does not yet preserve join_source semantics".to_string());
    }
    if features.has_unmatched_branching {
        return Some(
            "streaming execution does not yet preserve ConditionalSplit unmatched routing"
                .to_string(),
        );
    }
    if !features.capability_gaps.is_empty() {
        return Some(capability_gap_reason("streaming execution", features));
    }
    if features.has_cross_node_dependencies {
        return Some(
            "streaming execution does not yet preserve additional table dependency semantics"
                .to_string(),
        );
    }
    if let [single] = features.streaming_incompatible_transforms.as_slice() {
        return Some(format!(
            "Transformation '{single}' is not compatible with streaming mode"
        ));
    }
    if !features.streaming_incompatible_transforms.is_empty() {
        let transforms = features.streaming_incompatible_transforms.join(", ");
        return Some(format!(
            "Transformations [{transforms}] are not compatible with streaming mode"
        ));
    }
    features
        .streaming_incompatible_validations
        .first()
        .map(|rule| {
            format!(
                "Validation {rule} calls an aggregate function (SUM, COUNT, AVG, MIN, MAX, ...), \
             which needs the whole table, but streaming evaluates rules one chunk at a time"
            )
        })
}

pub(in crate::executor) fn effective_materialization(
    options: &ExecOptions,
    sink: SinkPol,
) -> MatPolicy {
    if matches!(sink, SinkPol::StreamingFile) || options.enable_streaming {
        non_streaming_materialization(options)
    } else {
        MatPolicy::from_options(options)
    }
}

const fn non_streaming_materialization(options: &ExecOptions) -> MatPolicy {
    if options.track_memory || options.enable_cache || !options.fully_lazy_execution {
        MatPolicy::Eager
    } else {
        MatPolicy::Checkpoint
    }
}
